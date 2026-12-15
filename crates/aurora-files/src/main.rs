mod transfer;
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
}
struct View {
    win: glib::WeakRef<gtk::ApplicationWindow>,
    cwd: RefCell<gio::File>,
    back: RefCell<VecDeque<gio::File>>,
    forward: RefCell<Vec<gio::File>>,
    generation: Cell<u64>,
    items: RefCell<Vec<Item>>,
    visible: RefCell<Vec<Item>>,
    grid: gtk::FlowBox,
    search: gtk::SearchEntry,
    location: gtk::Entry,
    status: gtk::Label,
    hidden: gtk::CheckButton,
    icons: gtk::CheckButton,
    size: gtk::CheckButton,
    page: Cell<usize>,
    clip: RefCell<(bool, Vec<PathBuf>)>,
    busy: Cell<bool>,
    cancel: Arc<AtomicBool>,
    both: gtk::CheckButton,
    places: gtk::Box,
    marks: RefCell<Vec<String>>,
    volume: gio::VolumeMonitor,
}
impl View {
    fn go(self: &Rc<Self>, file: gio::File, remember: bool) {
        if !file.is_native() {
            self.status
                .set_text("Only local files and locally mounted volumes are supported");
            return;
        }
        if remember && self.cwd.borrow().ne(&file) {
            let mut back = self.back.borrow_mut();
            if back.len() == 64 {
                back.pop_front();
            }
            back.push_back(self.cwd.borrow().clone());
            self.forward.borrow_mut().clear();
        }
        self.location.set_text(&file.parse_name());
        self.cwd.replace(file.clone());
        self.items.borrow_mut().clear();
        self.page.set(0);
        self.render();
        self.status.set_text("Loading…");
        let gen = self.generation.get().wrapping_add(1);
        self.generation.set(gen);
        let view = self.clone();
        glib::spawn_future_local(async move {
            let result=async{let en=file.enumerate_children_future("standard::name,standard::display-name,standard::type,standard::is-symlink,standard::size,standard::is-hidden",gio::FileQueryInfoFlags::NOFOLLOW_SYMLINKS,glib::Priority::DEFAULT).await?;let mut found=vec![];while gen==view.generation.get(){let batch=en.next_files_future(128,glib::Priority::DEFAULT).await?;if batch.is_empty(){break}for i in batch{found.push(Item{file:en.child(&i),name:i.display_name().into(),dir:i.file_type()==gio::FileType::Directory,link:i.is_symlink(),hidden:i.is_hidden(),bytes:i.size()});}if found.len()>=32768{break}}Ok::<_,glib::Error>(found)}.await;
            if gen == view.generation.get() {
                match result {
                    Ok(items) => {
                        view.items.replace(items);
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
    fn render(&self) {
        while let Some(c) = self.grid.first_child() {
            self.grid.remove(&c)
        }
        let q = self.search.text().to_lowercase();
        let mut rows: Vec<_> = self
            .items
            .borrow()
            .iter()
            .filter(|i| {
                (self.hidden.is_active() || !i.hidden) && i.name.to_lowercase().contains(&q)
            })
            .cloned()
            .collect();
        rows.sort_by(|a, b| {
            b.dir
                .cmp(&a.dir)
                .then_with(|| {
                    if self.size.is_active() {
                        b.bytes.cmp(&a.bytes)
                    } else {
                        std::cmp::Ordering::Equal
                    }
                })
                .then_with(|| a.name.cmp(&b.name))
        });
        let n = rows.len();
        let page = self.page.get().min(n.saturating_sub(1) / PAGE);
        self.page.set(page);
        let icons = self.icons.is_active();
        self.grid
            .set_max_children_per_line(if icons { 8 } else { 1 });
        let rows: Vec<_> = rows.into_iter().skip(page * PAGE).take(PAGE).collect();
        for i in &rows {
            let row = gtk::Box::new(
                if icons {
                    gtk::Orientation::Vertical
                } else {
                    gtk::Orientation::Horizontal
                },
                8,
            );
            row.append(&gtk::Image::from_icon_name(if i.link {
                "emblem-symbolic-link"
            } else if i.dir {
                "folder"
            } else {
                "text-x-generic"
            }));
            let l = gtk::Label::new(Some(&i.name));
            l.set_ellipsize(gtk::pango::EllipsizeMode::Middle);
            l.set_max_width_chars(if icons { 16 } else { 60 });
            row.append(&l);
            if !icons && !i.dir {
                row.append(&gtk::Label::new(Some(&format!("{} B", i.bytes))))
            }
            row.set_tooltip_text(Some(&i.name));
            self.grid.insert(&row, -1)
        }
        self.visible.replace(rows);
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
            add(&m.name(), m.root())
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
    fn cmd(self: &Rc<Self>, key: &'static str) {
        let v = self.clone();
        let dir = self.cwd.borrow().clone();
        let sel = self.selected();
        match key {
            "refresh" => v.reload(),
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
            "cancel" => v.cancel.store(true, Ordering::Relaxed),
            "copy" | "cut" => {
                let p: Vec<_> = sel.iter().filter_map(|i| i.file.path()).collect();
                let n = p.len();
                v.clip.replace((key == "cut", p));
                v.status.set_text(&format!("{n} items ready to paste"))
            }
            "paths" => v.grid.clipboard().set_text(
                &sel.iter()
                    .map(|i| i.file.parse_name().to_string())
                    .collect::<Vec<_>>()
                    .join("\n"),
            ),
            "properties" => {
                if let Some(i) = sel.first() {
                    v.status.set_text(&format!(
                        "{} · {} bytes · {}",
                        i.file.parse_name(),
                        i.bytes,
                        if i.link {
                            "symlink"
                        } else if i.dir {
                            "directory"
                        } else {
                            "file"
                        }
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
            "paste" => {
                if v.busy.replace(true) {
                    v.status.set_text("Transfer in progress");
                    return;
                }
                let (cut, files) = v.clip.borrow().clone();
                let Some(dest) = dir.path() else {
                    v.busy.set(false);
                    return;
                };
                let both = v.both.is_active();
                v.cancel.store(false, Ordering::Relaxed);
                let cancel = v.cancel.clone();
                let bytes = Arc::new(AtomicU64::new(0));
                let count = bytes.clone();
                let weak = Rc::downgrade(&v);
                let progress = glib::timeout_add_local(Duration::from_millis(250), move || {
                    if let Some(v) = weak.upgrade() {
                        v.status.set_text(&format!(
                            "Transferred {} bytes",
                            count.load(Ordering::Relaxed)
                        ));
                    }
                    glib::ControlFlow::Continue
                });
                glib::spawn_future_local(async move {
                    let r = gio::spawn_blocking(move || {
                        for f in files {
                            transfer::run(&f, &dest, cut, both, &cancel, &bytes)
                                .map_err(|e| e.to_string())?;
                        }
                        Ok::<_, String>(())
                    })
                    .await;
                    progress.remove();
                    v.busy.set(false);
                    match r {
                        Ok(Ok(())) => {
                            if cut {
                                v.clip.borrow_mut().1.clear()
                            }
                            v.reload()
                        }
                        Ok(Err(e)) => v.status.set_text(&e),
                        Err(_) => v.status.set_text("Transfer worker stopped"),
                    }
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
fn open(app: &gtk::Application, dir: gio::File) {
    let (w, body, header) = aurora_ui::app_window(app, "Aurora Files");
    let loc = gtk::Entry::builder()
        .hexpand(true)
        .placeholder_text("Local folder")
        .build();
    body.append(&loc);
    let search = gtk::SearchEntry::new();
    search.set_placeholder_text(Some("Filter folder"));
    header.pack_end(&search);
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
        .valign(gtk::Align::Start)
        .selection_mode(gtk::SelectionMode::Multiple)
        .min_children_per_line(1)
        .build();
    middle.append(
        &gtk::ScrolledWindow::builder()
            .hexpand(true)
            .child(&grid)
            .build(),
    );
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
        win: w.downgrade(),
        cwd: RefCell::new(dir.clone()),
        back: Default::default(),
        forward: Default::default(),
        generation: Default::default(),
        items: Default::default(),
        visible: Default::default(),
        grid,
        search,
        location: loc,
        status,
        hidden,
        icons,
        size,
        page: Default::default(),
        clip: Default::default(),
        busy: Default::default(),
        cancel: Default::default(),
        both,
        places,
        marks: Default::default(),
        volume: gio::VolumeMonitor::get(),
    });
    let menu = gio::Menu::new();
    for (key, label, keys) in [
        ("back", "Back", vec!["<Alt>Left"]),
        ("forward", "Forward", vec!["<Alt>Right"]),
        ("up", "Parent folder", vec!["<Alt>Up"]),
        ("refresh", "Refresh", vec!["F5"]),
        ("folder", "Create folder", vec!["<Control><Shift>n"]),
        ("rename", "Rename", vec!["F2"]),
        ("copy", "Copy", vec!["<Control>c"]),
        ("cut", "Cut", vec!["<Control>x"]),
        ("paste", "Paste", vec!["<Control>v"]),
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
    let removed = v.volume.connect_mount_removed(move |_, _| {
        if let Some(v) = weak.upgrade() {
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
    app.connect_activate(|a| {
        if let Some(w) = a.active_window() {
            w.present()
        } else {
            open(a, gio::File::for_path(glib::home_dir()))
        }
    });
    app.connect_open(|a, files, _| {
        for f in files.iter().take(8) {
            open(a, f.clone())
        }
    });
    app.run()
}
