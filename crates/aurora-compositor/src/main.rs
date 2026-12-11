mod backend;
mod cli;
mod control;
mod state;

use std::{error::Error, path::PathBuf};

use aurora_core::config::Config;
use clap::Parser;
use tracing::{info, warn};

fn main() {
    if let Err(error) = run() {
        eprintln!("aurora-compositor: {error}");
        std::process::exit(1);
    }
}

fn run() -> Result<(), Box<dyn Error>> {
    let args = cli::Args::parse();
    let config = load_config(args.config)?;

    tracing_subscriber::fmt()
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| tracing_subscriber::EnvFilter::new("info")),
        )
        .with_target(false)
        .init();

    if std::env::var_os("XDG_RUNTIME_DIR").is_none() {
        return Err("XDG_RUNTIME_DIR is not set; start Aurora from a user session".into());
    }

    info!(version = env!("CARGO_PKG_VERSION"), backend = ?args.backend, "Starting Aurora");
    backend::run_winit(config)?;
    info!("Aurora compositor stopped cleanly");
    Ok(())
}

fn load_config(path: Option<PathBuf>) -> Result<Config, Box<dyn Error>> {
    if let Some(path) = path {
        return Ok(Config::read(&path)?);
    }

    let config_path = std::env::var_os("XDG_CONFIG_HOME")
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|home| PathBuf::from(home).join(".config")))
        .map(|base| base.join("aurora/config.toml"));

    if let Some(path) = config_path.filter(|path| path.exists()) {
        info!(path = %path.display(), "Loading compositor configuration");
        return Ok(Config::read(&path)?);
    }

    warn!("No configuration found; using built-in defaults");
    Ok(Config::default())
}
