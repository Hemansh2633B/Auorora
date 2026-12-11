#[cfg(feature = "native")]
pub mod drm;
mod server;
mod winit;
mod x11;

use std::{error::Error, sync::atomic::AtomicBool, sync::Arc};

use aurora_core::config::Config;

/// Start the nested Winit (Wayland-or-X11 host) backend.
pub fn run_winit(config: Config) -> Result<(), Box<dyn Error>> {
    winit::run(config)
}

pub(crate) fn running_flag() -> Arc<AtomicBool> {
    Arc::new(AtomicBool::new(true))
}
