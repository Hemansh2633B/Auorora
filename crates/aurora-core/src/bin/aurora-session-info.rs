//! Passive login diagnostics. No activation of optional services or seat access.
use std::{
    env, fs, io,
    os::unix::{fs::PermissionsExt, net::UnixDatagram},
    path::{Path, PathBuf},
    process::Command,
    time::Duration,
};
fn live(dir: &Path, name: &str) -> io::Result<String> {
    if !dir.is_absolute()
        || fs::metadata(dir)?.permissions().mode() & 0o077 != 0
        || name.len() <= 8
        || name.len() > 32
        || !name.starts_with("wayland-")
        || !name[8..].bytes().all(|b| b.is_ascii_digit())
    {
        return Err(io::Error::other("Invalid private session location"));
    }
    let path = dir.join(format!("{name}.shell.{}", std::process::id()));
    let s = UnixDatagram::bind(&path)?;
    struct Clean(PathBuf);
    impl Drop for Clean {
        fn drop(&mut self) {
            let _ = fs::remove_file(&self.0);
        }
    }
    let _guard = Clean(path);
    s.set_read_timeout(Some(Duration::from_secs(2)))?;
    s.connect(dir.join(format!("aurora-control-{name}")))?;
    s.send(b"2 info")?;
    let mut b = [0; 32769];
    let n = s.recv(&mut b)?;
    if n == b.len() {
        return Err(io::Error::other("Oversized diagnostic response"));
    }
    Ok(String::from_utf8_lossy(&b[..n]).into_owned())
}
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
    let rt = env::var_os("XDG_RUNTIME_DIR").map(PathBuf::from);
    println!("runtime={rt:?}");
    println!(
        "{}",
        rt.and_then(|d| live(&d, &env::var("WAYLAND_DISPLAY").ok()?).ok())
            .unwrap_or_else(|| "No reachable Aurora compositor".into())
    );
    if env::args().nth(1).as_deref() == Some("--compositor-only") {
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
