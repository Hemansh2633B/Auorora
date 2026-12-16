use std::{
    io::{self, Read},
    os::{fd::OwnedFd, unix::net::UnixStream},
    path::Path,
    process::{Child, Command, Stdio},
};

pub struct Watch(Child, UnixStream);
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
pub fn battery_label(summary: &str) -> &str {
    summary
        .split(" · ")
        .find(|s| s.starts_with("Charging ") || s.starts_with("Bat "))
        .unwrap_or("Battery unavailable")
}
pub fn checkout_helpers() -> bool {
    cfg!(debug_assertions)
        && ["AURORA_NATIVE_CHECKOUT", "AURORA_ISOLATED_PREVIEW"]
            .iter()
            .any(|k| std::env::var_os(k).as_deref() == Some(std::ffi::OsStr::new("1")))
}

/// A nonblocking, four-byte stream. A short read is not a complete status update.
pub struct Feed {
    stream: UnixStream,
    packet: [u8; 4],
    offset: usize,
}
impl Feed {
    pub fn socket(&self) -> &UnixStream {
        &self.stream
    }
    pub fn receive(&mut self) -> io::Result<Option<String>> {
        match self.stream.read(&mut self.packet[self.offset..]) {
            Ok(0) => Err(io::Error::from(io::ErrorKind::UnexpectedEof)),
            Ok(n) => {
                self.offset += n;
                if self.offset == 4 {
                    self.offset = 0;
                    Ok(Some(summary(self.packet)))
                } else {
                    Ok(None)
                }
            }
            Err(e) if e.kind() == io::ErrorKind::WouldBlock => Ok(None),
            Err(e) => Err(e),
        }
    }
}
pub fn start() -> Option<(Watch, Feed)> {
    let helper = if checkout_helpers() {
        std::env::current_exe()
            .ok()?
            .with_file_name("aurora-status")
    } else {
        Path::new("/usr/libexec/aurora/aurora-status").to_owned()
    };
    if !helper.is_file() {
        return None;
    }
    let (recv, send) = UnixStream::pair().ok()?;
    recv.set_nonblocking(true).ok()?;
    let guard = recv.try_clone().ok()?;
    let child = Command::new(helper)
        .stdin(Stdio::null())
        .stdout(Stdio::from(OwnedFd::from(send)))
        .spawn()
        .ok()?;
    let watch = Watch(child, guard);
    Some((
        watch,
        Feed {
            stream: recv,
            packet: [0; 4],
            offset: 0,
        },
    ))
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
