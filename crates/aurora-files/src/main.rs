use aurora_ui::file_clipboard as clipboard;
mod listing;
mod manager;
mod resources;
mod trash;
use aurora_ui::transfer;
use gtk::{gio, glib, prelude::*};
use std::{
    cell::{Cell, RefCell},
    collections::VecDeque,
    path::PathBuf,
    rc::Rc,
    sync::{
        atomic::{AtomicBool, AtomicU64, Ordering},
        Arc,
    },
    time::Duration,
};
const PAGE: usize = 128;
#[derive(Clone)]
struct Item {
    file: gio::File,
    name: String,
    dir: bool,
    link: bool,
    hidden: bool,
    bytes: i64,
    mime: String,
    modified: i64,
}
struct Job {
    src: PathBuf,
    dest: PathBuf,
    cut: bool,
    both: bool,
}
struct View {
    queue: RefCell<VecDeque<Job>>,
    history: RefCell<VecDeque<String>>,
    reveal: RefCell<Vec<gio::File>>,
    crumbs: gtk::Box,
    win: glib::WeakRef<gtk::ApplicationWindow>,
    cwd: RefCell<gio::File>,
    back: RefCell<VecDeque<gio::File>>,
    forward: RefCell<Vec<gio::File>>,
    generation: Cell<u64>,
    items: RefCell<Arc<Vec<Item>>>,
    revision: Cell<u64>,
    rendering: Cell<bool>,
    visible: RefCell<Vec<Item>>,
    grid: gtk::FlowBox,
    search: gtk::SearchEntry,
    location: gtk::Entry,
    status: gtk::Label,
    hidden: gtk::CheckButton,
    icons: gtk::CheckButton,
    size: gtk::CheckButton,
    page: Cell<usize>,
    reading_clip: Cell<bool>,
    busy: Cell<bool>,
    cancel: Arc<AtomicBool>,
    both: gtk::CheckButton,
    places: gtk::Box,
    marks: RefCell<Vec<String>>,
    volume: gio::VolumeMonitor,
}
async fn enumerate(
    file: &gio::File,
    generation: &Cell<u64>,
    expected: u64,
) -> Result<Vec<Item>, glib::Error> {
    let attrs="standard::name,standard::display-name,standard::type,standard::is-symlink,standard::size,standard::is-hidden,standard::content-type,time::modified";
    let en = file
        .enumerate_children_future(
            attrs,
            gio::FileQueryInfoFlags::NOFOLLOW_SYMLINKS,
            glib::Priority::DEFAULT,
        )
        .await?;
    let mut found = vec![];
    while generation.get() == expected && found.len() < 32768 {
        let batch = en.next_files_future(128, glib::Priority::DEFAULT).await?;
        if batch.is_empty() {
            break;
        }
        for info in batch {
            found.push(Item {
                file: en.child(&info),
                name: info.display_name().into(),
                dir: info.file_type() == gio::FileType::Directory,
                link: info.is_symlink(),
                hidden: info.is_hidden(),
                bytes: info.size(),
                mime: info.content_type().unwrap_or_default().to_string(),
                modified: info.attribute_uint64("time::modified") as i64,
            })
        }
    }
    Ok(found)
}
impl View {
    fn go(self: &Rc<Self>, file: gio::File, remember: bool) {
        if !file.is_native() {
            if let Some(app) = self.win.upgrade().and_then(|w| w.application()) {
                resources::open(&app, file, true);
                self.location.set_text(&self.cwd.borrow().parse_name());
            }
            return;
        }
        if remember && !self.cwd.borrow().equal(&file) {
            let mut back = self.back.borrow_mut();
            if back.len() == 64 {
                back.pop_front();
            }
            back.push_back(self.cwd.borrow().clone());
            self.forward.borrow_mut().clear();
        }
        while let Some(c) = self.crumbs.first_child() {
            self.crumbs.remove(&c)
        }
        let mut trail = vec![file.clone()];
        while trail.len() < 6 {
            if let Some(parent) = trail.last().and_then(|f| f.parent()) {
                trail.push(parent)
            } else {
                break;
            }
        }
        for f in trail.into_iter().rev() {
            let b = gtk::Button::with_label(
                &f.basename()
                    .map_or_else(|| "/".into(), |n| n.to_string_lossy().into_owned()),
            );
            let weak = Rc::downgrade(self);
            b.connect_clicked(move |_| {
                if let Some(v) = weak.upgrade() {
                    v.go(f.clone(), true)
                }
            });
            self.crumbs.append(&b)
        }
        self.location.set_text(&file.parse_name());
        self.cwd.replace(file.clone());
        self.items.replace(Default::default());
        self.revision.set(self.revision.get().wrapping_add(1));
        self.visible.borrow_mut().clear();
        while let Some(c) = self.grid.first_child() {
            self.grid.remove(&c)
        }
        self.page.set(0);
        self.status.set_text("Loading…");
        let gen = self.generation.get().wrapping_add(1);
        self.generation.set(gen);
        let view = self.clone();
        glib::spawn_future_local(async move {
            let result = enumerate(&file, &view.generation, gen).await;
            if gen == view.generation.get() {
                match result {
                    Ok(items) => {
                        view.items.replace(Arc::new(items));
                        view.render()
                    }
                    Err(e) => view.status.set_text(&e.to_string()),
                }
            }
        });
    }
    fn reload(self: &Rc<Self>) {
        let f = self.cwd.borrow().clone();
        self.go(f, false)
    }
    fn render(self: &Rc<Self>) {
        self.revision.set(self.revision.get().wrapping_add(1));
        if self.rendering.replace(true) {
            return;
        }
        let v = self.clone();
        glib::spawn_future_local(async move {
            loop {
                let rev = v.revision.get();
                let generation = v.generation.get();
                let items = v.items.borrow().clone();
                let query = v.search.text().to_lowercase();
                let hidden = v.hidden.is_active();
                let size = v.size.is_active();
                let number = v.page.get();
                let reveal = v.reveal.borrow().iter().filter_map(|f| f.path()).collect();
                let result = gio::spawn_blocking(move || {
                    listing::page(&items, &query, hidden, size, number, &reveal)
                })
                .await;
                if generation != v.generation.get() && v.items.borrow().is_empty() {
                    break;
                }
                if rev != v.revision.get() {
                    continue;
                }
                if let Ok(p) = result {
                    v.draw(p)
                }
                break;
            }
            v.rendering.set(false);
        });
    }
    fn draw(self: &Rc<Self>, result: listing::Page) {
        while let Some(c) = self.grid.first_child() {
            self.grid.remove(&c)
        }
        let listing::Page {
            rows,
            number: page,
            count: n,
        } = result;
        let pending = self.reveal.take();
        self.page.set(page);
        let icons = self.icons.is_active();
        self.grid
            .set_max_children_per_line(if icons { 8 } else { 1 });
        for i in &rows {
            let row = gtk::Box::new(
                if icons {
                    gtk::Orientation::Vertical
                } else {
                    gtk::Orientation::Horizontal
                },
                8,
            );
            let image = gtk::Image::from_icon_name(if i.link {
                "emblem-symbolic-link"
            } else if i.dir {
                "folder"
            } else {
                "text-x-generic"
            });
            if !i.dir && !i.link && !i.mime.is_empty() {
                image.set_from_gicon(&gio::content_type_get_icon(&i.mime));
            }
            row.append(&image);
            let l = gtk::Label::new(Some(&i.name));
            l.set_ellipsize(gtk::pango::EllipsizeMode::Middle);
            l.set_max_width_chars(if icons { 16 } else { 60 });
            row.append(&l);
            if !icons && !i.dir {
                row.append(&gtk::Label::new(Some(&format!("{} B", i.bytes))))
            }
            row.set_tooltip_text(Some(&i.name));
            let child = gtk::FlowBoxChild::new();
            child.set_child(Some(&row));
            self.grid.insert(&child, -1);
            clipboard::drag_file(&child, i.file.clone());
            let file = i.file.clone();
            let weak = Rc::downgrade(self);
            let target = child.downgrade();
            aurora_ui::item_menu(
                &child,
                &[
                    ("copy", "Copy"),
                    ("cut", "Cut"),
                    ("open-with", "Open With…"),
                    ("rename", "Rename…"),
                    ("trash", "Move to trash…"),
                    ("properties", "Properties"),
                ],
                move |action| {
                    if let (Some(v), Some(c)) = (weak.upgrade(), target.upgrade()) {
                        if c.index() < 0
                            || !v
                                .visible
                                .borrow()
                                .get(c.index() as usize)
                                .is_some_and(|i| i.file.equal(&file))
                        {
                            return;
                        }
                        v.grid.unselect_all();
                        v.grid.select_child(&c);
                        match action {
                            "copy" => v.cmd("copy"),
                            "cut" => v.cmd("cut"),
                            "open-with" => v.cmd("open-with"),
                            "rename" => v.cmd("rename"),
                            "trash" => v.cmd("trash"),
                            _ => v.cmd("properties"),
                        }
                    }
                },
            );
        }
        let mut focused = false;
        for (i, item) in rows.iter().enumerate() {
            if pending.iter().any(|p| p.equal(&item.file)) {
                if let Some(child) = self.grid.child_at_index(i as i32) {
                    if !focused {
                        child.grab_focus();
                        focused = true;
                    }
                    self.grid.select_child(&child)
                }
            }
        }
        self.visible.replace(rows);
        if focused {
            self.status
                .set_text(&format!("{} selected", self.grid.selected_children().len()));
            return;
        }
        self.status.set_text(&if n == 0 {
            "No matching items".into()
        } else {
            format!(
                "{n} items · page {} of {}{}",
                page + 1,
                n.div_ceil(PAGE),
                if self.items.borrow().len() >= 32768 {
                    " · enumeration limit reached"
                } else {
                    ""
                }
            )
        });
    }
    fn selected(&self) -> Vec<Item> {
        self.grid
            .selected_children()
            .iter()
            .filter_map(|r| self.visible.borrow().get(r.index() as usize).cloned())
            .collect()
    }
    fn places(self: &Rc<Self>) {
        while let Some(c) = self.places.first_child() {
            self.places.remove(&c)
        }
        let add = |text: &str, f: gio::File| {
            let b = gtk::Button::with_label(text);
            let v = Rc::downgrade(self);
            b.connect_clicked(move |_| {
                if let Some(v) = v.upgrade() {
                    v.go(f.clone(), true)
                }
            });
            self.places.append(&b)
        };
        add("Home", gio::File::for_path(glib::home_dir()));
        let trash = gtk::Button::with_label("Trash");
        let window = self.win.clone();
        trash.connect_clicked(move |_| {
            if let Some(app) = window.upgrade().and_then(|w| w.application()) {
                trash::open(&app);
            }
        });
        self.places.append(&trash);
        for d in [
            glib::UserDirectory::Documents,
            glib::UserDirectory::Downloads,
            glib::UserDirectory::Pictures,
            glib::UserDirectory::Videos,
            glib::UserDirectory::Music,
        ] {
            if let Some(p) = glib::user_special_dir(d) {
                if p != glib::home_dir() {
                    add(&format!("{d:?}"), gio::File::for_path(p))
                }
            }
        }
        for m in self.volume.mounts().into_iter().take(32) {
            add(&m.name(), m.root());
            if m.can_unmount() {
                let b = gtk::Button::with_label(&format!("Unmount {}", m.name()));
                let weak = Rc::downgrade(self);
                b.connect_clicked(move |_| {
                    if let Some(v) = weak.upgrade() {
                        let op = gtk::MountOperation::new(v.win.upgrade().as_ref());
                        let m = m.clone();
                        glib::spawn_future_local(async move {
                            if let Err(e) = m
                                .unmount_with_operation_future(
                                    gio::MountUnmountFlags::NONE,
                                    Some(&op),
                                )
                                .await
                            {
                                v.status.set_text(&e.to_string())
                            }
                        });
                    }
                });
                self.places.append(&b)
            }
        }
        for disk in self
            .volume
            .volumes()
            .into_iter()
            .filter(|v| v.can_mount() && v.get_mount().is_none())
            .take(32)
        {
            let b = gtk::Button::with_label(&format!("Mount {}", disk.name()));
            let weak = Rc::downgrade(self);
            b.connect_clicked(move |_| {
                if let Some(v) = weak.upgrade() {
                    let op = gtk::MountOperation::new(v.win.upgrade().as_ref());
                    let disk = disk.clone();
                    glib::spawn_future_local(async move {
                        if let Err(e) = disk
                            .mount_future(gio::MountMountFlags::NONE, Some(&op))
                            .await
                        {
                            v.status.set_text(&e.to_string())
                        }
                    });
                }
            });
            self.places.append(&b)
        }
        for uri in self.marks.borrow().iter() {
            let f = gio::File::for_uri(uri);
            add(
                &format!("★ {}", f.basename().unwrap_or_default().to_string_lossy()),
                f,
            )
        }
    }
    async fn prompt(&self, title: &str, initial: Option<&str>) -> Option<String> {
        let w = self.win.upgrade()?;
        if initial.is_none() {
            return aurora_ui::confirm(
                &w,
                title,
                "This operation affects the selected items.",
                "Confirm",
            )
            .await
            .then(String::new);
        }
        let d = gtk::Dialog::builder()
            .title(title)
            .transient_for(&w)
            .modal(true)
            .build();
        let e = gtk::Entry::new();
        if let Some(t) = initial {
            e.set_text(t);
            e.set_activates_default(true);
            d.content_area().append(&e)
        } else {
            d.content_area().append(&gtk::Label::new(Some(title)))
        }
        d.add_buttons(&[
            ("Cancel", gtk::ResponseType::Cancel),
            ("Confirm", gtk::ResponseType::Ok),
        ]);
        d.set_default_response(if initial.is_some() {
            gtk::ResponseType::Ok
        } else {
            gtk::ResponseType::Cancel
        });
        let ok = d.run_future().await == gtk::ResponseType::Ok;
        d.destroy();
        ok.then(|| e.text().to_string())
    }
    fn start_queue(self: &Rc<Self>) {
        if self.busy.replace(true) {
            return;
        }
        let v = self.clone();
        glib::spawn_future_local(async move {
            loop {
                let job = v.queue.borrow_mut().pop_front();
                let Some(job) = job else { break };
                v.cancel.store(false, Ordering::Relaxed);
                let cancel = v.cancel.clone();
                let bytes = Arc::new(AtomicU64::new(0));
                let count = bytes.clone();
                let total = Arc::new(AtomicU64::new(0));
                let size = total.clone();
                let started = std::time::Instant::now();
                let weak = Rc::downgrade(&v);
                let progress = glib::timeout_add_local(Duration::from_millis(250), move || {
                    if let Some(v) = weak.upgrade() {
                        let n = count.load(Ordering::Relaxed);
                        let t = size.load(Ordering::Relaxed);
                        let suffix = if n > 0 && t >= n {
                            format!(
                                " · {:.1} seconds remaining",
                                started.elapsed().as_secs_f64() * (t - n) as f64 / n as f64
                            )
                        } else {
                            String::new()
                        };
                        v.status.set_text(&format!(
                            "{n} bytes transferred{suffix} · {} queued",
                            v.queue.borrow().len()
                        ));
                    }
                    glib::ControlFlow::Continue
                });
                let name = job
                    .src
                    .file_name()
                    .unwrap_or_default()
                    .to_string_lossy()
                    .into_owned();
                let r = gio::spawn_blocking(move || {
                    if let Ok(m) = std::fs::symlink_metadata(&job.src) {
                        if m.is_file() {
                            total.store(m.len(), Ordering::Relaxed)
                        }
                    }
                    transfer::run(&job.src, &job.dest, job.cut, job.both, &cancel, &bytes)
                })
                .await;
                progress.remove();
                let line = match r {
                    Ok(Ok(_)) => format!("Completed: {name}"),
                    Ok(Err(e)) => format!("{name}: {e}"),
                    Err(_) => format!("Worker stopped: {name}"),
                };
                v.status.set_text(&line);
                {
                    let mut h = v.history.borrow_mut();
                    if h.len() >= 32 {
                        h.pop_front();
                    }
                    h.push_back(line);
                }
                if v.win.upgrade().is_none() {
                    break;
                }
            }
            v.busy.set(false);
            v.reload();
        });
    }
    fn cmd(self: &Rc<Self>, key: &'static str) {
        let v = self.clone();
        let dir = self.cwd.borrow().clone();
        let sel = self.selected();
        match key {
            "refresh" => v.reload(),
            "location" => {
                v.location.grab_focus();
                v.location.select_region(0, -1);
            }
            "filter" => {
                v.search.grab_focus();
            }
            "new-window" => {
                if let Some(app) = v.win.upgrade().and_then(|w| w.application()) {
                    open_at(&app, dir, vec![])
                }
            }
            "up" => {
                if let Some(p) = dir.parent() {
                    v.go(p, true)
                }
            }
            "back" | "forward" => {
                let f = if key == "back" {
                    v.back.borrow_mut().pop_back()
                } else {
                    v.forward.borrow_mut().pop()
                };
                if let Some(f) = f {
                    if key == "back" {
                        v.forward.borrow_mut().push(dir)
                    } else {
                        v.back.borrow_mut().push_back(dir)
                    }
                    v.go(f, false)
                }
            }
            "prev" | "next" => {
                v.page.set(if key == "next" {
                    v.page.get() + 1
                } else {
                    v.page.get().saturating_sub(1)
                });
                v.render()
            }
            "all" => v.grid.select_all(),
            "cancel" => {
                v.queue.borrow_mut().clear();
                v.cancel.store(true, Ordering::Relaxed)
            }
            "copy" | "cut" => {
                let p: Vec<_> = sel.iter().filter_map(|i| i.file.path()).collect();
                let n = p.len();
                match clipboard::write(&v.grid.clipboard(), p, key == "cut") {
                    Ok(()) => v.status.set_text(&format!("{n} items ready to paste")),
                    Err(e) => v.status.set_text(&e),
                }
            }
            "paths" => v.grid.clipboard().set_text(
                &sel.iter()
                    .map(|i| i.file.parse_name().to_string())
                    .collect::<Vec<_>>()
                    .join("\n"),
            ),
            "open-with" => {
                let Some(item) = sel.first().filter(|i| !i.link && !i.dir) else {
                    v.status.set_text("Select a regular file");
                    return;
                };
                let candidates = aurora_shell_common::launch::handlers(&item.mime);
                if candidates.is_empty() {
                    v.status
                        .set_text("No registered application handles this type");
                    return;
                }
                let Some(w) = v.win.upgrade() else {
                    return;
                };
                let dialog = gtk::Dialog::builder()
                    .transient_for(&w)
                    .destroy_with_parent(true)
                    .modal(true)
                    .title("Open With")
                    .build();
                let combo = gtk::ComboBoxText::new();
                for app in &candidates {
                    combo.append_text(&app.display_name());
                }
                combo.set_active(Some(0));
                dialog.content_area().append(&combo);
                let remember = gtk::CheckButton::with_label("Set as default for this file type");
                dialog.content_area().append(&remember);
                dialog.add_buttons(&[
                    ("Cancel", gtk::ResponseType::Cancel),
                    ("Open", gtk::ResponseType::Ok),
                ]);
                let item = item.clone();
                glib::spawn_future_local(async move {
                    let accepted = dialog.run_future().await == gtk::ResponseType::Ok;
                    dialog.destroy();
                    if !accepted {
                        return;
                    }
                    let Some(id) = combo
                        .active()
                        .and_then(|n| candidates.get(n as usize))
                        .and_then(|a| a.id())
                    else {
                        return;
                    };
                    match aurora_shell_common::launch::open(&id, &[item.file]).await {
                        Err(e) => v.status.set_text(&e),
                        Ok(()) if remember.is_active() => {
                            if !aurora_shell_common::launch::registered(&id)
                                .is_some_and(|a| a.set_as_default_for_type(&item.mime).is_ok())
                            {
                                v.status
                                    .set_text("Opened file but could not set the default");
                            }
                        }
                        Ok(()) => (),
                    }
                });
            }
            "properties" => {
                if let Some(i) = sel.first() {
                    v.status.set_text(&format!(
                        "{} · {} bytes · {} · {} · modified {}",
                        i.file.parse_name(),
                        i.bytes,
                        if i.link {
                            "symlink"
                        } else if i.dir {
                            "directory"
                        } else {
                            "file"
                        },
                        i.mime,
                        glib::DateTime::from_unix_local(i.modified)
                            .ok()
                            .and_then(|d| d.format("%Y-%m-%d %H:%M").ok())
                            .unwrap_or_default()
                    ))
                }
            }
            "bookmark" => {
                let uri = dir.uri().to_string();
                {
                    let mut marks = v.marks.borrow_mut();
                    if marks.contains(&uri) {
                        marks.retain(|s| s != &uri)
                    } else if marks.len() < 64 {
                        marks.push(uri)
                    }
                }
                v.places();
                let data = v.marks.borrow().join("\n");
                glib::spawn_future_local(async move {
                    if let Err((_, e)) = bookmarks()
                        .replace_contents_future(
                            data.into_bytes(),
                            None,
                            false,
                            gio::FileCreateFlags::PRIVATE
                                | gio::FileCreateFlags::REPLACE_DESTINATION,
                        )
                        .await
                    {
                        v.status.set_text(&e.to_string())
                    }
                });
            }
            "history" => v.status.set_text(
                &v.history
                    .borrow()
                    .iter()
                    .rev()
                    .take(4)
                    .cloned()
                    .collect::<Vec<_>>()
                    .join(" · "),
            ),
            "paste" => {
                if v.reading_clip.replace(true) {
                    return;
                }
                let Some(dest) = dir.path() else {
                    v.reading_clip.set(false);
                    return;
                };
                glib::spawn_future_local(async move {
                    let board = v.grid.clipboard();
                    let result =
                        glib::future_with_timeout(Duration::from_secs(4), clipboard::read(&board))
                            .await;
                    v.reading_clip.set(false);
                    let (cut, files) = match result {
                        Ok(Ok(v)) => v,
                        Ok(Err(e)) => {
                            v.status.set_text(&e);
                            return;
                        }
                        Err(_) => {
                            v.status.set_text("Clipboard read timed out");
                            return;
                        }
                    };
                    if v.win.upgrade().is_none() {
                        return;
                    }
                    if v.queue.borrow().len() + files.len() > 256 {
                        v.status.set_text("Transfer queue full");
                        return;
                    }
                    for src in files {
                        v.queue.borrow_mut().push_back(Job {
                            src,
                            dest: dest.clone(),
                            cut,
                            both: v.both.is_active(),
                        });
                    }
                    if cut {
                        clipboard::consume_cut(&board)
                    }
                    v.start_queue();
                });
            }
            _ => {
                glib::spawn_future_local(async move {
                    let r = match key {
                        "folder" | "rename" => {
                            let old = if key == "rename" {
                                let Some(i) = sel.first() else { return };
                                i.name.as_str()
                            } else {
                                ""
                            };
                            let Some(s) = v
                                .prompt(
                                    if key == "rename" {
                                        "Rename item"
                                    } else {
                                        "Create folder"
                                    },
                                    Some(old),
                                )
                                .await
                            else {
                                return;
                            };
                            if !transfer::leaf(&s) {
                                v.status.set_text("Use a single file name");
                                return;
                            }
                            if key == "folder" {
                                dir.child(s)
                                    .make_directory_future(glib::Priority::DEFAULT)
                                    .await
                            } else {
                                sel[0]
                                    .file
                                    .set_display_name_future(&s, glib::Priority::DEFAULT)
                                    .await
                                    .map(|_| ())
                            }
                        }
                        "trash" | "delete" => {
                            if sel.is_empty()
                                || v.prompt(
                                    &format!(
                                        "{} {} selected items?",
                                        if key == "trash" {
                                            "Trash"
                                        } else {
                                            "Permanently delete"
                                        },
                                        sel.len()
                                    ),
                                    None,
                                )
                                .await
                                .is_none()
                            {
                                return;
                            }
                            for i in sel {
                                let r = if key == "trash" {
                                    i.file.trash_future(glib::Priority::DEFAULT).await
                                } else {
                                    i.file.delete_future(glib::Priority::DEFAULT).await
                                };
                                if let Err(e) = r {
                                    v.status.set_text(&e.to_string());
                                    return;
                                }
                            }
                            Ok(())
                        }
                        _ => return,
                    };
                    match r {
                        Ok(()) => v.reload(),
                        Err(e) => v.status.set_text(&e.to_string()),
                    }
                });
            }
        }
    }
}
fn bookmarks() -> gio::File {
    gio::File::for_path(glib::user_config_dir().join("aurora-files.bookmarks"))
}
thread_local! {static VIEWS:RefCell<Vec<std::rc::Weak<View>>>=const {RefCell::new(Vec::new())};}
fn reuse(dir: &gio::File, reveal: &[gio::File]) -> bool {
    let view = VIEWS.with_borrow_mut(|views| {
        views.retain(|w| w.strong_count() > 0);
        views
            .iter()
            .filter_map(|w| w.upgrade())
            .find(|v| v.win.upgrade().is_some() && v.cwd.borrow().equal(dir))
    });
    if let Some(v) = view {
        v.reveal.replace(reveal.to_vec());
        v.reload();
        if let Some(w) = v.win.upgrade() {
            w.present();
        }
        true
    } else {
        false
    }
}
fn open_at(app: &gtk::Application, dir: gio::File, reveal: Vec<gio::File>) {
    if app.windows().len() >= 16 {
        return;
    }
    let (w, body, header) = aurora_ui::app_window(app, "Aurora Files");
    let loc = gtk::Entry::builder()
        .hexpand(true)
        .placeholder_text("Local folder or provider URI")
        .build();
    body.append(&loc);
    let search = gtk::SearchEntry::new();
    search.set_placeholder_text(Some("Filter folder"));
    header.pack_end(&search);
    let crumbs = gtk::Box::new(gtk::Orientation::Horizontal, 4);
    body.append(
        &gtk::ScrolledWindow::builder()
            .child(&crumbs)
            .vscrollbar_policy(gtk::PolicyType::Never)
            .build(),
    );
    let middle = gtk::Box::new(gtk::Orientation::Horizontal, 8);
    middle.set_vexpand(true);
    body.append(&middle);
    let places = gtk::Box::new(gtk::Orientation::Vertical, 4);
    middle.append(
        &gtk::ScrolledWindow::builder()
            .child(&places)
            .min_content_width(130)
            .build(),
    );
    let grid = gtk::FlowBox::builder()
        .focusable(true)
        .valign(gtk::Align::Start)
        .selection_mode(gtk::SelectionMode::Multiple)
        .min_children_per_line(1)
        .build();
    let scroller = gtk::ScrolledWindow::builder()
        .hexpand(true)
        .child(&grid)
        .build();
    middle.append(&scroller);
    let bg = gio::Menu::new();
    for (label, action) in [
        ("Create folder…", "win.folder"),
        ("Paste", "win.paste"),
        ("Refresh", "win.refresh"),
    ] {
        bg.append(Some(label), Some(action));
    }
    aurora_ui::context_menu(&scroller, &bg);
    let opts = gtk::Box::new(gtk::Orientation::Horizontal, 6);
    body.append(&opts);
    let toggles = ["Hidden", "Icons", "Sort by size", "Keep both on conflict"]
        .map(gtk::CheckButton::with_label);
    for b in &toggles {
        opts.append(b)
    }
    let [hidden, icons, size, both] = toggles;
    let status = gtk::Label::builder().wrap(true).build();
    body.append(&status);
    let v = Rc::new(View {
        queue: Default::default(),
        history: Default::default(),
        crumbs,
        reveal: RefCell::new(reveal),
        win: w.downgrade(),
        cwd: RefCell::new(dir.clone()),
        back: Default::default(),
        forward: Default::default(),
        generation: Default::default(),
        items: Default::default(),
        revision: Default::default(),
        rendering: Default::default(),
        visible: Default::default(),
        grid,
        search,
        location: loc,
        status,
        hidden,
        icons,
        size,
        page: Default::default(),
        reading_clip: Default::default(),
        busy: Default::default(),
        cancel: Default::default(),
        both,
        places,
        marks: Default::default(),
        volume: gio::VolumeMonitor::get(),
    });
    VIEWS.with_borrow_mut(|views| {
        views.retain(|w| w.strong_count() > 0);
        views.push(Rc::downgrade(&v));
    });
    let weak = Rc::downgrade(&v);
    clipboard::drop_files(&scroller, move |files| {
        let Some(v) = weak.upgrade() else {
            return false;
        };
        let Some(dest) = v.cwd.borrow().path() else {
            return false;
        };
        if v.queue.borrow().len() + files.len() > 256 {
            v.status.set_text("Transfer queue full");
            return false;
        }
        for src in files {
            v.queue.borrow_mut().push_back(Job {
                src,
                dest: dest.clone(),
                cut: false,
                both: v.both.is_active(),
            });
        }
        v.start_queue();
        true
    });
    let menu = gio::Menu::new();
    for (key, label, keys) in [
        ("back", "Back", vec!["<Alt>Left"]),
        ("forward", "Forward", vec!["<Alt>Right"]),
        ("up", "Parent folder", vec!["<Alt>Up"]),
        ("new-window", "New window", vec!["<Control>n"]),
        ("location", "Edit location", vec!["<Control>l"]),
        ("filter", "Filter names", vec!["<Control>f"]),
        ("refresh", "Refresh", vec!["F5"]),
        ("folder", "Create folder", vec!["<Control><Shift>n"]),
        ("rename", "Rename", vec!["F2"]),
        ("copy", "Copy", vec!["<Control>c"]),
        ("cut", "Cut", vec!["<Control>x"]),
        ("paste", "Paste", vec!["<Control>v"]),
        ("history", "Transfer history", vec![]),
        ("cancel", "Cancel transfer", vec![]),
        ("trash", "Move to trash", vec!["Delete"]),
        ("delete", "Delete permanently", vec!["<Shift>Delete"]),
        ("paths", "Copy paths", vec![]),
        ("all", "Select page", vec!["<Control>a"]),
        ("properties", "Properties", vec!["<Alt>Return"]),
        ("bookmark", "Toggle bookmark", vec!["<Control>d"]),
        ("prev", "Previous page", vec![]),
        ("next", "Next page", vec![]),
    ] {
        let weak = Rc::downgrade(&v);
        aurora_ui::action(&w, key, &keys, move || {
            if let Some(v) = weak.upgrade() {
                v.cmd(key)
            }
        });
        menu.append(Some(label), Some(&format!("win.{key}")));
        if matches!(key, "back" | "up" | "refresh") {
            let b = gtk::Button::with_label(label);
            b.set_action_name(Some(&format!("win.{key}")));
            header.pack_start(&b)
        }
    }
    let mb = gtk::MenuButton::builder()
        .label("Actions")
        .menu_model(&menu)
        .build();
    header.pack_end(&mb);
    let weak = Rc::downgrade(&v);
    v.location.connect_activate(move |e| {
        if let Some(v) = weak.upgrade() {
            v.grid.grab_focus();
            v.go(gio::File::for_commandline_arg(e.text().as_str()), true)
        }
    });
    let weak = Rc::downgrade(&v);
    v.search.connect_search_changed(move |_| {
        if let Some(v) = weak.upgrade() {
            v.page.set(0);
            v.render()
        }
    });
    for b in [&v.size, &v.hidden, &v.icons] {
        let weak = Rc::downgrade(&v);
        b.connect_toggled(move |_| {
            if let Some(v) = weak.upgrade() {
                v.render()
            }
        });
    }
    let weak = Rc::downgrade(&v);
    v.grid.connect_child_activated(move |_, row| {
        if let Some(v) = weak.upgrade() {
            let item = v.visible.borrow().get(row.index() as usize).cloned();
            if let Some(i) = item {
                if i.link {
                    v.status
                        .set_text("Symbolic link · inspect Properties before opening its target")
                } else if i.dir {
                    v.go(i.file, true)
                } else {
                    glib::spawn_future_local(async move {
                        if let Err(e) = gio::AppInfo::launch_default_for_uri_future(
                            &i.file.uri(),
                            gio::AppLaunchContext::NONE,
                        )
                        .await
                        {
                            v.status.set_text(&e.to_string())
                        }
                    });
                }
            }
        }
    });
    v.places();
    let weak = Rc::downgrade(&v);
    let added = v.volume.connect_mount_added(move |_, _| {
        if let Some(v) = weak.upgrade() {
            v.places()
        }
    });
    let weak = Rc::downgrade(&v);
    let removed = v.volume.connect_mount_removed(move |_, mount| {
        if let Some(v) = weak.upgrade() {
            let root = mount.root();
            let lost = {
                let cwd = v.cwd.borrow();
                cwd.equal(&root) || cwd.has_prefix(&root)
            };
            if lost {
                v.cancel.store(true, Ordering::Relaxed);
                v.queue.borrow_mut().clear();
                v.go(gio::File::for_path(glib::home_dir()), true);
            }
            v.places()
        }
    });
    let weak = Rc::downgrade(&v);
    glib::spawn_future_local(async move {
        let read = gio::spawn_blocking(|| {
            use std::io::Read;
            let mut s = String::new();
            std::fs::File::open(bookmarks().path()?)
                .ok()?
                .take(65536)
                .read_to_string(&mut s)
                .ok()?;
            Some(s)
        })
        .await;
        if let (Ok(Some(s)), Some(v)) = (read, weak.upgrade()) {
            v.marks.replace(
                s.lines()
                    .filter(|s| s.starts_with("file://"))
                    .take(64)
                    .map(String::from)
                    .collect(),
            );
            v.places()
        }
    });
    v.go(dir, false);
    let signals = RefCell::new(Some((added, removed)));
    w.connect_destroy(move |_| {
        v.queue.borrow_mut().clear();
        v.cancel.store(true, Ordering::Relaxed);
        v.generation.set(v.generation.get().wrapping_add(1));
        if let Some((a, b)) = signals.take() {
            v.volume.disconnect(a);
            v.volume.disconnect(b);
        }
    });
    w.present();
}
fn main() -> glib::ExitCode {
    let app = aurora_ui::application("org.aurora.Files", gio::ApplicationFlags::HANDLES_OPEN);
    app.connect_startup(manager::file_manager);
    app.connect_activate(|a| {
        if let Some(w) = a.active_window() {
            w.present()
        } else {
            open_at(a, gio::File::for_path(glib::home_dir()), vec![])
        }
    });
    app.connect_open(|a, files, _| {
        for f in files.iter().take(8) {
            if f.equal(&gio::File::for_uri("trash:///")) {
                trash::open(a);
                continue;
            }
            if !f.is_native() {
                resources::open(a, f.clone(), false);
                continue;
            }
            if !reuse(f, &[]) {
                open_at(a, f.clone(), vec![])
            }
        }
    });
    app.run()
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn enumerate_local_fixture() {
        use std::os::unix::fs::{symlink, PermissionsExt};
        let root = tempfile::tempdir().unwrap();
        let dir = root.path().join("fixture");
        std::fs::create_dir(&dir).unwrap();
        let f = gio::File::for_path(&dir);
        let ctx = glib::MainContext::new();
        let g = Cell::new(1);
        ctx.with_thread_default(|| {
            ctx.block_on(async {
                assert!(enumerate(&f, &g, 1).await.unwrap().is_empty());
                for i in 0..1024 {
                    std::fs::write(dir.join(format!("{i}.txt")), b"x").unwrap()
                }
                std::fs::write(dir.join(".雪"), b"hi").unwrap();
                symlink("/missing", dir.join("dangling")).unwrap();
                let found = enumerate(&f, &g, 1).await.unwrap();
                assert_eq!(found.len(), 1026);
                let target = std::collections::HashSet::from([dir.join("900.txt")]);
                let page = listing::page(&found, "", false, false, 0, &target);
                assert!(page.number > 0);
                assert!(page
                    .rows
                    .iter()
                    .any(|i| i.file.equal(&gio::File::for_path(dir.join("900.txt")))));
                assert_eq!(page.count, 1025);
                assert!(found
                    .iter()
                    .any(|i| i.name == ".雪" && i.hidden && i.bytes == 2));
                assert!(found.iter().any(|i| i.link && !i.dir));
                assert!(enumerate(&f, &g, 0).await.unwrap().is_empty());
                std::fs::remove_file(dir.join("0.txt")).unwrap();
                assert!(enumerate(&f.child("0.txt"), &g, 1).await.is_err());
                std::fs::set_permissions(&dir, std::fs::Permissions::from_mode(0o000)).unwrap();
                if !rustix::process::getuid().is_root() {
                    assert!(enumerate(&f, &g, 1).await.is_err())
                }
                std::fs::set_permissions(&dir, std::fs::Permissions::from_mode(0o700)).unwrap();
            })
        })
        .unwrap();
    }
}
