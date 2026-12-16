//! Passive login diagnostics. No activation of optional services or seat access.
use std::{
    env,
    path::{Path, PathBuf},
    process::Command,
};
fn main() {
    if env::args_os().nth(1).as_deref() == Some(std::ffi::OsStr::new("--shell-program")) {
        let args = env::args_os().skip(2).collect::<Vec<_>>();
        let path = match args.as_slice() {
            [] => None,
            [flag, p] if flag == "--config" => Some(Path::new(p)),
            _ => std::process::exit(2),
        };
        match aurora_core::config::Config::load(path) {
            Ok(c) => println!(
                "{}",
                match c.shell.client {
                    aurora_core::config::ShellClient::Gtk => "aurora-gtk-shell",
                    aurora_core::config::ShellClient::Sctk => "aurora-shell",
                }
            ),
            Err(_) => {
                eprintln!("Cannot read Aurora shell preference");
                std::process::exit(1)
            }
        }
        return;
    }
    println!(
        "Aurora {} build {}",
        env!("CARGO_PKG_VERSION"),
        option_env!("AURORA_BUILD_REVISION").unwrap_or("revision not recorded")
    );
    let input = env::args().nth(1).as_deref() == Some("--input");
    let rt = env::var_os("XDG_RUNTIME_DIR").map(PathBuf::from);
    println!("runtime={rt:?}");
    println!(
        "{}",
        rt.and_then(|d| aurora_core::session_query::query(
            &d,
            &env::var("WAYLAND_DISPLAY").ok()?,
            if input {
                aurora_core::session_query::Request::Input
            } else {
                aurora_core::session_query::Request::Session
            }
        )
        .ok())
            .unwrap_or_else(|| "No reachable Aurora compositor".into())
    );
    if input || env::args().nth(1).as_deref() == Some("--compositor-only") {
        return;
    }
    for name in [
        "org.aurora.Settings1",
        "org.freedesktop.Notifications",
        "org.freedesktop.portal.Desktop",
        "org.freedesktop.impl.portal.desktop.aurora",
    ] {
        let state = if env::var_os("DBUS_SESSION_BUS_ADDRESS").is_none() {
            "session bus address not set"
        } else {
            match Command::new("/usr/bin/gdbus")
                .args([
                    "call",
                    "--session",
                    "--timeout",
                    "2",
                    "--dest",
                    "org.freedesktop.DBus",
                    "--object-path",
                    "/org/freedesktop/DBus",
                    "--method",
                    "org.freedesktop.DBus.NameHasOwner",
                    name,
                ])
                .output()
            {
                Ok(r) if r.status.success() => {
                    if r.stdout.starts_with(b"(true,") {
                        "owned"
                    } else {
                        "not owned"
                    }
                }
                _ => "bus unavailable or gdbus missing",
            }
        };
        println!("{name}: {state}")
    }
}
