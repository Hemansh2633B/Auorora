use std::path::PathBuf;

use clap::{Parser, ValueEnum};

/// Aurora compositor command-line options.
#[derive(Debug, Parser)]
#[command(version, about = "Aurora Wayland compositor")]
pub struct Args {
    /// Select a display backend. DRM takes control of an active local seat.
    #[arg(long, value_enum, default_value = "winit")]
    pub backend: Backend,
    /// Optional TOML configuration file (defaults to $XDG_CONFIG_HOME/aurora/config.toml).
    #[arg(long)]
    pub config: Option<PathBuf>,
    /// Inspect read-only host inventory; never open a session or modeset.
    #[arg(long)]
    pub diagnose: bool,
}

/// Available compositor backends.
#[derive(Clone, Copy, Debug, ValueEnum)]
pub enum Backend {
    /// Create an application window inside the current Wayland or X11 session.
    Winit,
    /// Experimental single-GPU native backend.
    Drm,
}
