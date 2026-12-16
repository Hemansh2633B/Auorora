use super::*;
use smithay::{
    backend::{
        drm::DrmDeviceNotifier,
        egl::{EGLContext, EGLDisplay},
        renderer::ImportMemWl,
    },
    reexports::rustix::fs::OFlags,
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
    pub owner: atomic::Card,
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
        epoch: u64,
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
        let (drm, notifier) = DrmDevice::new(fd.clone(), false)?;
        if !drm.is_atomic() {
            return Err("atomic modesetting is required".into());
        }
        let gbm = GbmDevice::new(fd)?;
        // SAFETY: the EGL native display owns a GBM clone for its full lifetime. The GLES context is exclusively driven on this calloop thread.
        let egl = unsafe { EGLDisplay::new(gbm.clone()) }?;
        let context = EGLContext::new(&egl)?;
        let renderer = unsafe { GlesRenderer::new(context) }?;
        Ok((
            Self {
                registration: None,
                owner: atomic::Card::new(epoch),
                renderer,
                gbm,
                drm,
                _lease: lease,
            },
            notifier,
        ))
    }
    pub fn scan(&mut self, s: &mut AppState, allow_empty: bool) -> NativeResult<()> {
        self.owner
            .discover(&self.drm, &self.gbm, &mut self.renderer, s, allow_empty)?;
        s.shm_state.update_formats(self.renderer.shm_formats());
        Ok(())
    }
}
