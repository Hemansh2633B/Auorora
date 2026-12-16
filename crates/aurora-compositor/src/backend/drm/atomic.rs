//! Experimental card-wide path. Never constructs a DrmSurface or GbmBufferedSurface.
//! Smithay handles event dispatch, seat integration and rendering, not scanout submission.
use super::*;
use aurora_core::{
    card::{assign, checked_submit, pair, Barrier, Route, Submission},
    native::Connector,
    output::{HeadLayout, Orientation},
};
use smithay::{
    backend::{
        allocator::{dmabuf::AsDmabuf, gbm::GbmBuffer, Allocator, Fourcc, Modifier},
        renderer::{damage::OutputDamageTracker, Bind, Frame, Renderer},
    },
    output::{Mode, PhysicalProperties},
    reexports::drm::{
        buffer::PlanarBuffer,
        control::{
            atomic::AtomicModeReq, connector, framebuffer, property, AtomicCommitFlags as Flags,
            Device, FbCmd2Flags, ModeTypeFlags, ResourceHandle,
        },
    },
    utils::{Rectangle, Transform},
};
use std::{cell::Cell, rc::Rc, time::Duration};
#[derive(Default)]
struct Lifetime {
    live: Cell<bool>,
    failed: Cell<bool>,
}
impl Lifetime {
    fn retire(&self, may_be_scanned: bool, release: impl FnOnce() -> std::io::Result<()>) {
        if !may_be_scanned && self.live.get() {
            if let Err(err) = release() {
                self.failed.set(true);
                tracing::warn!(%err,"KMS retirement failed; device reacquisition required");
            }
        }
    }
}
fn wait_gpu(
    sync: &smithay::backend::renderer::sync::SyncPoint,
    deadline: Instant,
) -> NativeResult<()> {
    use smithay::reexports::rustix::event::{poll, PollFd, PollFlags};
    if sync.is_reached() {
        return Ok(());
    }
    if let Some(fd) = sync.export() {
        let timeout = deadline.saturating_duration_since(Instant::now());
        let mut fds = [PollFd::new(&fd, PollFlags::IN)];
        if poll(&mut fds, Some(&timeout.try_into()?))? != 1 || fds[0].revents() != PollFlags::IN {
            return Err("GPU fence timeout or failure".into());
        }
    } else {
        while !sync.is_reached() {
            if Instant::now() >= deadline {
                return Err("GPU synchronization timed out".into());
            }
            std::thread::sleep(Duration::from_millis(1));
        }
    }
    Ok(())
}
type Props = BTreeMap<String, (property::Handle, u64)>;
fn props<H: ResourceHandle>(fd: &DrmDeviceFd, h: H) -> NativeResult<Props> {
    fd.get_properties(h)?
        .iter()
        .map(|(&p, &v)| Ok((fd.get_property(p)?.name().to_str()?.to_owned(), (p, v))))
        .collect()
}
// Including an already-off CRTC in PAGE_FLIP_EVENT makes the real commit
// invalid even when TEST_ONLY succeeds (drm_atomic_crtc_check). The complete
// target still specifies off; only encode detach writes for nonzero state.
fn detach_needed(props: &Props, keys: &[&str]) -> NativeResult<bool> {
    let mut changed = false;
    for key in keys {
        changed |= props
            .get(*key)
            .ok_or_else(|| format!("missing KMS property {key}"))?
            .1
            != 0;
    }
    Ok(changed)
}
fn set(req: &mut AtomicModeReq, id: u32, props: &Props, key: &str, v: u64) -> NativeResult<()> {
    let prop = props
        .get(key)
        .ok_or_else(|| format!("missing KMS property {key}"))?
        .0;
    req.add_raw_property(id.try_into()?, prop, v);
    Ok(())
}
// DRM source coordinates are 16.16 framebuffer pixels; destination coordinates
// are integer CRTC pixels. Logical scale and rotation have already been composed.
fn primary_properties<E>(
    size: (u16, u16),
    crtc: u32,
    fb: u32,
    mut put: impl FnMut(&'static str, u64) -> Result<(), E>,
) -> Result<(), E> {
    for (k, v) in [
        ("FB_ID", u64::from(fb)),
        ("CRTC_ID", crtc.into()),
        ("SRC_X", 0),
        ("SRC_Y", 0),
        ("SRC_W", u64::from(size.0) << 16),
        ("SRC_H", u64::from(size.1) << 16),
        ("CRTC_X", 0),
        ("CRTC_Y", 0),
        ("CRTC_W", size.0.into()),
        ("CRTC_H", size.1.into()),
    ] {
        put(k, v)?;
    }
    Ok(())
}
struct Blob {
    id: u64,
    fd: DrmDeviceFd,
    live: Rc<Lifetime>,
}
impl Drop for Blob {
    fn drop(&mut self) {
        self.live
            .retire(false, || self.fd.destroy_property_blob(self.id));
    }
}
struct Slot {
    bo: GbmBuffer,
    fb: framebuffer::Handle,
    fd: DrmDeviceFd,
    live: Rc<Lifetime>,
    scanout: bool,
}
impl Slot {
    fn new(
        allocator: &mut GbmAllocator<DrmDeviceFd>,
        fd: &DrmDeviceFd,
        live: &Rc<Lifetime>,
        size: (u16, u16),
    ) -> NativeResult<Self> {
        let bo = allocator.create_buffer(
            size.0.into(),
            size.1.into(),
            Fourcc::Xrgb8888,
            &[Modifier::Linear],
        )?;
        // Implicit fallback was allocated with GBM_BO_USE_LINEAR; never pass INVALID as an explicit modifier.
        if PlanarBuffer::modifier(&bo).is_some_and(|m| m != Modifier::Linear) {
            return Err("linear XRGB8888 scanout not available".into());
        }
        let flags = if PlanarBuffer::modifier(&bo).is_some() {
            FbCmd2Flags::MODIFIERS
        } else {
            FbCmd2Flags::empty()
        };
        let fb = fd.add_planar_framebuffer(&bo, flags)?;
        Ok(Self {
            bo,
            fb,
            fd: fd.clone(),
            live: live.clone(),
            scanout: false,
        })
    }
}
impl Drop for Slot {
    fn drop(&mut self) {
        // On unknown completion/revocation do NOT issue RMFB: that could disable a
        // still-active plane. The file's framebuffer refs close with the last FD;
        // the kernel owns any remaining hardware refs independently of GEM handles.
        self.live
            .retire(self.scanout, || self.fd.destroy_framebuffer(self.fb));
    }
}
struct Pipe {
    policy: Connector,
    route: Route,
    modes: Vec<Mode>,
    mode: KMode,
    props: PhysicalProperties,
    layout: HeadLayout,
    plane_props: Props,
    slots: [Slot; 2],
    front: usize,
    age: usize,
    _blob: Blob,
    output: Option<OutputId>,
    damage: Option<OutputDamageTracker>,
}
#[derive(Default)]
struct Generation {
    inventory: BTreeMap<String, Vec<Mode>>,
    pipes: BTreeMap<u32, Pipe>,
}
impl Generation {
    fn retired(&mut self) {
        for p in self.pipes.values_mut() {
            for s in &mut p.slots {
                s.scanout = false;
            }
        }
    }
}
enum Payload {
    Modes(Generation),
    Frames(BTreeMap<u32, render::Callbacks>),
}
struct Flight {
    fence: Barrier,
    payload: Payload,
    deadline: Instant,
}
pub(super) struct Card {
    epoch: u64,
    live: Rc<Lifetime>,
    active: Generation,
    flight: Option<Flight>,
    saved: Option<Generation>,
    serial: BTreeMap<u32, u32>,
    stamp: BTreeMap<u32, Duration>,
    dirty: bool,
    pub(super) presented: bool,
    pub(super) rescan: bool,
}
impl Card {
    pub fn new(epoch: u64) -> Self {
        Self {
            epoch,
            live: Rc::new(Lifetime {
                live: Cell::new(true),
                ..Default::default()
            }),
            active: Generation::default(),
            flight: None,
            saved: None,
            serial: BTreeMap::new(),
            stamp: BTreeMap::new(),
            dirty: true,
            presented: false,
            rescan: true,
        }
    }
    pub fn revoke(&self) {
        self.live.live.set(false)
    }
    pub fn pending(&self) -> bool {
        self.flight.is_some()
    }
    pub fn pending_crtcs(&self) -> usize {
        self.flight.as_ref().map_or(0, |f| f.fence.pending())
    }
    pub fn has_outputs(&self) -> bool {
        !self.active.pipes.is_empty() || self.pending()
    }
    pub fn wait(&self) -> Option<Duration> {
        self.flight
            .as_ref()
            .map(|f| f.deadline.saturating_duration_since(Instant::now()))
    }
    fn flight(&mut self, ids: Vec<u32>, payload: Payload) {
        self.flight = Some(Flight {
            fence: Barrier::new(self.epoch, ids),
            deadline: Instant::now() + Duration::from_secs(3),
            payload,
        });
    }
    pub fn discover(
        &mut self,
        drm: &DrmDevice,
        gbm: &GbmDevice<DrmDeviceFd>,
        renderer: &mut GlesRenderer,
        state: &mut AppState,
        allow_empty: bool,
    ) -> NativeResult<()> {
        if self.pending() || !drm.is_active() || !self.live.live.get() {
            return Err("busy or revoked card".into());
        }
        let fence_deadline = Instant::now() + Duration::from_secs(3);
        let generation = state.displays.generation();
        let fd = drm.device_fd();
        let res = fd.resource_handles()?;
        let mut choices = BTreeMap::new();
        let mut heads = BTreeMap::new();
        let mut planes = BTreeMap::new();
        let mut req = AtomicModeReq::new();
        // Begin with complete detach state, then overwrite the selected routes. Only
        // this seat-acquired card participates. Cursor/overlay use GLES composition.
        for c in res.crtcs() {
            let ps = props(fd, *c)?;
            if !detach_needed(&ps, &["MODE_ID", "ACTIVE"])? {
                continue;
            }
            set(&mut req, (*c).into(), &ps, "MODE_ID", 0)?;
            set(&mut req, (*c).into(), &ps, "ACTIVE", 0)?;
        }
        for plane in fd.plane_handles()? {
            let ps = props(fd, plane)?;
            if detach_needed(&ps, &["CRTC_ID", "FB_ID"])? {
                set(&mut req, plane.into(), &ps, "CRTC_ID", 0)?;
                set(&mut req, plane.into(), &ps, "FB_ID", 0)?;
            }
            let pi = fd.get_plane(plane)?;
            if ps.get("type").map(|p| p.1) == Some(1)
                && pi.formats().contains(&(Fourcc::Xrgb8888 as u32))
            {
                planes.insert(
                    u32::from(plane),
                    (ps, res.filter_crtcs(pi.possible_crtcs())),
                );
            }
        }
        let mut inventory = BTreeMap::new();
        let mut identity = Vec::new();
        let proposed = state.displays.atomic_proposal();
        for h in res.connectors() {
            let c = fd.get_connector(*h, true)?;
            identity.push((*h, c.state(), c.modes().to_vec(), c.encoders().to_vec()));
            let ps = props(fd, *h)?;
            if detach_needed(&ps, &["CRTC_ID"])? {
                set(&mut req, (*h).into(), &ps, "CRTC_ID", 0)?;
            }
            if c.state() != connector::State::Connected {
                continue;
            }
            let name = c.to_string();
            let modes: Vec<_> = c
                .modes()
                .iter()
                .copied()
                .filter(|m| m.hsync().2 != 0 && m.vsync().2 != 0)
                .collect();
            if inventory.len() >= 8 || modes.is_empty() {
                return Err("unsupported connected inventory".into());
            }
            inventory.insert(
                name.clone(),
                modes.iter().copied().take(64).map(Mode::from).collect(),
            );
            let policy = if let Some(targets) = &proposed {
                targets
                    .iter()
                    .find(|p| p.name == name)
                    .cloned()
                    .unwrap_or_else(|| Connector {
                        name: name.clone(),
                        enabled: false,
                        ..Default::default()
                    })
            } else {
                state
                    .config
                    .native
                    .outputs
                    .iter()
                    .find(|p| p.name == name)
                    .cloned()
                    .unwrap_or_else(|| Connector {
                        name: name.clone(),
                        ..Default::default()
                    })
            };
            if !policy.enabled {
                continue;
            }
            let timings: Vec<_> = modes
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
            let mode = modes[aurora_core::native::select_mode(&policy, &timings)
                .ok_or("requested timing unavailable")?];
            let mut routes = Vec::new();
            for enc in c.encoders() {
                for crtc in res.filter_crtcs(fd.get_encoder(*enc)?.possible_crtcs()) {
                    for (&plane, (_, mask)) in &planes {
                        if mask.contains(&crtc) {
                            routes.push(Route {
                                encoder: (*enc).into(),
                                crtc: crtc.into(),
                                plane,
                            });
                        }
                    }
                }
            }
            if let Some(old) = self
                .saved
                .as_ref()
                .filter(|_| state.displays.restoring.is_some())
                .unwrap_or(&self.active)
                .pipes
                .values()
                .find(|old| old.policy.name == policy.name)
            {
                routes.sort_by_key(|r| *r != old.route);
            }
            choices.insert((*h).into(), routes);
            heads.insert(u32::from(*h), (policy, c, mode, ps, modes));
        }
        if state.displays.previewing()
            && proposed.as_ref().is_some_and(|p| {
                p.len() != inventory.len() || p.iter().any(|h| !inventory.contains_key(&h.name))
            })
        {
            return Err("connector disappeared during proposal".into());
        }
        if !allow_empty && heads.is_empty() {
            return Err("no enabled output on startup candidate".into());
        }
        let routes = assign(&choices)?;
        let mut pipes = BTreeMap::new();
        let mut alloc = GbmAllocator::new(
            gbm.clone(),
            GbmBufferFlags::RENDERING | GbmBufferFlags::SCANOUT | GbmBufferFlags::LINEAR,
        );
        let mut placed = aurora_core::output::Topology::default();
        let mut entries: Vec<_> = heads.into_iter().collect();
        entries.sort_by_key(|(_, (p, ..))| (p.x.is_none(), p.name.clone()));
        for (id, (mut policy, c, mode, cp, modes)) in entries {
            let route = routes[&id];
            let crtc = res
                .crtcs()
                .iter()
                .copied()
                .find(|c| u32::from(*c) == route.crtc)
                .ok_or("stale CRTC")?;
            let size = mode.size();
            let (w, h) = match policy.transform {
                Orientation::Right | Orientation::Left => (size.1, size.0),
                _ => (size.0, size.1),
            };
            let scale = u32::from(policy.scale);
            let bounds = placed.place(
                None,
                aurora_core::desktop::Rect {
                    x: policy.x.unwrap_or(0),
                    y: policy.y.unwrap_or(0),
                    width: u32::from(w).div_ceil(scale),
                    height: u32::from(h).div_ceil(scale),
                },
                policy.scale,
                policy.x.is_some(),
            )?;
            placed.register(policy.name.clone(), bounds, policy.scale)?;
            policy.x = Some(bounds.x);
            policy.y = Some(bounds.y);
            let slots = pair(|| Slot::new(&mut alloc, fd, &self.live, size))?;
            let info = drm
                .planes(&crtc)?
                .primary
                .into_iter()
                .find(|p| u32::from(p.handle) == route.plane)
                .ok_or("primary plane disappeared")?;
            for slot in &slots {
                let modifier = PlanarBuffer::modifier(&slot.bo).unwrap_or(Modifier::Invalid);
                if !info
                    .formats
                    .iter()
                    .any(|f| f.code == Fourcc::Xrgb8888 && f.modifier == modifier)
                {
                    return Err("primary plane does not support allocated format/modifier".into());
                }
                let mut dmabuf = slot.bo.export()?;
                let mut fb = renderer.bind(&mut dmabuf)?;
                let size = (i32::from(size.0), i32::from(size.1)).into();
                let mut frame = renderer.render(&mut fb, size, Transform::Normal)?;
                frame.clear(
                    [0.055, 0.067, 0.085, 1.].into(),
                    &[Rectangle::from_size(size)],
                )?;
                wait_gpu(&frame.finish()?, fence_deadline)?;
            }
            let blob = Blob {
                id: fd.create_property_blob(&mode)?.into(),
                fd: fd.clone(),
                live: self.live.clone(),
            };
            let cr = props(fd, crtc)?;
            let pp = planes.remove(&route.plane).ok_or("stale plane")?.0;
            set(&mut req, id, &cp, "CRTC_ID", route.crtc.into())?;
            set(&mut req, route.crtc, &cr, "MODE_ID", blob.id)?;
            set(&mut req, route.crtc, &cr, "ACTIVE", 1)?;
            primary_properties(size, route.crtc, u32::from(slots[0].fb), |k, v| {
                set(&mut req, route.plane, &pp, k, v)
            })?;
            let mm = c.size().unwrap_or_default();
            let layout = HeadLayout {
                name: policy.name.clone(),
                bounds,
                scale: policy.scale,
                transform: policy.transform,
            };
            let props = PhysicalProperties {
                size: (mm.0 as i32, mm.1 as i32).into(),
                subpixel: c.subpixel().into(),
                make: "DRM".into(),
                model: policy.name.clone(),
            };
            pipes.insert(
                route.crtc,
                Pipe {
                    policy,
                    route,
                    modes: modes.into_iter().map(Mode::from).collect(),
                    mode,
                    props,
                    layout,
                    plane_props: pp,
                    slots,
                    front: 0,
                    age: 0,
                    _blob: blob,
                    output: None,
                    damage: None,
                },
            );
        }
        let layout = pipes.values().map(|p| p.layout.clone()).collect::<Vec<_>>();
        state.topology.projected(&layout)?;
        if state.displays.previewing() && inventory != state.displays.modes {
            return Err("inventory changed since proposal".into());
        }
        // Blocking ALLOW_MODESET also fences detaches; disabled CRTCs are not
        // expected to produce an event. Do not treat acceptance as presentation.
        let events = if pipes.is_empty() {
            Flags::empty()
        } else {
            Flags::PAGE_FLIP_EVENT
        };
        checked_submit(
            req,
            |stage, r| -> NativeResult<()> {
                fd.atomic_commit(
                    Flags::ALLOW_MODESET
                        | match stage {
                            Submission::Test => Flags::TEST_ONLY,
                            Submission::Apply => events,
                        },
                    r,
                )?;
                Ok(())
            },
            || {
                // calloop is single-threaded: a hotplug notification may still be
                // queued while TEST_ONLY was in the driver. Re-read the actual
                // card before the real ioctl, not just our published counter.
                let current = fd.resource_handles()?;
                if current.connectors() != res.connectors()
                    || current.crtcs() != res.crtcs()
                    || current.encoders() != res.encoders()
                {
                    return Err("card resources changed after test".into());
                }
                for (handle, status, modes, encoders) in &identity {
                    let c = fd.get_connector(*handle, false)?;
                    if c.state() != *status || c.modes() != modes || c.encoders() != encoders {
                        return Err("connector changed after test".into());
                    }
                }
                if !self.live.live.get()
                    || !drm.is_active()
                    || generation != state.displays.generation()
                    || state.displays.wait() == Some(Duration::ZERO)
                {
                    Err("stale tested plan".into())
                } else {
                    Ok(())
                }
            },
        )?;
        for p in pipes.values_mut() {
            p.slots[0].scanout = true;
        }
        state.displays.atomic_ready = false;
        self.rescan = false;
        let next = Generation { pipes, inventory };
        if next.pipes.is_empty() {
            self.publish(next, state)?;
        } else {
            self.flight(next.pipes.keys().copied().collect(), Payload::Modes(next));
        }
        Ok(())
    }
    fn publish(&mut self, mut next: Generation, state: &mut AppState) -> NativeResult<()> {
        let layout = next
            .pipes
            .values()
            .map(|p| p.layout.clone())
            .collect::<Vec<_>>();
        self.serial.retain(|key, _| next.pipes.contains_key(key));
        self.stamp.retain(|key, _| next.pipes.contains_key(key));
        state.displays.modes = std::mem::take(&mut next.inventory);
        state.prepare_physical_layout(&layout)?;
        for p in next.pipes.values_mut() {
            let id = state.physical_output(&p.policy, p.mode.into(), p.props.clone(), &p.modes)?;
            let mode = Mode::from(p.mode);
            tracing::info!(connector=%p.policy.name,width_px=mode.size.w,height_px=mode.size.h,refresh_mhz=mode.refresh,scale=p.policy.scale,transform=?p.policy.transform,"physical output enabled");
            p.output = Some(id);
            p.damage = Some(OutputDamageTracker::from_output(
                &state.monitors[&id].output,
            ));
        }
        state.displays.kms.routes = next
            .pipes
            .values()
            .map(|p| (p.policy.name.clone(), p.route.crtc))
            .collect();
        state.displays.kms.published = state.displays.kms.published.saturating_add(1);
        state.scanout_published();
        state.finish_physical_layout();
        let mut old = std::mem::replace(&mut self.active, next);
        old.retired();
        if state.displays.previewing() && self.saved.is_none() {
            self.saved = Some(old);
        }
        state.check_restoration()?;
        state.displays.invalidate();
        state.displays.atomic_ready = self.active.pipes.is_empty();
        if self.active.pipes.is_empty() {
            state.restored_frame();
        }
        self.presented = false;
        self.dirty = true;
        Ok(())
    }
    pub fn finish(
        &mut self,
        epoch: u64,
        c: crtc::Handle,
        meta: Option<DrmEventMetadata>,
        elapsed: Duration,
        state: &mut AppState,
    ) -> NativeResult<()> {
        if epoch != self.epoch || !self.live.live.get() || self.flight.is_none() {
            return Ok(());
        }
        let key = u32::from(c);
        if !self.flight.as_ref().unwrap().fence.expects(epoch, key) {
            return Ok(());
        }
        let meta = meta.ok_or("missing DRM completion metadata")?;
        let seq = meta.sequence;
        if self
            .serial
            .get(&key)
            .is_some_and(|old| seq.wrapping_sub(*old) as i32 <= 0)
        {
            return Ok(());
        }
        let previous = self.serial.insert(key, seq);
        if let smithay::backend::drm::DrmEventTime::Monotonic(stamp) = meta.time {
            if !stamp.is_zero() {
                if let Some(dt) = self
                    .stamp
                    .insert(key, stamp)
                    .and_then(|last| stamp.checked_sub(last))
                {
                    tracing::debug!(
                        crtc = key,
                        kernel_flip_interval_us = dt.as_micros(),
                        sequence_delta = previous.map(|p| seq.wrapping_sub(p)),
                        "KMS completion"
                    );
                }
            }
        }
        if !self.flight.as_mut().unwrap().fence.acknowledge(epoch, key) {
            return Ok(());
        }
        match self.flight.take().unwrap().payload {
            Payload::Modes(next) if self.rescan => {
                // The kernel accepted this generation, but a later hotplug or revert
                // invalidated its logical layout before the last event. Do not expose it.
                let mut old = std::mem::replace(&mut self.active, next);
                old.retired();
                self.presented = false;
            }
            Payload::Modes(next) => self.publish(next, state)?,
            Payload::Frames(rows) => {
                for (c, callbacks) in rows {
                    let p = self.active.pipes.get_mut(&c).ok_or("retired completion")?;
                    p.slots[p.front].scanout = false;
                    p.front ^= 1;
                    p.age = (p.age + 1).min(2);
                    render::deliver(callbacks, elapsed);
                }
                if !self.rescan {
                    self.presented = true;
                    state.displays.atomic_ready = true;
                    state.restored_frame();
                    state.display_presented();
                }
            }
        }
        Ok(())
    }
    pub fn draw(
        &mut self,
        drm: &DrmDevice,
        r: &mut GlesRenderer,
        state: &AppState,
        cursor: &render::Cursor,
    ) -> NativeResult<()> {
        if self.wait() == Some(Duration::ZERO) {
            return Err("card-wide presentation timeout".into());
        }
        self.dirty |= state.dirty;
        if !state.displays.changing_scanout() {
            self.saved.take();
        }
        if self.live.failed.get() {
            return Err("KMS resource retirement failed".into());
        }
        if self.pending() || !self.dirty || self.rescan {
            return Ok(());
        }
        if !self.live.live.get() || !drm.is_active() {
            return Err("revoked card".into());
        }
        self.dirty = false;
        let start = Instant::now();
        let mut rows = BTreeMap::new();
        let mut req = AtomicModeReq::new();
        for (&c, p) in &mut self.active.pipes {
            let back = &mut p.slots[p.front ^ 1];
            let (elements, roots) =
                render::elements(p.output.ok_or("missing output")?, r, state, cursor)?;
            let mut buf = back.bo.export()?;
            let mut fb = r.bind(&mut buf)?;
            let result = p
                .damage
                .as_mut()
                .ok_or("missing damage tracker")?
                .render_output(
                    r,
                    &mut fb,
                    if p.age == 2 { 2 } else { 0 },
                    &elements,
                    [0.055, 0.067, 0.085, 1.],
                )?;
            wait_gpu(&result.sync, start + Duration::from_secs(3))?;
            let callbacks = render::watermarks(roots, &result.states);
            if self.presented && result.damage.is_none() && callbacks.is_empty() {
                continue;
            }
            rows.insert(c, callbacks);
            set(
                &mut req,
                p.route.plane,
                &p.plane_props,
                "FB_ID",
                u32::from(back.fb).into(),
            )?;
        }
        if !rows.is_empty() {
            drm.device_fd()
                .atomic_commit(Flags::NONBLOCK | Flags::PAGE_FLIP_EVENT, req)?;
            tracing::debug!(
                heads = rows.len(),
                submit_us = start.elapsed().as_micros(),
                "queued KMS frame"
            );
            for c in rows.keys() {
                let p = self.active.pipes.get_mut(c).unwrap();
                p.slots[p.front ^ 1].scanout = true;
            }
            self.flight(rows.keys().copied().collect(), Payload::Frames(rows));
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn inactive_untouched_crtcs_do_not_request_impossible_events() {
        let handle = property::Handle::from(std::num::NonZeroU32::new(17).unwrap());
        let mut props = Props::from([
            ("MODE_ID".into(), (handle, 0)),
            ("ACTIVE".into(), (handle, 0)),
        ]);
        let keys = ["MODE_ID", "ACTIVE"];
        assert!(!detach_needed(&props, &keys).unwrap());
        props.get_mut("MODE_ID").unwrap().1 = 22;
        assert!(detach_needed(&props, &keys).unwrap());
        props.remove("ACTIVE");
        assert!(detach_needed(&props, &keys).is_err());
    }
    #[test]
    fn fake_plane_property_inventory_builds_exact_fixed_point_request() {
        let mut properties = BTreeMap::new();
        primary_properties((1920, 1080), 17, 23, |k, v| {
            properties.insert(k, v);
            Ok::<_, ()>(())
        })
        .unwrap();
        assert_eq!(properties.len(), 10);
        assert_eq!(properties["SRC_W"], 1920 << 16);
        assert_eq!(properties["CRTC_H"], 1080);
        assert_eq!(properties["FB_ID"], 23);
        assert_eq!(properties["CRTC_ID"], 17);
        for key in properties.keys() {
            let result =
                primary_properties(
                    (800, 600),
                    1,
                    2,
                    |k, _| if k == *key { Err(k) } else { Ok(()) },
                );
            assert_eq!(result, Err(*key));
        }
    }
    #[test]
    fn failed_release_is_a_fault_but_revocation_or_unknown_scanout_never_issues_rmfb() {
        let l = Lifetime::default();
        l.retire(false, || panic!("revoked"));
        l.live.set(true);
        l.retire(true, || panic!("slot still in use"));
        assert!(!l.failed.get());
        l.retire(false, || {
            Err(std::io::Error::other("fake kernel rejected RMFB"))
        });
        assert!(l.failed.get());
    }
}
