//! One native-session worker, anonymous socketpair, bounded outstanding requests.
//! No keyboard stream, public action socket, command strings or bus calls here.
use std::{
    io,
    os::{fd::OwnedFd, unix::net::UnixDatagram},
    process::{Child, Command, Stdio},
};
pub struct Worker {
    socket: UnixDatagram,
    child: Child,
    outstanding: u8,
}
impl Worker {
    pub fn start() -> io::Result<Self> {
        let program = if cfg!(debug_assertions) {
            std::env::current_exe()?.with_file_name("aurora-hotkeys")
        } else {
            "/usr/libexec/aurora/aurora-hotkeys".into()
        };
        let (socket, peer) = UnixDatagram::pair()?;
        socket.set_nonblocking(true)?;
        let child = Command::new(program)
            .stdin(Stdio::from(OwnedFd::from(peer)))
            .stdout(Stdio::null())
            .spawn()?;
        Ok(Self {
            socket,
            child,
            outstanding: 0,
        })
    }
    pub fn send(&mut self, action: &'static str) -> bool {
        let mut ack = [0];
        while self.outstanding > 0 && matches!(self.socket.recv(&mut ack), Ok(1)) {
            self.outstanding -= 1;
        }
        // Coalesce excess presses, never let a slow provider accumulate an unbounded backlog.
        if self.outstanding >= 3 {
            return self.child.try_wait().is_ok_and(|s| s.is_none());
        }
        if self.socket.send(action.as_bytes()).is_ok() {
            self.outstanding += 1;
            true
        } else {
            false
        }
    }
}
impl Drop for Worker {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}
