//! Scope the X display, cookie and server process group to one compositor lifetime.
use rustix::{
    event::{poll, PollFd, PollFlags, Timespec},
    net::{bind, socket_with, AddressFamily, SocketAddrUnix, SocketFlags, SocketType},
    process::{getuid, kill_process_group, pidfd_open, Pid, PidfdFlags, Signal},
};
use std::{
    env,
    fs::{self, File},
    io::{self, IsTerminal, Read, Write},
    os::{
        fd::AsRawFd,
        unix::{ffi::OsStrExt, fs::MetadataExt, net::UnixListener, process::CommandExt},
    },
    path::{Path, PathBuf},
    process::{Child, Command, ExitStatus, Stdio},
    time::{Duration, Instant},
};
type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;
fn wait(fds: &mut [PollFd<'_>], ms: Option<u32>) -> io::Result<bool> {
    let ts = ms.map(|ms| Timespec {
        tv_sec: (ms / 1000).into(),
        tv_nsec: ((ms % 1000) * 1_000_000).into(),
    });
    Ok(poll(fds, ts.as_ref())? != 0)
}
fn stopping(ms: u32) -> io::Result<bool> {
    wait(&mut [PollFd::new(&io::stdin(), PollFlags::IN)], Some(ms))
}
// Scope temp paths individually: never recursively delete a runtime supplied by the caller.
struct Namespace(PathBuf);
impl Drop for Namespace {
    fn drop(&mut self) {
        for n in ["display", "display.tmp", "authority"] {
            let _ = fs::remove_file(self.0.join(n));
        }
        let _ = fs::remove_dir(&self.0);
    }
}
struct SocketPath(PathBuf);
impl Drop for SocketPath {
    fn drop(&mut self) {
        let _ = fs::remove_file(&self.0);
    }
}
struct Group(Child);
impl Drop for Group {
    fn drop(&mut self) {
        let pid = Pid::from_child(&self.0);
        let _ = kill_process_group(pid, Signal::TERM);
        if let Ok(fd) = pidfd_open(pid, PidfdFlags::empty()) {
            let _ = wait(&mut [PollFd::new(&fd, PollFlags::IN)], Some(2000));
        }
        let _ = kill_process_group(pid, Signal::KILL);
        let _ = self.0.wait();
    }
}
// Bound even a wedged readiness probe. A timeout/error is not an auth refusal.
fn bounded(cmd: &mut Command, ms: u32) -> io::Result<(Option<ExitStatus>, Vec<u8>)> {
    let mut child = cmd.stdin(Stdio::null()).stderr(Stdio::null()).spawn()?;
    let result = (|| -> io::Result<_> {
        let fd = pidfd_open(Pid::from_child(&child), PidfdFlags::empty())?;
        if !wait(&mut [PollFd::new(&fd, PollFlags::IN)], Some(ms))? {
            return Ok((None, vec![]));
        }
        let mut data = vec![];
        if let Some(out) = child.stdout.take() {
            out.take(65536).read_to_end(&mut data)?;
        }
        Ok((Some(child.wait()?), data))
    })();
    if !matches!(result, Ok((Some(_), _))) {
        let _ = child.kill();
        let _ = child.wait();
    }
    result
}
fn authority(host: &[u8], display: &str, cookie: &[u8; 16]) -> io::Result<Vec<u8>> {
    let mut data = 256u16.to_be_bytes().to_vec();
    for f in [host, display.as_bytes(), b"MIT-MAGIC-COOKIE-1", cookie] {
        let n = u16::try_from(f.len()).map_err(io::Error::other)?;
        data.extend(n.to_be_bytes());
        data.extend(f);
    }
    Ok(data)
}
fn probe(display: &str, auth: &Path) -> io::Result<Option<bool>> {
    Ok(bounded(
        Command::new("xdpyinfo")
            .env("DISPLAY", display)
            .env("XAUTHORITY", auth)
            .stdout(Stdio::null()),
        800,
    )?
    .0
    .map(|s| s.success()))
}
fn main() -> Result<()> {
    if getuid().is_root() || io::stdin().is_terminal() {
        return Err("Start via the unprivileged compositor".into());
    }
    rustix::process::umask(rustix::fs::Mode::from_raw_mode(0o077));
    let runtime = PathBuf::from(env::var_os("XDG_RUNTIME_DIR").ok_or("No runtime directory")?);
    let wayland = env::var("WAYLAND_DISPLAY")?;
    let m = runtime.symlink_metadata()?;
    if !runtime.is_absolute()
        || !m.is_dir()
        || m.uid() != getuid().as_raw()
        || m.mode() & 0o7777 != 0o700
        || wayland.contains('/')
        || wayland.is_empty()
    {
        return Err("Private Wayland runtime required".into());
    }
    let (status, help) = bounded(
        Command::new("xwayland-satellite")
            .arg("-help")
            .stdout(Stdio::piped()),
        3000,
    )?;
    if !status.is_some_and(|s| s.success()) || !help.windows(9).any(|w| w == b"-listenfd") {
        return Err("Incompatible XWM adapter".into());
    }
    let root = Path::new("/tmp/.X11-unix");
    let m = root.symlink_metadata()?;
    if !m.is_dir() || m.uid() != 0 || m.mode() & 0o1000 == 0 {
        return Err("Unsafe X11 socket directory".into());
    }
    let dir = runtime.join(format!("aurora-x11-{wayland}"));
    fs::create_dir(&dir)?;
    let ns = Namespace(dir);
    let mut random = File::open("/dev/urandom")?;
    let mut endpoint = None;
    for _ in 0..32 {
        let mut n = [0; 2];
        random.read_exact(&mut n)?;
        let num = (200 + u16::from_ne_bytes(n) % 3800).to_string();
        let path = root.join(format!("X{num}"));
        if let Ok(listener) = UnixListener::bind(&path) {
            let path = SocketPath(path);
            let guard = socket_with(
                AddressFamily::UNIX,
                SocketType::STREAM,
                SocketFlags::CLOEXEC,
                None,
            )?;
            bind(
                &guard,
                &SocketAddrUnix::new_abstract_name(path.0.as_os_str().as_bytes())?,
            )?;
            endpoint = Some((num, listener, path, guard));
            break;
        }
    }
    let (num, listener, _path, _abstract) = endpoint.ok_or("No free private X display")?;
    let mut cookie = [0; 16];
    random.read_exact(&mut cookie)?;
    let auth = ns.0.join("authority");
    File::create_new(&auth)?.write_all(&authority(
        rustix::system::uname().nodename().to_bytes(),
        &num,
        &cookie,
    )?)?;
    let display = format!(":{num}");
    let ready = ns.0.join("display");
    for attempt in 0..3 {
        if stopping(attempt * 300)? {
            return Ok(());
        }
        // dup(), unlike try_clone(), makes only this one fd inheritable. This process
        // is single-threaded; drop the duplicate before starting any probe.
        let inherited = rustix::io::dup(&listener)?;
        let child = Command::new("xwayland-satellite")
            .arg(&display)
            .arg("-auth")
            .arg(&auth)
            .arg("-listenfd")
            .arg(inherited.as_raw_fd().to_string())
            .args([
                "-glamor",
                "none",
                "-nolisten",
                "tcp",
                "-nolisten",
                "local",
                "-nolisten",
                "unix",
            ])
            .env("DISPLAY", &display)
            .env("XAUTHORITY", &auth)
            .env("RUST_LOG", "warn")
            .process_group(0)
            .stdin(Stdio::null())
            .spawn()?;
        drop(inherited);
        let group = Group(child);
        let fd = pidfd_open(Pid::from_child(&group.0), PidfdFlags::empty())?;
        let stdin = io::stdin();
        let end = Instant::now() + Duration::from_secs(10);
        while Instant::now() < end {
            let mut fds = [
                PollFd::new(&stdin, PollFlags::IN),
                PollFd::new(&fd, PollFlags::IN),
            ];
            if wait(&mut fds, Some(100))? {
                if !fds[0].revents().is_empty() {
                    return Ok(());
                }
                break;
            }
            if probe(&display, &auth)? != Some(true) {
                continue;
            }
            if probe(&display, Path::new("/dev/null"))? != Some(false) {
                return Err("X server did not prove cookie isolation".into());
            }
            let tmp = ns.0.join("display.tmp");
            fs::write(&tmp, &num)?;
            fs::rename(tmp, &ready)?;
            println!("Authenticated XWayland ready on {display}");
            wait(&mut fds, None)?;
            fs::remove_file(&ready)?;
            if !fds[0].revents().is_empty() {
                return Ok(());
            }
            break;
        }
    }
    Err("X11 adapter restart budget exhausted; native clients unaffected".into())
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn local_authority_is_display_specific() {
        let a = authority(b"host", "201", &[7; 16]).unwrap();
        assert_eq!(&a[..13], b"\x01\x00\x00\x04host\x00\x03201");
        assert_eq!(&a[a.len() - 18..], &[&[0, 16][..], &[7; 16]].concat());
    }
}
