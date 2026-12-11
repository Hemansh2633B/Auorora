//! The XWM is an ordinary Wayland client translating X11 roles into our existing XDG policy.
use std::process::{Child, Command, Stdio};

pub(super) struct Adapter(Child);

impl Adapter {
    pub fn start(socket: &str) -> Option<Self> {
        let helper = if cfg!(debug_assertions) {
            concat!(
                env!("CARGO_MANIFEST_DIR"),
                "/../../services/x11/aurora-xwayland"
            )
        } else {
            "/usr/libexec/aurora-xwayland"
        };
        match Command::new(helper)
            .env("WAYLAND_DISPLAY", socket)
            .env_remove("WAYLAND_SOCKET")
            .env_remove("DISPLAY")
            .env_remove("XAUTHORITY")
            .stdin(Stdio::piped())
            .spawn()
        {
            Ok(child) => Some(Self(child)),
            Err(error) => {
                tracing::warn!(%error, "X11 adapter unavailable; keeping Wayland session");
                None
            }
        }
    }
}
impl Drop for Adapter {
    fn drop(&mut self) {
        drop(self.0.stdin.take());
        let _ = self.0.wait();
    }
}
