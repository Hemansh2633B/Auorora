//! A compositor-launched capability client, NOT a session-bus display configurator.
mod kept;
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
#[derive(Clone)]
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
/// Stage a saved layout only after validating all rows against today's modes.
/// The compositor independently repeats validation before any live mutation.
fn restore_rows(live: &[Output], primary: &str, body: &str) -> Result<Vec<Output>, &'static str> {
    use aurora_core::{
        display_plan::{plan, Timings},
        native::Connector,
        output::Orientation,
    };
    if !body
        .lines()
        .all(|l| l.split_ascii_whitespace().count() == 7)
    {
        return Err("invalid saved row");
    }
    let (_, saved) = parse_inventory(&format!("winit\n{body}")).ok_or("invalid layout")?;
    let mut rows = live.to_vec();
    let mut inventory = Timings::new();
    let mut targets = Vec::new();
    for r in &mut rows {
        let mut timings = Vec::new();
        for m in &r.modes {
            let (size, refresh) = m.split_once('@').ok_or("invalid timing")?;
            let (w, h) = size.split_once('x').ok_or("invalid size")?;
            timings.push((
                w.parse().map_err(|_| "width")?,
                h.parse().map_err(|_| "height")?,
                refresh.parse().map_err(|_| "refresh")?,
            ));
        }
        inventory.insert(r.name.clone(), timings);
        let o = saved
            .iter()
            .find(|o| o.name == r.name)
            .ok_or("connector set changed")?;
        let i = r
            .modes
            .iter()
            .position(|m| m == &o.modes[0])
            .ok_or("mode is no longer available")?;
        r.modes.swap(0, i);
        (r.on, r.scale, r.rotation, r.x, r.y) = (o.on, o.scale, o.rotation, o.x, o.y);
        let (size, refresh) = r.modes[0].split_once('@').ok_or("invalid timing")?;
        targets.push(Connector {
            name: r.name.clone(),
            enabled: r.on,
            mode: size.into(),
            refresh_mhz: Some(refresh.parse().map_err(|_| "refresh")?),
            scale: r.scale.try_into().map_err(|_| "scale")?,
            x: Some(r.x),
            y: Some(r.y),
            transform: match ROTATIONS[r.rotation as usize] {
                "Right" => Orientation::Right,
                "Left" => Orientation::Left,
                "Inverted" => Orientation::Inverted,
                _ => Orientation::Normal,
            },
        });
    }
    if saved.len() != live.len() {
        return Err("connector set changed");
    }
    plan(0, 0, &inventory, &targets, primary)?;
    Ok(rows)
}
struct Editor {
    generation: Cell<u64>,
    native: Cell<bool>,
    primary: gtk::ComboBoxText,
    stage: gtk::Button,
    load: gtk::Button,
    legacy: gtk::Button,
    pending_record: RefCell<Option<String>>,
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
    awaiting_preview: Cell<bool>,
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
        self.awaiting_preview.set(false);
        self.stage.set_sensitive(sequence.is_none());
        self.load.set_sensitive(sequence.is_none());
        self.legacy.set_sensitive(sequence.is_none());
        self.preview
            .set_sensitive(sequence.is_none() && self.name.active().is_some());
        self.keep.set_sensitive(false);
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
    fn stage(&self) -> Option<()> {
        let idx = self.name.active()? as usize;
        let mut rows = self.outputs.borrow_mut();
        let o = rows.get_mut(idx)?;
        let idx = self.mode.active()? as usize;
        o.modes.swap(0, idx);
        o.on = self.on.is_active();
        o.rotation = self.rotation.active()?;
        o.scale = self.scale.value_as_int();
        o.x = self.x.value_as_int();
        o.y = self.y.value_as_int();
        drop(rows);
        self.select();
        let summary = self
            .outputs
            .borrow()
            .iter()
            .map(Self::row)
            .collect::<Vec<_>>()
            .join("\n");
        self.note.set_text(&summary);
        Some(())
    }
    fn row(o: &Output) -> String {
        format!(
            "{} {} {} {} {} {} {}",
            o.name,
            u8::from(o.on),
            o.modes[0],
            o.scale,
            o.x,
            o.y,
            ROTATIONS[o.rotation as usize]
        )
    }
    fn load_layout(&self) -> Result<(), String> {
        let record = kept::read().map_err(|e| e.to_string())?;
        let (primary, body) = record.split_once('\n').ok_or("missing layout")?;
        let rows = restore_rows(&self.outputs.borrow(), primary, body)?;
        self.primary.set_active(
            rows.iter()
                .position(|r| r.name == primary)
                .map(|i| i as u32),
        );
        self.outputs.replace(rows);
        self.select();
        self.note
            .set_text(&format!("Loaded for review, not applied:\n{body}"));
        Ok(())
    }
    fn begin_submission(&self) {
        self.awaiting_preview.set(true);
        self.preview.set_sensitive(false);
        self.legacy.set_sensitive(false);
    }
    fn apply(&self, single: bool) {
        if self.awaiting_preview.get() || self.sequence.get().is_some() || self.stage().is_none() {
            return;
        }
        let outputs = self.outputs.borrow();
        self.pending_record.take();
        if self.native.get() && (outputs.len() == 1 || single) {
            let Some(row) = self.name.active().and_then(|i| outputs.get(i as usize)) else {
                return;
            };
            self.begin_submission();
            self.send(&format!("try {}", Self::row(row)));
            return;
        }
        if let Some(primary) = self.primary.active_text() {
            let lines = outputs.iter().map(Self::row).collect::<Vec<_>>().join("\n");
            if !self.native.get() {
                self.pending_record
                    .replace(Some(format!("{primary}\n{lines}")));
            }
            self.begin_submission();
            self.send(&format!(
                "batch {} {primary}\n{lines}",
                self.generation.get()
            ));
        }
    }
    fn receive(self: &Rc<Self>, text: &str) {
        let inventory = text.split_once('\n').and_then(|(h, body)| {
            let mut h = h.strip_prefix("inventory ")?.split_whitespace();
            Some((
                h.next()?.parse::<u64>().ok()?,
                h.next()?,
                parse_inventory(body)?,
            ))
        });
        if let Some((generation, primary, (native, rows))) = inventory {
            self.generation.set(generation);
            self.native.set(native);
            self.load.set_visible(!native);
            self.legacy.set_visible(native && rows.len() > 1);
            self.primary.remove_all();
            for r in &rows {
                self.primary.append_text(&r.name)
            }
            self.primary.set_active(
                rows.iter()
                    .position(|r| r.name == primary)
                    .or_else(|| rows.iter().position(|r| r.on))
                    .map(|i| i as u32),
            );
            self.name.remove_all();
            for row in &rows {
                self.name.append_text(&row.name)
            }
            *self.outputs.borrow_mut() = rows;
            self.name.set_active(Some(0));
            self.pending(None);
            self.note.set_text(if self.name.active().is_some() {
                "Stage edits before switching connectors. Preview reverts after 15 seconds unless kept."
            } else {
                "No outputs available"
            });
            println!("editor inventory ready");
        } else if let Some((event, seq)) = text
            .split_once(' ')
            .filter(|(e, _)| matches!(*e, "presented" | "waiting"))
        {
            if let Ok(n) = seq.parse::<u64>() {
                if self.sequence.get() == Some(n) {
                    self.keep.set_sensitive(event == "presented");
                    if event == "presented" {
                        println!("editor preview presented {n}");
                    }
                    self.note.set_text(if event == "presented" {
                        "All enabled outputs presented. Keep this configuration?"
                    } else {
                        "Waiting for presentation; Revert is available."
                    });
                }
            }
        } else if let Some(seq) = text.strip_prefix("preview ").and_then(|s| s.parse().ok()) {
            self.pending(Some(seq));
            self.note
                .set_text("Waiting for all enabled outputs. Reverts after 15 seconds unless kept.");
            self.cancel_timer();
            let weak = Rc::downgrade(self);
            self.deadline.replace(Some(glib::timeout_add_local_once(
                Duration::from_secs(16),
                move || {
                    if let Some(ui) = weak.upgrade() {
                        ui.deadline.take();
                        ui.pending(None);
                        ui.send("list2")
                    }
                },
            )));
        } else if matches!(
            text,
            "kept" | "reverted" | "restoration requested" | "stale"
        ) {
            self.cancel_timer();
            if text == "kept" {
                if let Some(body) = self.pending_record.take() {
                    if let Err(e) = kept::save(&body) {
                        self.pending(None);
                        self.note
                            .set_text(&format!("Kept for this session; could not save: {e}"));
                        return;
                    }
                }
            } else {
                self.pending_record.take();
            }
            self.pending(None);
            self.send("list2")
        } else {
            if self.awaiting_preview.get() {
                self.pending_record.take();
                self.pending(None);
            }
            self.note.set_text(
                if text.starts_with("unsupported:")
                    || text.starts_with("invalid:")
                    || text.starts_with("rollback failed:")
                {
                    text
                } else {
                    "Rejected: check mode, overlap, presentation and seat focus."
                },
            )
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
        primary: gtk::ComboBoxText::new(),
        stage: gtk::Button::with_label("Stage connector"),
        load: gtk::Button::with_label("Load kept layout"),
        legacy: gtk::Button::with_label("Preview just this connector"),
        pending_record: RefCell::default(),
        generation: Cell::default(),
        native: Cell::default(),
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
        awaiting_preview: Cell::default(),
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
        ("Primary output", ui.primary.upcast_ref()),
    ]
    .into_iter()
    .enumerate()
    {
        let l = aurora_ui::label_for(name, w);
        grid.attach(&l, 0, i as i32, 1, 1);
        grid.attach(w, 1, i as i32, 1, 1)
    }
    let extra = gtk::Box::new(gtk::Orientation::Horizontal, 6);
    extra.append(&ui.load);
    extra.append(&ui.legacy);
    grid.attach(&extra, 0, 10, 2, 1);
    grid.attach(&ui.on, 1, 7, 1, 1);
    ui.note.set_wrap(true);
    ui.note.set_max_width_chars(42);
    grid.attach(&ui.note, 0, 8, 2, 1);
    let buttons = gtk::Box::new(gtk::Orientation::Horizontal, 6);
    for b in [&ui.stage, &ui.preview, &ui.keep, &ui.revert] {
        buttons.append(b)
    }
    grid.attach(&buttons, 0, 9, 2, 1);
    let weak = Rc::downgrade(&ui);
    ui.name.connect_changed(move |_| {
        if let Some(ui) = weak.upgrade() {
            ui.select()
        }
    });
    let weak = Rc::downgrade(&ui);
    ui.stage.connect_clicked(move |_| {
        if let Some(ui) = weak.upgrade() {
            ui.stage();
        }
    });
    let weak = Rc::downgrade(&ui);
    ui.load.connect_clicked(move |_| {
        if let Some(ui) = weak.upgrade() {
            if let Err(e) = ui.load_layout() {
                ui.note.set_text(&format!("Cannot load layout: {e}"))
            }
        }
    });
    let weak = Rc::downgrade(&ui);
    ui.legacy.connect_clicked(move |_| {
        if let Some(ui) = weak.upgrade() {
            ui.apply(true)
        }
    });
    let weak = Rc::downgrade(&ui);
    ui.preview.connect_clicked(move |_| {
        if let Some(ui) = weak.upgrade() {
            ui.apply(false)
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
    ui.send("list2");
    ui.done.run();
    watch.remove();
    ui.cancel_timer();
    Ok(())
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn invalid_record_or_new_connector_timings_never_partially_stage() {
        let record = "A 1 640x480@60000 1 0 0 Normal\nB 1 640x480@60000 1 640 0 Normal";
        let (_, live) = parse_inventory(&format!("winit\n{record}")).unwrap();
        assert!(restore_rows(&live, "A", record).is_ok());
        for bad in [
            record.replace(" 640 0", " 10 0"),
            record.replace("B 1", "A 1"),
            record.replace("1 640 0", "5 640 0"),
            format!("{record} extra"),
        ] {
            assert!(restore_rows(&live, "A", &bad).is_err());
        }
        let mut reconnected = live;
        reconnected[1].modes = vec!["640x480@59940".into()];
        assert!(restore_rows(&reconnected, "A", record).is_err());
        assert_eq!(reconnected[1].modes[0], "640x480@59940");
    }
    #[test]
    fn inventory() {
        let (native, rows) =
            parse_inventory("winit\nNested 1 640x480@60000 1 0 0 Normal 640x480@60000").unwrap();
        assert!(!native);
        assert_eq!(rows[0].modes.len(), 1);
        assert!(parse_inventory("drm\nbroken").is_none());
    }
}
