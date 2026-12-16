//! One native-session worker, anonymous socketpair, bounded outstanding requests.
//! No keyboard stream, public action socket, command strings or bus calls here.
use std::{
    io::{self, Read, Write},
    os::{fd::OwnedFd, unix::net::UnixStream},
    process::{Child, Command, Stdio},
};
pub struct Worker {
    socket: UnixStream,
    child: Option<Child>,
    outstanding: u8,
}
impl Worker {
    #[cfg(test)]
    pub fn fixture() -> (Self, UnixStream) {
        let (socket, peer) = UnixStream::pair().unwrap();
        socket.set_nonblocking(true).unwrap();
        peer.set_nonblocking(true).unwrap();
        (
            Self {
                socket,
                child: None,
                outstanding: 0,
            },
            peer,
        )
    }
    pub fn start() -> io::Result<Self> {
        let program = if cfg!(debug_assertions) {
            std::env::current_exe()?.with_file_name("aurora-hotkeys")
        } else {
            "/usr/libexec/aurora/aurora-hotkeys".into()
        };
        let (socket, peer) = UnixStream::pair()?;
        socket.set_nonblocking(true)?;
        let child = Command::new(program)
            .stdin(Stdio::from(OwnedFd::from(peer)))
            .stdout(Stdio::null())
            .spawn()?;
        Ok(Self {
            socket,
            child: Some(child),
            outstanding: 0,
        })
    }
    pub fn send(&mut self, action: &'static str, output: &str) -> bool {
        let mut ack = [0];
        while self.outstanding > 0 && matches!(self.socket.read(&mut ack), Ok(1)) {
            self.outstanding -= 1;
        }
        // Coalesce excess presses, never let a slow provider accumulate an unbounded backlog.
        if self.outstanding >= 3 {
            return self
                .child
                .as_mut()
                .is_some_and(|c| c.try_wait().is_ok_and(|s| s.is_none()));
        }
        // Fixed-size frame so fragmented stream reads are unambiguous. EOF
        // also terminates the helper if its compositor is killed abruptly.
        let mut frame = [0u8; 96];
        let msg = format!("{action}\n{output}");
        if msg.len() >= frame.len() {
            return false;
        }
        frame[..msg.len()].copy_from_slice(msg.as_bytes());
        if matches!(self.socket.write(&frame),Ok(n) if n==frame.len()) {
            self.outstanding += 1;
            true
        } else {
            let _ = self.socket.shutdown(std::net::Shutdown::Both);
            false
        }
    }
}
impl Drop for Worker {
    fn drop(&mut self) {
        if let Some(c) = &mut self.child {
            let _ = c.kill();
            let _ = c.wait();
        }
    }
}
