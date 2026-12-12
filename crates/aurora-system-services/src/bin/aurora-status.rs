//! Only four status bytes leave the helper on its inherited stream, never names or addresses.
use aurora_system_services::{audio, watch, Service};
use gio::glib::{self, ControlFlow, IOCondition};
use std::{
    cell::RefCell,
    io::{self, Write},
    os::{
        fd::{AsFd, AsRawFd},
        unix::net::UnixStream,
    },
    rc::Rc,
};
struct Output {
    peer: UnixStream,
    done: glib::MainLoop,
    latest: [u8; 4],
    last: Option<[u8; 4]>,
    pending: Option<([u8; 4], usize)>,
    writable: bool,
}
impl Output {
    fn drain(&mut self) -> io::Result<()> {
        loop {
            if self.pending.is_none() {
                if self.last == Some(self.latest) {
                    return Ok(());
                }
                self.pending = Some((self.latest, 0));
            }
            let (packet, offset) = self.pending.as_mut().expect("current packet");
            let n = self.peer.write(&packet[*offset..])?;
            if n == 0 {
                return Err(io::ErrorKind::BrokenPipe.into());
            }
            *offset += n;
            if *offset == 4 {
                self.last = Some(*packet);
                self.pending = None;
            }
        }
    }
}
fn update(out: &Rc<RefCell<Output>>, apply: impl FnOnce(&mut [u8; 4])) {
    let mut w = out.borrow_mut();
    apply(&mut w.latest);
    if w.writable {
        return;
    }
    if let Err(e) = w.drain() {
        if e.kind() != io::ErrorKind::WouldBlock {
            w.done.quit();
            return;
        }
        w.writable = true;
        let out = out.clone();
        glib::unix_fd_add_local(w.peer.as_raw_fd(), IOCondition::OUT, move |_, _| {
            let mut w = out.borrow_mut();
            match w.drain() {
                Err(e) if e.kind() == io::ErrorKind::WouldBlock => ControlFlow::Continue,
                r => {
                    w.writable = false;
                    if r.is_err() {
                        w.done.quit()
                    }
                    ControlFlow::Break
                }
            }
        });
    }
}
fn main() -> io::Result<()> {
    let peer = UnixStream::from(io::stdout().as_fd().try_clone_to_owned()?);
    peer.set_nonblocking(true)?;
    let done = glib::MainLoop::new(None, false);
    let stop = done.clone();
    let _peer = glib::unix_fd_add_local(
        peer.as_raw_fd(),
        IOCondition::HUP | IOCondition::ERR,
        move |_, _| {
            stop.quit();
            ControlFlow::Break
        },
    );
    let out = Rc::new(RefCell::new(Output {
        peer,
        done: done.clone(),
        latest: [255, 255, 0, 255],
        last: None,
        pending: None,
        writable: false,
    }));
    update(&out, |_| {});
    let n = out.clone();
    let _net = watch(Service::Network, move |r, _| {
        update(&n, |v| {
            v[0] = r.ok().and_then(|r| r.network_state).unwrap_or(255)
        })
    });
    let p = out.clone();
    let _battery = watch(Service::Power, move |r, _| {
        update(&p, |v| {
            let (percent, charging) = r.ok().and_then(|r| r.battery).unwrap_or((255, false));
            v[1] = percent;
            v[2] = charging.into()
        })
    });
    let _audio = audio::monitor(true, move |r, _| {
        update(&out, |v| {
            v[3] = r
                .ok()
                .and_then(|rows| rows.into_iter().find(|r| r.default))
                .and_then(|r| {
                    r.percent.map(|p| {
                        if r.mute == Some(true) {
                            254
                        } else {
                            p.min(100) as u8
                        }
                    })
                })
                .unwrap_or(255)
        })
    });
    done.run();
    Ok(())
}
