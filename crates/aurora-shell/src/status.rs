//! Read-only fixed-size summaries from a child process; never share compositor control or device fds.
use super::{Kind, Shell};
use smithay_client_toolkit::reexports::calloop::{
    generic::Generic, Interest, LoopHandle, Mode, PostAction,
};
use std::{
    io::{self, Read},
    os::{fd::OwnedFd, unix::net::UnixStream},
    path::Path,
    process::{Child, Command, Stdio},
};

pub(super) struct Watch(Child, UnixStream);
impl Drop for Watch {
    fn drop(&mut self) {
        let _ = self.1.shutdown(std::net::Shutdown::Both);
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(3);
        while matches!(self.0.try_wait(), Ok(None)) && std::time::Instant::now() < deadline {
            std::thread::sleep(std::time::Duration::from_millis(20));
        }
        if matches!(self.0.try_wait(), Ok(None)) {
            let _ = self.0.kill();
        }
        let _ = self.0.wait();
    }
}
fn summary(v: [u8; 4]) -> String {
    let mut parts = Vec::new();
    match v[0] {
        10 | 20 => parts.push("Offline".into()),
        30 | 40 => parts.push("Connecting".into()),
        50 | 60 | 70 => parts.push("Online".into()),
        _ => (),
    }
    if v[1] <= 100 {
        parts.push(format!(
            "{} {}%",
            if v[2] == 1 { "Charging" } else { "Bat" },
            v[1]
        ));
    }
    match v[3] {
        0..=100 => parts.push(format!("Vol {}%", v[3])),
        254 => parts.push("Muted".into()),
        _ => (),
    }
    if parts.is_empty() {
        "Settings".into()
    } else {
        parts.join(" · ")
    }
}
fn source_preview() -> bool {
    cfg!(debug_assertions)
        && std::env::var_os("AURORA_ISOLATED_PREVIEW").as_deref() == Some(std::ffi::OsStr::new("1"))
}
pub(super) fn settings_program() -> &'static str {
    if source_preview() {
        concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../services/settings/aurora-settings"
        )
    } else {
        "/usr/bin/aurora-settings"
    }
}
pub(super) fn start(handle: LoopHandle<'_, Shell>) -> Option<Watch> {
    let helper = Path::new(if !source_preview() {
        "/usr/libexec/aurora/aurora-status"
    } else {
        concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../services/settings/aurora-status"
        )
    });
    if !helper.is_file() {
        return None;
    }
    let (mut recv, send) = UnixStream::pair().ok()?;
    recv.set_nonblocking(true).ok()?;
    let fd = recv.try_clone().ok()?;
    let guard = recv.try_clone().ok()?;
    let child = Command::new(helper)
        .stdin(Stdio::null())
        .stdout(Stdio::from(OwnedFd::from(send)))
        .spawn()
        .ok()?;
    let watch = Watch(child, guard);
    let mut packet = [0u8; 4];
    let mut offset = 0;
    handle
        .insert_source(
            Generic::new(fd, Interest::READ, Mode::Level),
            move |_, _, s| {
                match recv.read(&mut packet[offset..]) {
                    Ok(0) => {
                        s.status.clear();
                        s.invalidate(Kind::Panel);
                        return Ok(PostAction::Remove);
                    }
                    Ok(n) => {
                        offset += n;
                        if offset == 4 {
                            let text = summary(packet);
                            if text != s.status {
                                s.status = text;
                                s.invalidate(Kind::Panel);
                            }
                            offset = 0;
                        }
                    }
                    Err(e) if e.kind() == io::ErrorKind::WouldBlock => (),
                    Err(e) => return Err(e),
                }
                Ok(PostAction::Continue)
            },
        )
        .ok()?;
    Some(watch)
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn no_invented_values() {
        assert_eq!(summary([255, 255, 0, 255]), "Settings");
        assert_eq!(summary([70, 38, 1, 254]), "Online · Charging 38% · Muted");
    }
}
