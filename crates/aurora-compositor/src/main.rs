mod backend;
mod cli;
mod control;
mod diagnose;
mod state;

use std::error::Error;

use aurora_core::config::Config;
use clap::Parser;
use tracing::info;

fn main() {
    if let Err(error) = run() {
        eprintln!("aurora-compositor: {error}");
        std::process::exit(1);
    }
}

fn run() -> Result<(), Box<dyn Error>> {
    let args = cli::Args::parse();
    if args.diagnose {
        return diagnose::run(args.backend);
    }
    if smithay::reexports::rustix::process::geteuid().is_root() {
        return Err("Run Aurora as an unprivileged graphical-session user".into());
    }
    let config = Config::load(args.config.as_deref())?;

    tracing_subscriber::fmt()
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| tracing_subscriber::EnvFilter::new("info")),
        )
        .with_target(false)
        .init();

    if !diagnose::runtime_valid() {
        return Err(
            "XDG_RUNTIME_DIR must be an owned private 0700 directory in the login session".into(),
        );
    }

    info!(version = env!("CARGO_PKG_VERSION"), backend = ?args.backend, "Starting Aurora");
    match args.backend {
        cli::Backend::Winit => backend::run_winit(config)?,
        cli::Backend::Drm => {
            #[cfg(feature = "native")]
            backend::drm::run(config)?;
            #[cfg(not(feature = "native"))]
            return Err("this binary was built without the native feature".into());
        }
    }
    info!("Aurora compositor stopped cleanly");
    Ok(())
}
