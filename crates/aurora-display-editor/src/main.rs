//! A compositor-launched capability client, NOT a session-bus display configurator.
use gtk::{
    glib::{self, ControlFlow, IOCondition},
    prelude::*,
};
use std::{
    cell::{Cell, RefCell},
    io,
    os::{
        fd::{AsFd, AsRawFd},
        unix::net::UnixDatagram,
    },
    rc::Rc,
    time::Duration,
};
const ROTATIONS: [&str; 4] = ["Normal", "Right", "Inverted", "Left"];
struct Output {
    name: String,
    on: bool,
    modes: Vec<String>,
    scale: i32,
    x: i32,
    y: i32,
    rotation: u32,
}
fn parse_inventory(text: &str) -> Option<(bool, Vec<Output>)> {
    let mut lines = text.lines();
    let native = match lines.next()? {
        "drm" => true,
        "winit" => false,
        _ => return None,
    };
    let mut outputs = vec![];
    for line in lines {
        let parts: Vec<_> = line.split_ascii_whitespace().collect();
        let [name, on, current, scale, x, y, rot, modes @ ..] = parts.as_slice() else {
            return None;
        };
        if outputs.len() >= 8 || modes.len() > 64 {
            return None;
        }
        let mut choices = vec![(*current).to_owned()];
        for m in modes {
            if !choices.iter().any(|v| v == m) {
                choices.push((*m).into())
            }
        }
        outputs.push(Output {
            name: (*name).into(),
            on: match *on {
                "1" => true,
                "0" => false,
                _ => return None,
            },
            modes: choices,
            scale: scale.parse().ok()?,
            x: x.parse().ok()?,
            y: y.parse().ok()?,
            rotation: ROTATIONS.iter().position(|r| r == rot)? as u32,
        })
    }
    Some((native, outputs))
}
struct Editor {
    peer: UnixDatagram,
    done: glib::MainLoop,
    name: gtk::ComboBoxText,
    mode: gtk::ComboBoxText,
    rotation: gtk::ComboBoxText,
    scale: gtk::SpinButton,
    x: gtk::SpinButton,
    y: gtk::SpinButton,
    on: gtk::CheckButton,
    note: gtk::Label,
    preview: gtk::Button,
    keep: gtk::Button,
    revert: gtk::Button,
    outputs: RefCell<Vec<Output>>,
    sequence: Cell<Option<u64>>,
    deadline: RefCell<Option<glib::SourceId>>,
}
impl Editor {
    fn send(&self, cmd: &str) {
        if self.peer.send(cmd.as_bytes()).is_err() {
            self.done.quit()
        }
    }
    fn pending(&self, sequence: Option<u64>) {
        self.sequence.set(sequence);
        self.preview
            .set_sensitive(sequence.is_none() && self.name.active().is_some());
        self.keep.set_sensitive(sequence.is_some());
        self.revert.set_sensitive(sequence.is_some());
    }
    fn select(&self) {
        let outputs = self.outputs.borrow();
        let Some(o) = self.name.active().and_then(|i| outputs.get(i as usize)) else {
            return;
        };
        self.on.set_active(o.on);
        self.mode.remove_all();
        for m in &o.modes {
            self.mode.append_text(m)
        }
        self.mode.set_active(Some(0));
        self.scale.set_value(o.scale.into());
        self.x.set_value(o.x.into());
        self.y.set_value(o.y.into());
        self.rotation.set_active(Some(o.rotation));
        self.scale.grab_focus();
    }
    fn apply(&self) {
        if let (Some(name), Some(mode), Some(rot)) = (
            self.name.active_text(),
            self.mode.active_text(),
            self.rotation.active_text(),
        ) {
            self.send(&format!(
                "try {name} {} {mode} {} {} {} {rot}",
                u8::from(self.on.is_active()),
                self.scale.value_as_int(),
                self.x.value_as_int(),
                self.y.value_as_int()
            ))
        }
    }
    fn receive(self: &Rc<Self>, text: &str) {
        if let Some((native, rows)) = parse_inventory(text) {
            self.name.remove_all();
            for row in &rows {
                self.name.append_text(&row.name)
            }
            *self.outputs.borrow_mut() = rows;
            self.name.set_active(Some(0));
            for w in [
                self.x.upcast_ref::<gtk::Widget>(),
                self.y.upcast_ref(),
                self.on.upcast_ref(),
                self.mode.upcast_ref(),
                self.rotation.upcast_ref(),
            ] {
                w.set_sensitive(native)
            }
            self.pending(None);
            self.note.set_text(if self.name.active().is_some() {
                "Session-only preview. Unconfirmed changes revert after 15 seconds."
            } else {
                "No outputs available"
            });
            println!("editor inventory ready");
        } else if let Some(seq) = text.strip_prefix("preview ").and_then(|s| s.parse().ok()) {
            self.pending(Some(seq));
            self.note
                .set_text("Keep this configuration? Reverts in 15 seconds.");
            self.cancel_timer();
            let weak = Rc::downgrade(self);
            self.deadline.replace(Some(glib::timeout_add_local_once(
                Duration::from_secs(16),
                move || {
                    if let Some(ui) = weak.upgrade() {
                        ui.deadline.take();
                        ui.pending(None);
                        ui.send("list")
                    }
                },
            )));
        } else if matches!(text, "kept" | "reverted" | "stale") {
            self.cancel_timer();
            self.pending(None);
            self.send("list")
        } else {
            self.note
                .set_text("Rejected: check mode, overlap, presentation and seat focus.")
        }
    }
    fn cancel_timer(&self) {
        if let Some(timer) = self.deadline.take() {
            timer.remove()
        }
    }
}
fn main() -> Result<(), Box<dyn std::error::Error>> {
    let peer = UnixDatagram::from(io::stdin().as_fd().try_clone_to_owned()?);
    peer.peer_addr()
        .map_err(|_| "Open this editor with the Aurora display shortcut")?;
    peer.set_nonblocking(true)?;
    gtk::init()?;
    let window = gtk::Window::builder()
        .title("Aurora · Display preview")
        .build();
    let grid = gtk::Grid::builder()
        .row_spacing(8)
        .column_spacing(12)
        .margin_start(12)
        .margin_end(12)
        .margin_top(12)
        .margin_bottom(12)
        .build();
    window.set_child(Some(&grid));
    let ui = Rc::new(Editor {
        peer,
        done: glib::MainLoop::new(None, false),
        name: gtk::ComboBoxText::new(),
        mode: gtk::ComboBoxText::new(),
        rotation: gtk::ComboBoxText::new(),
        scale: gtk::SpinButton::with_range(1., 4., 1.),
        x: gtk::SpinButton::with_range(0., 32768., 1.),
        y: gtk::SpinButton::with_range(0., 32768., 1.),
        on: gtk::CheckButton::with_label("Output enabled"),
        note: gtk::Label::new(Some("Connecting…")),
        preview: gtk::Button::with_mnemonic("_Preview"),
        keep: gtk::Button::with_mnemonic("_Keep"),
        revert: gtk::Button::with_mnemonic("_Revert"),
        outputs: RefCell::default(),
        sequence: Cell::default(),
        deadline: RefCell::default(),
    });
    for r in ROTATIONS {
        ui.rotation.append_text(r)
    }
    for (i, (name, w)) in [
        ("Connector", ui.name.upcast_ref::<gtk::Widget>()),
        ("Mode (pixels @ mHz)", ui.mode.upcast_ref()),
        ("Scale", ui.scale.upcast_ref()),
        ("Orientation", ui.rotation.upcast_ref()),
        ("Logical X", ui.x.upcast_ref()),
        ("Logical Y", ui.y.upcast_ref()),
    ]
    .into_iter()
    .enumerate()
    {
        let l = gtk::Label::new(Some(name));
        l.set_xalign(0.);
        l.set_mnemonic_widget(Some(w));
        w.update_property(&[gtk::accessible::Property::Label(name)]);
        grid.attach(&l, 0, i as i32, 1, 1);
        grid.attach(w, 1, i as i32, 1, 1)
    }
    grid.attach(&ui.on, 1, 6, 1, 1);
    ui.note.set_wrap(true);
    ui.note.set_max_width_chars(42);
    grid.attach(&ui.note, 0, 7, 2, 1);
    let buttons = gtk::Box::new(gtk::Orientation::Horizontal, 6);
    for b in [&ui.preview, &ui.keep, &ui.revert] {
        buttons.append(b)
    }
    grid.attach(&buttons, 0, 8, 2, 1);
    let weak = Rc::downgrade(&ui);
    ui.name.connect_changed(move |_| {
        if let Some(ui) = weak.upgrade() {
            ui.select()
        }
    });
    let weak = Rc::downgrade(&ui);
    ui.preview.connect_clicked(move |_| {
        if let Some(ui) = weak.upgrade() {
            ui.apply()
        }
    });
    for (b, verb) in [(&ui.keep, "keep"), (&ui.revert, "revert")] {
        let weak = Rc::downgrade(&ui);
        b.connect_clicked(move |_| {
            if let Some(ui) = weak.upgrade() {
                if let Some(seq) = ui.sequence.get() {
                    ui.send(&format!("{verb} {seq}"))
                }
            }
        });
    }
    ui.pending(None);
    let done = ui.done.clone();
    window.connect_close_request(move |_| {
        done.quit();
        glib::Propagation::Proceed
    });
    window.connect_is_active_notify(|w| {
        if w.is_active() {
            println!("editor focused")
        }
    });
    let weak = Rc::downgrade(&ui);
    let watch = glib::source::unix_fd_add_local(
        ui.peer.as_raw_fd(),
        IOCondition::IN | IOCondition::ERR | IOCondition::HUP,
        move |_, flags| {
            let Some(ui) = weak.upgrade() else {
                return ControlFlow::Break;
            };
            let mut buf = [0; 32769];
            if flags.intersects(IOCondition::ERR | IOCondition::HUP) {
                ui.done.quit()
            } else {
                match ui.peer.recv(&mut buf) {
                    Ok(n) if (1..buf.len()).contains(&n) => match std::str::from_utf8(&buf[..n]) {
                        Ok(text) => ui.receive(text),
                        Err(_) => ui.done.quit(),
                    },
                    Err(e) if e.kind() == io::ErrorKind::WouldBlock => (),
                    _ => ui.done.quit(),
                }
            }
            ControlFlow::Continue
        },
    );
    window.present();
    ui.send("list");
    ui.done.run();
    watch.remove();
    ui.cancel_timer();
    Ok(())
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn inventory() {
        let (native, rows) =
            parse_inventory("winit\nNested 1 640x480@60000 1 0 0 Normal 640x480@60000").unwrap();
        assert!(!native);
        assert_eq!(rows[0].modes.len(), 1);
        assert!(parse_inventory("drm\nbroken").is_none());
    }
}
