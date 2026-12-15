use super::*;
use smithay::{
    backend::{
        allocator::Fourcc,
        drm::DrmDeviceNotifier,
        egl::{EGLContext, EGLDisplay},
        renderer::{damage::OutputDamageTracker, ImportMemWl},
    },
    output::{Mode, PhysicalProperties},
    reexports::{
        drm::control::{connector, Device, ModeTypeFlags},
        rustix::fs::OFlags,
    },
    utils::DeviceFd,
};
use std::{os::fd::OwnedFd, path::Path};
/// Keep the original broker-owned fd until after every GBM/EGL/KMS duplicate has dropped.
struct Lease {
    session: LibSeatSession,
    fd: Option<OwnedFd>,
}
impl Drop for Lease {
    fn drop(&mut self) {
        if let Some(fd) = self.fd.take() {
            if let Err(e) = self.session.close(fd) {
                tracing::warn!(%e,"seat device release failed");
            }
        }
    }
}
/// The notifier owns another Arc to the underlying DRM device. Unregister it
/// before dropping swapchains/device and finally closing the broker lease, on
/// both normal shutdown and every error return from the dispatch loop.
pub(super) struct Registration {
    pub handle: calloop::LoopHandle<'static, AppState>,
    pub token: calloop::RegistrationToken,
}
impl Drop for Registration {
    fn drop(&mut self) {
        self.handle.remove(self.token);
    }
}
pub(super) struct Gpu {
    pub registration: Option<Registration>,
    pub heads: HashMap<crtc::Handle, render::Head>,
    pub renderer: GlesRenderer,
    gbm: GbmDevice<DrmDeviceFd>,
    pub drm: DrmDevice,
    _lease: Lease,
}
impl Gpu {
    #[allow(unsafe_code)]
    pub fn open(
        path: &Path,
        mut session: LibSeatSession,
    ) -> NativeResult<(Self, DrmDeviceNotifier)> {
        let fd = session.open(
            path,
            OFlags::RDWR | OFlags::CLOEXEC | OFlags::NONBLOCK | OFlags::NOCTTY,
        )?;
        let lease = Lease {
            session,
            fd: Some(fd),
        };
        let fd = DrmDeviceFd::new(DeviceFd::from(lease.fd.as_ref().unwrap().try_clone()?));
        let (drm, notifier) = DrmDevice::new(fd.clone(), true)?;
        let gbm = GbmDevice::new(fd)?;
        // SAFETY: the EGL native display owns a GBM clone for its full lifetime. The GLES context is exclusively driven on this calloop thread.
        let egl = unsafe { EGLDisplay::new(gbm.clone()) }?;
        let context = EGLContext::new(&egl)?;
        let renderer = unsafe { GlesRenderer::new(context) }?;
        Ok((
            Self {
                registration: None,
                heads: HashMap::new(),
                renderer,
                gbm,
                drm,
                _lease: lease,
            },
            notifier,
        ))
    }
    pub fn scan(&mut self, s: &mut AppState) -> NativeResult<()> {
        s.displays.invalidate();
        let res = self.drm.resource_handles()?;
        s.displays.modes.clear();
        let mut connected = vec![];
        for h in res.connectors() {
            let c = self.drm.get_connector(*h, true)?;
            if c.state() != connector::State::Connected {
                continue;
            }
            let name = c.to_string();
            let p = s
                .displays
                .restoring
                .iter()
                .flatten()
                .chain(s.config.native.outputs.iter())
                .find(|p| p.name == name)
                .cloned()
                .unwrap_or_else(|| aurora_core::native::Connector {
                    name,
                    ..Default::default()
                });

            let modes: Vec<_> = c
                .modes()
                .iter()
                .copied()
                .filter(|m| m.hsync().2 != 0 && m.vsync().2 != 0)
                .collect();
            if s.displays.modes.len() < 8 {
                s.displays.modes.insert(
                    p.name.clone(),
                    modes.iter().take(64).copied().map(Mode::from).collect(),
                );
            }
            if !p.enabled {
                continue;
            }
            let candidates: Vec<_> = modes
                .iter()
                .map(|m| {
                    let w = Mode::from(*m);
                    (
                        w.size.w,
                        w.size.h,
                        w.refresh,
                        m.mode_type().contains(ModeTypeFlags::PREFERRED),
                    )
                })
                .collect();
            let Some(n) = aurora_core::native::select_mode(&p, &candidates) else {
                tracing::warn!(connector=%p.name,"no matching mode and refresh");
                continue;
            };
            connected.push((p, c, modes[n], modes));
        }
        self.heads.retain(|_, head| {
            connected
                .iter()
                .any(|(p, _, m, _)| p.name == head.name && *m == head.mode)
        });
        let gone: Vec<_> = s
            .topology
            .iter()
            .filter(|(_, m)| !connected.iter().any(|(p, _, _, _)| p.name == m.name))
            .map(|(i, _)| i)
            .collect();
        for id in gone {
            s.withdraw(id);
        }
        connected.sort_by_key(|(p, _, _, _)| (p.x.is_none(), p.name.clone()));
        for (p, c, mode, modes) in connected {
            if let Some(head) = self.heads.values().find(|h| h.name == p.name) {
                // The selected timing can survive a hotplug notification while the
                // connector's other advertised timings and preferred mode change.
                let output = &s.monitors[&head.id].output;
                let advertised: Vec<Mode> = modes.iter().copied().map(Mode::from).collect();
                for m in &advertised {
                    output.add_mode(*m);
                }
                output.set_preferred(
                    modes
                        .iter()
                        .find(|m| m.mode_type().contains(ModeTypeFlags::PREFERRED))
                        .copied()
                        .unwrap_or(mode)
                        .into(),
                );
                for old in output.modes() {
                    if !advertised.contains(&old) {
                        output.delete_mode(old);
                    }
                }
                continue;
            }
            let result = (|| -> NativeResult<()> {
                let current = c
                    .current_encoder()
                    .and_then(|e| self.drm.get_encoder(e).ok())
                    .and_then(|e| e.crtc());
                let mut possible = Vec::new();
                for e in c.encoders() {
                    possible.extend(res.filter_crtcs(self.drm.get_encoder(*e)?.possible_crtcs()));
                }
                let crtc = current
                    .into_iter()
                    .chain(possible.iter().copied())
                    .find(|k| possible.contains(k) && !self.heads.contains_key(k))
                    .ok_or("no free compatible CRTC")?;
                let surface = self.drm.create_surface(crtc, mode, &[c.handle()])?;
                let alloc = GbmAllocator::new(
                    self.gbm.clone(),
                    GbmBufferFlags::RENDERING | GbmBufferFlags::SCANOUT,
                );
                let queue = GbmBufferedSurface::new(
                    surface,
                    alloc,
                    &[
                        Fourcc::Xrgb8888,
                        Fourcc::Argb8888,
                        Fourcc::Xbgr8888,
                        Fourcc::Abgr8888,
                    ],
                    self.renderer
                        .egl_context()
                        .display()
                        .dmabuf_render_formats()
                        .iter()
                        .copied(),
                )?;
                let mm = c.size().unwrap_or_default();
                let id = s.physical_output(
                    &p,
                    mode.into(),
                    PhysicalProperties {
                        size: (mm.0 as i32, mm.1 as i32).into(),
                        make: "DRM".into(),
                        model: p.name.clone(),
                        subpixel: c.subpixel().into(),
                    },
                    &modes.into_iter().map(Mode::from).collect::<Vec<_>>(),
                )?;
                let damage = OutputDamageTracker::from_output(&s.monitors[&id].output);
                self.heads.insert(
                    crtc,
                    render::Head {
                        id,
                        name: p.name.clone(),
                        mode,
                        queue,
                        damage,
                        gate: Default::default(),
                        last_flip: None,
                        last_kernel_stamp: None,
                    },
                );
                let applied = Mode::from(mode);
                tracing::info!(connector=%p.name, width_px=applied.size.w, height_px=applied.size.h,refresh_mhz=applied.refresh,scale=p.scale,transform=?p.transform,?crtc,"physical output enabled");
                Ok(())
            })();
            if let Err(e) = result {
                tracing::warn!(connector=%p.name,%e,"cannot enable output");
                if s.displays.changing_scanout() {
                    return Err(format!(
                        "{}: failed to prepare preview/restore scanout: {e}",
                        p.name
                    )
                    .into());
                }
                let stale = s
                    .topology
                    .iter()
                    .find(|(_, m)| m.name == p.name)
                    .map(|(id, _)| id);
                if let Some(id) = stale {
                    s.withdraw(id);
                }
            }
        }
        s.check_restoration()?;
        s.reconcile_pointer();
        s.shm_state.update_formats(self.renderer.shm_formats());
        s.dirty = true;
        Ok(())
    }
}
