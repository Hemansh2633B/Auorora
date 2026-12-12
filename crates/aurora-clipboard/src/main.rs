//! Clipboard access requires an explicit focused action; changing offers only cancels reads.
mod storage;
use aurora_core::config::{Config, Privacy};
use gtk::{gdk, gio, glib, prelude::*};
use std::{
    cell::{Cell, RefCell},
    collections::VecDeque,
    env,
    path::PathBuf,
    rc::Rc,
    time::Duration,
};
use storage::{Entries, TEXT};
enum Disk {
    Load(Privacy, u64),
    Save(Entries),
    Erase,
}
struct History {
    window: gtk::ApplicationWindow,
    clip: gdk::Clipboard,
    list: gtk::Box,
    note: gtk::Label,
    rows: RefCell<Entries>,
    policy: RefCell<Privacy>,
    epoch: Cell<u64>,
    read: RefCell<Option<glib::JoinHandle<()>>>,
    watch: RefCell<Option<aurora_ui::ProfileWatch>>,
    path: Option<PathBuf>,
    busy: Cell<bool>,
    loading: Cell<Option<u64>>,
    queue: RefCell<VecDeque<Disk>>,
}
impl History {
    fn stop_read(&self) {
        if let Some(job) = self.read.take() {
            job.abort()
        }
    }
    fn ui(self: &Rc<Self>) {
        while let Some(child) = self.list.first_child() {
            self.list.remove(&child)
        }
        for (mime, val) in self.rows.borrow().iter() {
            let label = format!(
                "{} · {mime}",
                val.chars()
                    .take(42)
                    .map(|c| if c == '\n' { ' ' } else { c })
                    .collect::<String>()
            );
            let b = gtk::Button::with_label(&label);
            let clip = self.clip.clone();
            let value = val.clone();
            b.connect_clicked(move |_| clip.set_text(&value));
            self.list.append(&b)
        }
        if self.rows.borrow().is_empty() {
            self.list.append(&gtk::Label::new(Some("History is empty")))
        }
    }
    fn changed(self: &Rc<Self>) {
        self.ui();
        if self.policy.borrow().clipboard_persist && self.loading.get().is_none() {
            self.disk(Disk::Save(self.rows.borrow().clone()))
        }
    }
    fn disk(self: &Rc<Self>, op: Disk) {
        if self.path.is_none() {
            return;
        }
        {
            let mut q = self.queue.borrow_mut();
            match op {
                Disk::Erase => q.clear(),
                Disk::Load(..) => q.retain(|j| matches!(j, Disk::Erase)),
                Disk::Save(_) => q.retain(|j| !matches!(j, Disk::Save(_))),
            }
            q.push_back(op)
        }
        if !self.busy.replace(true) {
            let ui = self.clone();
            let app = self.window.application();
            glib::spawn_future_local(async move {
                let _hold = app.as_ref().map(|a| a.hold());
                while let Some(op) = {
                    let mut q = ui.queue.borrow_mut();
                    q.pop_front()
                } {
                    let Some(path) = ui.path.clone() else { break };
                    let load = match &op {
                        Disk::Load(_, epoch) => Some(*epoch),
                        _ => None,
                    };
                    let result = gio::spawn_blocking(move || match op {
                        Disk::Load(p, e) => storage::load(&path, &p).map(|r| Some((e, r))),
                        Disk::Save(rows) => storage::save(&path, rows).map(|_| None),
                        Disk::Erase => storage::erase(&path).map(|_| None),
                    })
                    .await;
                    if load.is_some() && ui.loading.get() == load {
                        ui.loading.set(None)
                    }
                    match result {
                        Ok(Ok(Some((epoch, mut loaded))))
                            if ui.epoch.get() == epoch && ui.policy.borrow().clipboard_persist =>
                        {
                            ui.rows.borrow_mut().append(&mut loaded);
                            storage::trim(&mut ui.rows.borrow_mut(), &ui.policy.borrow());
                            ui.changed()
                        }
                        Ok(Ok(_)) => (),
                        _ => ui.note.set_text("Private storage unavailable"),
                    }
                }
                ui.busy.set(false);
            });
        }
    }
    fn configure(self: &Rc<Self>, profile: Option<Config>) {
        self.stop_read();
        let old = self.policy.borrow().clipboard_persist;
        let known = profile.is_some();
        let p = profile.map(|c| c.privacy).unwrap_or_default();
        let persist = p.clipboard_persist && self.path.is_some();
        *self.policy.borrow_mut() = p.clone();
        let epoch = self.epoch.get().wrapping_add(1);
        if !persist || !old {
            self.epoch.set(epoch);
            self.loading.set(None);
        }
        storage::trim(&mut self.rows.borrow_mut(), &p);
        self.ui();
        if persist && !old {
            self.loading.set(Some(epoch));
            self.disk(Disk::Load(p, epoch))
        } else if persist {
            self.changed()
        } else if known {
            self.disk(Disk::Erase)
        } else {
            self.queue
                .borrow_mut()
                .retain(|op| matches!(op, Disk::Erase))
        }
    }
    fn clear(self: &Rc<Self>) {
        self.stop_read();
        self.epoch.set(self.epoch.get().wrapping_add(1));
        self.loading.set(None);
        self.rows.borrow_mut().clear();
        self.ui();
        self.disk(Disk::Erase)
    }
    fn keep(self: &Rc<Self>) {
        self.stop_read();
        let fmts = self.clip.formats().mime_types();
        if !self.window.is_active() || !storage::eligible(fmts.iter().map(|s| s.as_str())) {
            self.note.set_text("No eligible plain text selection");
            return;
        }
        let max = self.policy.borrow().clipboard_max_bytes as usize;
        let clip = self.clip.clone();
        let weak = Rc::downgrade(self);
        let job = glib::spawn_future_local(async move {
            let read = async {
                let (stream, mime) = clip
                    .read_future(&TEXT, glib::Priority::DEFAULT)
                    .await
                    .map_err(|_| "Selection unavailable")?;
                let mut bytes = vec![];
                loop {
                    let chunk = stream
                        .read_bytes_future(4096.min(max + 1 - bytes.len()), glib::Priority::DEFAULT)
                        .await
                        .map_err(|_| "Could not keep selection")?;
                    if chunk.is_empty() {
                        break;
                    }
                    bytes.extend_from_slice(chunk.as_ref());
                    if bytes.len() > max {
                        return Err("Too large to keep");
                    }
                }
                let text = String::from_utf8(bytes).map_err(|_| "Invalid plain text")?;
                if text.is_empty() || text.contains('\0') || !TEXT.contains(&mime.as_str()) {
                    return Err("Empty or invalid plain text");
                }
                Ok((mime.to_string(), text))
            };
            let result = glib::future_with_timeout(Duration::from_secs(5), read)
                .await
                .unwrap_or(Err("Selection timed out"));
            if let Some(ui) = weak.upgrade() {
                if ui.window.is_active() {
                    match result {
                        Ok((m, text)) => {
                            ui.rows.borrow_mut().insert(0, (m, text));
                            storage::trim(&mut ui.rows.borrow_mut(), &ui.policy.borrow());
                            ui.changed();
                            ui.note.set_text("Kept in history")
                        }
                        Err(msg) => ui.note.set_text(msg),
                    }
                }
                ui.read.take();
            }
        });
        self.read.replace(Some(job));
    }
    fn new(app: &gtk::Application) -> Rc<Self> {
        let window = gtk::ApplicationWindow::builder()
            .application(app)
            .title("Clipboard history")
            .default_width(380)
            .default_height(340)
            .build();
        let root = gtk::Box::builder()
            .orientation(gtk::Orientation::Vertical)
            .spacing(8)
            .margin_start(12)
            .margin_end(12)
            .margin_top(12)
            .margin_bottom(12)
            .build();
        let bar = gtk::Box::new(gtk::Orientation::Horizontal, 8);
        let keep = gtk::Button::with_mnemonic("_Keep current text");
        let clear = gtk::Button::with_mnemonic("_Clear history");
        bar.append(&keep);
        bar.append(&clear);
        root.append(&bar);
        let note = gtk::Label::new(Some("Nothing saved automatically. Choose text to keep."));
        note.set_wrap(true);
        root.append(&note);
        let list = gtk::Box::new(gtk::Orientation::Vertical, 4);
        root.append(
            &gtk::ScrolledWindow::builder()
                .child(&list)
                .vexpand(true)
                .build(),
        );
        window.set_child(Some(&root));
        let path = env::var_os("XDG_STATE_HOME")
            .filter(|v| !v.is_empty())
            .map(PathBuf::from)
            .or_else(|| env::var_os("HOME").map(|h| PathBuf::from(h).join(".local/state")))
            .filter(|p| p.is_absolute())
            .map(|p| p.join("aurora/clipboard.json"));
        let ui = Rc::new(Self {
            clip: window.clipboard(),
            window,
            list,
            note,
            path,
            policy: RefCell::default(),
            rows: RefCell::default(),
            epoch: Cell::default(),
            read: RefCell::default(),
            watch: RefCell::default(),
            busy: Cell::default(),
            loading: Cell::default(),
            queue: RefCell::default(),
        });
        let weak = Rc::downgrade(&ui);
        keep.connect_clicked(move |_| {
            if let Some(ui) = weak.upgrade() {
                ui.keep()
            }
        });
        let weak = Rc::downgrade(&ui);
        clear.connect_clicked(move |_| {
            if let Some(ui) = weak.upgrade() {
                ui.clear()
            }
        });
        let weak = Rc::downgrade(&ui);
        ui.clip.connect_changed(move |_| {
            if let Some(ui) = weak.upgrade() {
                ui.stop_read()
            }
        });
        let weak = Rc::downgrade(&ui);
        ui.window.connect_is_active_notify(move |w| {
            if !w.is_active() {
                if let Some(ui) = weak.upgrade() {
                    ui.stop_read()
                }
            }
        });
        let weak = Rc::downgrade(&ui);
        ui.window.add_css_class("aurora-chrome");
        let chrome = aurora_ui::Chrome::install();
        ui.watch.replace(Some(aurora_ui::watch_profile(move |p| {
            if let (Some(c), Some(profile)) = (&chrome, &p) {
                c.configure(&profile.shell)
            }
            if let Some(ui) = weak.upgrade() {
                ui.configure(p)
            }
        })));
        ui.ui();
        ui.window.present();
        ui
    }
}
fn main() -> glib::ExitCode {
    if env::var_os("GSK_RENDERER").is_none() {
        env::set_var("GSK_RENDERER", "cairo")
    }
    let app = gtk::Application::builder()
        .application_id("org.aurora.ClipboardHistory")
        .build();
    let state = RefCell::new(None);
    app.connect_activate(move |a| {
        if let Some(w) = a.active_window() {
            w.present()
        } else {
            state.replace(Some(History::new(a)));
        }
    });
    app.run()
}
