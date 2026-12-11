use std::path::PathBuf;

use clap::{Parser, ValueEnum};

/// Aurora compositor command-line options.
#[derive(Debug, Parser)]
#[command(version, about = "Aurora's nested Wayland compositor prototype")]
pub struct Args {
    /// Select the nested backend. Direct DRM/KMS is intentionally not available yet.
    #[arg(long, value_enum, default_value = "winit")]
    pub backend: Backend,
    /// Optional TOML configuration file (defaults to $XDG_CONFIG_HOME/aurora/config.toml).
    #[arg(long)]
    pub config: Option<PathBuf>,
}

/// Available compositor backends.
#[derive(Clone, Copy, Debug, ValueEnum)]
pub enum Backend {
    /// Create an application window inside the current Wayland or X11 session.
    Winit,
}
