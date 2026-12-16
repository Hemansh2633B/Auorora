//! X11 startup-notification on Aurora's authenticated satellite only. An X11
//! sequence is public to that X server: it is NEVER the Wayland focus token.
use rustix::event::{poll, PollFd, PollFlags};
use std::{
    collections::HashSet,
    env,
    io::Read,
    path::PathBuf,
    sync::mpsc,
    time::{Duration, Instant},
};
use x11rb::{
    connection::Connection,
    protocol::{xproto::*, Event},
    rust_connection::RustConnection,
    wrapper::ConnectionExt as _,
};
type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;
pub struct Sequence {
    pub id: String,
    finished: mpsc::Receiver<()>,
}
impl Sequence {
    pub fn begin() -> Option<Self> {
        let display = env::var("DISPLAY").ok()?;
        let n = display.strip_prefix(':')?.parse::<u16>().ok()?;
        let wl = env::var("WAYLAND_DISPLAY").ok()?;
        if wl.contains('/') || !(200..4000).contains(&n) {
            return None;
        }
        let dir = PathBuf::from(env::var_os("XDG_RUNTIME_DIR")?).join(format!("aurora-x11-{wl}"));
        use std::os::unix::fs::OpenOptionsExt;
        let f = std::fs::OpenOptions::new()
            .read(true)
            .custom_flags(
                (rustix::fs::OFlags::NONBLOCK | rustix::fs::OFlags::NOFOLLOW).bits() as i32,
            )
            .open(dir.join("display"))
            .ok()?;
        if !f.metadata().ok()?.is_file() {
            return None;
        }
        let mut value = String::new();
        f.take(6).read_to_string(&mut value).ok()?;
        if env::var_os("XAUTHORITY")? != dir.join("authority") || value != n.to_string() {
            return None;
        }
        let (send, ready) = mpsc::sync_channel(1);
        let (done, finished) = mpsc::sync_channel(1);
        std::thread::Builder::new()
            .name("X11 startup".into())
            .spawn(move || {
                let _ = track(&display, send);
                let _ = done.send(());
            })
            .ok()?;
        Some(Self {
            id: ready.recv_timeout(Duration::from_millis(500)).ok()?,
            finished,
        })
    }
    // Only the separate launch worker waits, never either graphical shell. An
    // unresponsive/disappeared X server cannot hold the process indefinitely.
    pub fn finish(self) {
        let _ = self.finished.recv_timeout(Duration::from_secs(5));
    }
}
struct Wire<'a> {
    c: &'a RustConnection,
    root: u32,
    source: u32,
    begin: u32,
    more: u32,
}
impl Wire<'_> {
    fn send(&self, text: &str) -> Result<()> {
        let mut bytes = text.as_bytes().to_vec();
        bytes.push(0);
        for (i, part) in bytes.chunks(20).enumerate() {
            let mut buf = [0; 20];
            buf[..part.len()].copy_from_slice(part);
            let event = ClientMessageEvent::new(
                8,
                self.source,
                if i == 0 { self.begin } else { self.more },
                buf,
            );
            let sent = self
                .c
                .send_event(false, self.root, EventMask::PROPERTY_CHANGE, event)?;
            if (i + 1) * 20 >= bytes.len() {
                // In particular, do not drop the source connection until the
                // server processed the last fragment of the remove message.
                sent.check()?;
            }
        }
        self.c.flush()?;
        Ok(())
    }
}
fn track(display: &str, ready: mpsc::SyncSender<String>) -> Result<()> {
    let (c, index) = x11rb::connect(Some(display))?;
    let root = c.setup().roots[index].root;
    let source = c.generate_id()?;
    let atom = |s: &[u8]| -> Result<u32> { Ok(c.intern_atom(false, s)?.reply()?.atom) };
    let utf8 = atom(b"UTF8_STRING")?;
    let startup = atom(b"_NET_STARTUP_ID")?;
    c.create_window(
        0,
        source,
        root,
        0,
        0,
        1,
        1,
        0,
        WindowClass::INPUT_ONLY,
        0,
        &CreateWindowAux::new().event_mask(EventMask::PROPERTY_CHANGE),
    )?;
    c.change_property8(
        PropMode::REPLACE,
        source,
        AtomEnum::WM_NAME,
        AtomEnum::STRING,
        b"Aurora",
    )?;
    // Unlike waiting for a reply, waiting for an unsolicited event does not
    // flush x11rb’s write buffer. Submit the property before waiting on it.
    c.flush()?;
    let time = loop {
        if let Event::PropertyNotify(e) = c.wait_for_event()? {
            if e.window == source {
                break e.time;
            }
        }
    };
    c.change_window_attributes(
        root,
        &ChangeWindowAttributesAux::new().event_mask(EventMask::SUBSTRUCTURE_NOTIFY),
    )?
    .check()?;
    let wire = Wire {
        c: &c,
        source,
        root,
        begin: atom(b"_NET_STARTUP_INFO_BEGIN")?,
        more: atom(b"_NET_STARTUP_INFO")?,
    };
    let mut random = [0; 8];
    std::fs::File::open("/dev/urandom")?.read_exact(&mut random)?;
    let id = format!("aurora-{:016x}_TIME{time}", u64::from_ne_bytes(random));
    wire.send(&format!("new: ID={id} NAME=Aurora SCREEN={index}"))?;
    let end = Instant::now() + Duration::from_secs(4);
    let mut matched = false;
    let mut watched = HashSet::new();
    if ready.send(id.clone()).is_ok() {
        while Instant::now() < end && !matched {
            // Bound work even when an unrelated X client floods the root with events.
            let mut drained = false;
            for _ in 0..64 {
                let Some(event) = c.poll_for_event()? else {
                    drained = true;
                    break;
                };
                let window = match event {
                    Event::MapNotify(e) => {
                        // Clients can publish the ID immediately *after* mapping.
                        // Subscribe before reading it so the check cannot miss a change.
                        if watched.len() < 64 && watched.insert(e.window) {
                            let mask = ChangeWindowAttributesAux::new()
                                .event_mask(EventMask::PROPERTY_CHANGE);
                            let _ = c.change_window_attributes(e.window, &mask)?.check();
                        }
                        e.window
                    }
                    Event::PropertyNotify(e)
                        if e.atom == startup && watched.contains(&e.window) =>
                    {
                        e.window
                    }
                    _ => continue,
                };
                if let Ok(value) = c
                    .get_property(false, window, startup, utf8, 0, 128)?
                    .reply()
                {
                    if value.format == 8
                        && value.bytes_after == 0
                        && value.value.strip_suffix(&[0]).unwrap_or(&value.value) == id.as_bytes()
                        && c.get_window_attributes(window)?
                            .reply()
                            .is_ok_and(|a| a.map_state == MapState::VIEWABLE)
                    {
                        matched = true;
                        break;
                    }
                }
            }
            if drained && !matched {
                let dur = end.saturating_duration_since(Instant::now());
                if dur.is_zero() {
                    break;
                }
                poll(
                    &mut [PollFd::new(c.stream(), PollFlags::IN)],
                    Some(&dur.try_into()?),
                )?;
            }
        }
    }
    wire.send(&format!("remove: ID={id}"))?;
    Ok(())
}
