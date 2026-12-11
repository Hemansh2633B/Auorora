//! Read-only diagnostics; never instantiate libseat or open an input/DRM node.
use std::{fs, os::unix::fs::MetadataExt, path::Path};
pub fn run(backend: crate::cli::Backend) -> Result<(), Box<dyn std::error::Error>> {
    let uid = smithay::reexports::rustix::process::geteuid();
    println!(
        "Aurora {} backend={backend:?} native_build={} euid={} unprivileged={}",
        env!("CARGO_PKG_VERSION"),
        cfg!(feature = "native"),
        uid.as_raw(),
        !uid.is_root()
    );
    let valid = runtime_valid();
    println!("runtime_owned_0700={valid} seat_hint={} logind_runtime={} seatd_socket={} (presence is not authorization)",std::env::var("XDG_SEAT").unwrap_or_else(|_|"seat0 (default)".into()),Path::new("/run/systemd/seats").exists(),Path::new("/run/seatd.sock").exists());
    let maps = fs::read_to_string("/proc/self/maps")?;
    for lib in [
        "libdrm.so",
        "libgbm.so",
        "libEGL.so",
        "libudev.so",
        "libinput.so",
        "libseat.so",
        "libxkbcommon.so",
    ] {
        println!(
            "library {lib}: {}",
            if maps
                .lines()
                .any(|l| l.rsplit('/').next().is_some_and(|v| v.starts_with(lib)))
            {
                "loaded"
            } else {
                "not mapped (may load on demand)"
            }
        );
    }
    for (dir, prefix) in [("/sys/class/drm", "card"), ("/sys/class/input", "event")] {
        let entries = fs::read_dir(dir);
        let mut count = 0;
        if let Ok(rd) = entries {
            for e in rd.flatten().take(256) {
                let name = e.file_name();
                let n = name.to_string_lossy();
                if !n.starts_with(prefix) {
                    continue;
                }
                count += 1;
                if prefix == "event" {
                    let kind = fs::read_to_string(e.path().join("device/name")).unwrap_or_default();
                    println!("input {n}: {}", kind.trim());
                } else if let Ok(driver) = fs::read_link(e.path().join("device/driver")) {
                    println!("{n} driver={:?}", driver.file_name());
                }
                let status = fs::read_to_string(e.path().join("status")).unwrap_or_default();
                let modes = fs::read_to_string(e.path().join("modes")).unwrap_or_default();
                println!(
                    "{n} {} {}",
                    status.trim(),
                    modes.lines().take(64).collect::<Vec<_>>().join(",")
                );
            }
        }
        println!("{dir}: {count} matching devices");
    }
    println!("native linked development families: {}. Runtime EGL/GBM format support and seat authorization require an active seat test.",if cfg!(feature="native"){"drm gbm EGL udev libinput libseat xkbcommon"}else{"native backend disabled"});
    Ok(())
}

pub fn runtime_valid() -> bool {
    let uid = smithay::reexports::rustix::process::geteuid();
    std::env::var_os("XDG_RUNTIME_DIR")
        .and_then(|p| fs::metadata(p).ok())
        .is_some_and(|m| m.is_dir() && m.uid() == uid.as_raw() && m.mode() & 0o777 == 0o700)
}
