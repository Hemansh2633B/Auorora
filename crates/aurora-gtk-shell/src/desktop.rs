//! A single directory view migrates between background layers. No paths or
//! launcher commands cross the compositor control protocol.
use super::*;
use aurora_ui::desktop_dir::Directory;
use std::{
    cell::Cell,
    sync::{
        atomic::{AtomicBool, Ordering},
        Arc,
    },
};
const PAGE: usize = 96;
const LIMIT: usize = 8192;
#[derive(Clone, Copy)]
enum Order {
    Saved,
    Name,
    Type,
    Modified,
    Size,
}
pub(super) struct Desktop {
    pub widget: gtk::Overlay,
    grid: gtk::FlowBox,
    files_view: gtk::ScrolledWindow,
    icons: RefCell<Vec<gtk::Image>>,
    note: gtk::Label,
    folder: Option<Arc<Directory>>,
    copying: Cell<bool>,
    reading_clip: Cell<bool>,
    cancel: Arc<AtomicBool>,
    monitor: RefCell<Option<gio::FileMonitor>>,
    busy: Cell<bool>,
    again: Cell<bool>,
    hidden: Cell<bool>,
    page: Cell<usize>,
    order: Cell<Order>,
    filter: Cell<&'static str>,
    output: RefCell<String>,
    saved: RefCell<Vec<PathBuf>>,
    layout_busy: Cell<bool>,
    layout_generation: Cell<u64>,
    size: Cell<i32>,
    items: RefCell<Vec<gio::FileInfo>>,
    capped: Cell<bool>,
}
impl Desktop {
    pub fn new(cfg: &aurora_core::config::ShellConfig) -> Rc<Self> {
        let widget = gtk::Overlay::new();
        let content = gtk::Box::new(gtk::Orientation::Vertical, 4);
        widget.set_child(Some(&content));
        content.set_margin_top(44);
        content.set_margin_bottom(44);
        let grid = gtk::FlowBox::new();
        grid.set_selection_mode(gtk::SelectionMode::Multiple);
        grid.set_activate_on_single_click(false);
        grid.set_valign(gtk::Align::Start);
        grid.set_min_children_per_line(1);
        grid.set_max_children_per_line(12);
        grid.update_property(&[gtk::accessible::Property::Label("Desktop files")]);
        let scroll = gtk::ScrolledWindow::builder()
            .child(&grid)
            .vexpand(true)
            .build();
        scroll.set_visible(cfg.show_desktop_files);
        content.append(&scroll);
        let note = gtk::Label::new(None);
        note.set_xalign(0.);
        content.append(&note);
        let folder = Directory::open(&cfg.desktop_directory);
        if folder.is_err() {
            note.set_text("Desktop folder unavailable. Choose an owned folder in Settings.")
        }
        let d = Rc::new(Self {
            widget,
            grid,
            files_view: scroll,
            icons: Default::default(),
            note,
            copying: Cell::new(false),
            reading_clip: Cell::new(false),
            cancel: Default::default(),
            folder: folder.ok().map(Arc::new),
            monitor: Default::default(),
            busy: Cell::new(false),
            again: Cell::new(false),
            hidden: Cell::new(false),
            page: Cell::new(0),
            order: Cell::new(Order::Name),
            filter: Cell::new("All items"),
            output: Default::default(),
            saved: Default::default(),
            layout_busy: Default::default(),
            layout_generation: Default::default(),
            size: Cell::new(i32::from(cfg.desktop_icon_size)),
            items: Default::default(),
            capped: Cell::new(false),
        });
        if !cfg.favorites.trim().is_empty() {
            let favorites = gtk::FlowBox::new();
            favorites.set_selection_mode(gtk::SelectionMode::None);
            favorites.update_property(&[gtk::accessible::Property::Label("Favorite applications")]);
            content.prepend(&favorites);
            let ids = cfg.favorites.clone();
            let note = d.note.clone();
            glib::spawn_future_local(async move {
                let registered = gio::spawn_blocking(move || {
                    aurora_shell_common::apps::discover(&ids)
                        .into_iter()
                        .filter(|a| ids.split_whitespace().any(|id| id == a.id))
                        .map(|a| (a.path().to_owned(), a.name))
                        .collect::<Vec<_>>()
                })
                .await
                .unwrap_or_default();
                for (path, name) in registered {
                    let Some(app) = gio::DesktopAppInfo::from_filename(path) else {
                        continue;
                    };
                    let b = gtk::Button::new();
                    let label = gtk::Box::new(gtk::Orientation::Vertical, 2);
                    if let Some(icon) = app.icon() {
                        label.append(&gtk::Image::from_gicon(&icon));
                    }
                    label.append(&gtk::Label::new(Some(&name)));
                    b.set_child(Some(&label));
                    b.update_property(&[gtk::accessible::Property::Label(&name)]);
                    let note = note.clone();
                    b.connect_clicked(move |_| {
                        if app.launch(&[], None::<&gio::AppLaunchContext>).is_err() {
                            note.set_text("Favorite application could not be launched");
                        }
                    });
                    favorites.insert(&b, -1);
                }
            });
        }
        background_menu::install(
            &d,
            &[
                ("folder", "Open desktop in Files"),
                ("new", "New Folder"),
                ("paste", "Paste copies"),
                ("cancel-copy", "Cancel copy"),
                ("settings", "Desktop Settings"),
                ("refresh", "Refresh Desktop"),
                ("hidden", "Toggle hidden files"),
                ("saved", "Use saved icon order"),
                ("name", "Sort by name"),
                ("type", "Sort by type"),
                ("modified", "Sort by modification time"),
                ("file-size", "Sort by file size"),
                ("all-items", "Show all item types"),
                ("folders", "Show folders only"),
                ("images", "Show images only"),
                ("size", "Change icon size"),
                ("prev", "Previous page"),
                ("next", "Next page"),
            ],
        );
        let weak = Rc::downgrade(&d);
        d.grid.connect_child_activated(move |_, child| {
            if let Some(d) = weak.upgrade() {
                d.open(child.index() as usize)
            }
        });
        let weak = Rc::downgrade(&d);
        aurora_ui::file_clipboard::drop_files(&d.widget, move |files| {
            weak.upgrade().is_some_and(|d| d.copy(files))
        });
        if let Some(f) = &d.folder {
            if let Ok(m) = gio::File::for_path(f.pinned()).monitor_directory(
                gio::FileMonitorFlags::WATCH_MOVES,
                None::<&gio::Cancellable>,
            ) {
                let weak = Rc::downgrade(&d);
                m.connect_changed(move |_, _, _, _| {
                    if let Some(d) = weak.upgrade() {
                        d.reload()
                    }
                });
                d.monitor.replace(Some(m));
            }
            d.reload();
        }
        d
    }
    pub(super) fn show_files(&self, visible: bool) {
        if !visible {
            self.grid.unselect_all();
        }
        self.files_view.set_visible(visible);
    }
    pub(super) fn resize_icons(&self, size: i32) {
        self.size.set(size);
        for icon in self.icons.borrow().iter() {
            icon.set_pixel_size(size);
        }
    }
    fn action(self: &Rc<Self>, name: &str) {
        if name == "settings" {
            if !gio::DesktopAppInfo::new("aurora-settings.desktop")
                .is_some_and(|a| a.launch(&[], None::<&gio::AppLaunchContext>).is_ok())
            {
                self.note.set_text("Settings is unavailable")
            }
            return;
        }
        let Some(f) = self.folder.as_ref().filter(|f| f.current()) else {
            self.note.set_text(
                "Desktop folder changed or unavailable; restart the shell after fixing it.",
            );
            return;
        };
        match name {
            "folder" => {
                if !gio::DesktopAppInfo::new("org.aurora.Files.desktop").is_some_and(|a| {
                    a.launch(
                        &[gio::File::for_path(&f.path)],
                        None::<&gio::AppLaunchContext>,
                    )
                    .is_ok()
                }) {
                    self.note.set_text("Files is unavailable")
                }
                return;
            }
            "cancel-copy" => {
                self.cancel.store(true, Ordering::Relaxed);
                return;
            }
            "paste" => {
                if self.reading_clip.replace(true) {
                    return;
                }
                let d = self.clone();
                glib::spawn_future_local(async move {
                    let board = d.widget.clipboard();
                    let r = glib::future_with_timeout(
                        std::time::Duration::from_secs(4),
                        aurora_ui::file_clipboard::read(&board),
                    )
                    .await;
                    d.reading_clip.set(false);
                    match r {
                        Ok(Ok((_, files))) => {
                            d.copy(files);
                        }
                        _ => d.note.set_text("No readable local files on the clipboard"),
                    }
                });
                return;
            }
            "new" => {
                if f.new_folder("New Folder").is_err() {
                    self.note
                        .set_text("Cannot create New Folder (it may already exist).");
                    return;
                }
                self.reload();
                return;
            }
            "refresh" => {
                self.reload();
                return;
            }
            "prev" => self.page.set(self.page.get().saturating_sub(1)),
            "next" => self.page.set(self.page.get() + 1),
            "hidden" => self.hidden.set(!self.hidden.get()),
            "size" => {
                self.resize_icons(if self.size.get() <= 40 { 64 } else { 40 });
                return;
            }
            "saved" => self.order.set(Order::Saved),
            "name" => self.order.set(Order::Name),
            "type" => self.order.set(Order::Type),
            "file-size" => self.order.set(Order::Size),
            "all-items" | "folders" | "images" => {
                self.filter.set(match name {
                    "folders" => "Folders",
                    "images" => "Images",
                    _ => "All items",
                });
                self.page.set(0);
            }
            "modified" => self.order.set(Order::Modified),
            _ => return,
        }
        self.draw();
    }
    fn copy(self: &Rc<Self>, files: Vec<PathBuf>) -> bool {
        let Some(folder) = self.folder.clone().filter(|f| f.current()) else {
            return false;
        };
        if files.is_empty() || files.len() > 32 || self.copying.replace(true) {
            self.note
                .set_text("Copy busy or selection exceeds 32 items");
            return false;
        }
        let cancel = self.cancel.clone();
        cancel.store(false, Ordering::Relaxed);
        let weak = Rc::downgrade(self);
        self.note.set_text("Copying to desktop…");
        glib::spawn_future_local(async move {
            let result = gio::spawn_blocking(move || {
                let mut count = 0;
                for p in files {
                    aurora_ui::transfer::desktop_copy(&p, &folder, &cancel)?;
                    count += 1;
                }
                Ok::<_, std::io::Error>(count)
            })
            .await;
            if let Some(d) = weak.upgrade() {
                d.copying.set(false);
                match result {
                    Ok(Ok(n)) => d.note.set_text(&format!("Copied {n} items")),
                    Ok(Err(e)) => d.note.set_text(&format!("Copy stopped: {e}")),
                    Err(_) => d.note.set_text("Copy worker stopped"),
                }
            }
        });
        true
    }
    fn reload(self: &Rc<Self>) {
        if self.busy.replace(true) {
            self.again.set(true);
            return;
        }
        let Some(f) = &self.folder else { return };
        let dir = gio::File::for_path(f.pinned());
        let weak = Rc::downgrade(self);
        glib::spawn_future_local(async move {
            let result = enumerate(&dir).await;
            if let Some(d) = weak.upgrade() {
                d.busy.set(false);
                match result {
                    Ok((v, capped)) if d.folder.as_ref().is_some_and(|f| f.current()) => {
                        d.items.replace(v);
                        d.capped.set(capped);
                        d.draw();
                    }
                    _ => {
                        d.items.borrow_mut().clear();
                        d.draw();
                        d.note.set_text("Could not read desktop folder");
                    }
                }
                if d.again.replace(false) {
                    d.reload()
                }
            }
        });
    }
    pub(super) fn set_output(self: &Rc<Self>, out: String) {
        if *self.output.borrow() == out {
            return;
        }
        self.output.replace(out.clone());
        let generation = self.layout_generation.get().wrapping_add(1);
        self.layout_generation.set(generation);
        self.saved.borrow_mut().clear();
        self.layout_busy.set(false);
        let Some(f) = self.folder.clone() else {
            return;
        };
        self.layout_busy.set(true);
        let weak = Rc::downgrade(self);
        glib::spawn_future_local(async move {
            let r = gio::spawn_blocking(move || aurora_ui::icon_order::load(&f, &out)).await;
            if let Some(d) = weak
                .upgrade()
                .filter(|d| d.layout_generation.get() == generation)
            {
                d.layout_busy.set(false);
                if let Ok(Ok(names)) = r {
                    if !names.is_empty() {
                        d.order.set(Order::Saved);
                    }
                    d.saved.replace(names);
                    d.draw();
                }
            }
        });
    }
    fn reposition(self: &Rc<Self>, info: &gio::FileInfo, forward: bool) {
        if self.filter.get() != "All items" {
            self.note
                .set_text("Show all item types before changing saved icon order");
            return;
        }
        if self.layout_busy.get() {
            self.note
                .set_text("Wait for the icon arrangement to finish saving or loading");
            return;
        }
        let Some(folder) = self.folder.clone() else {
            return;
        };
        let mut names = self
            .visible()
            .into_iter()
            .map(|i| i.name())
            .collect::<Vec<_>>();
        let Some(i) = names.iter().position(|n| *n == info.name()) else {
            return;
        };
        let next = if forward {
            i.saturating_add(1)
        } else {
            i.saturating_sub(1)
        };
        if next >= names.len() || i == next {
            return;
        }
        names.swap(i, next);
        let generation = self.layout_generation.get();
        let out = self.output.borrow().clone();
        self.layout_busy.set(true);
        let weak = Rc::downgrade(self);
        glib::spawn_future_local(async move {
            let result = gio::spawn_blocking(move || {
                aurora_ui::icon_order::save(&folder, &out, &names).map(|()| names)
            })
            .await;
            if let Some(d) = weak
                .upgrade()
                .filter(|d| d.layout_generation.get() == generation)
            {
                d.layout_busy.set(false);
                if let Ok(Ok(names)) = result {
                    d.saved.replace(names);
                    d.order.set(Order::Saved);
                    d.draw();
                } else {
                    d.note.set_text("Could not save the icon arrangement");
                }
            }
        });
    }
    fn visible(&self) -> Vec<gio::FileInfo> {
        let mut items: Vec<_> = self
            .items
            .borrow()
            .iter()
            .filter(|i| self.hidden.get() || !i.is_hidden())
            .filter(|i| match self.filter.get() {
                "Folders" => i.file_type() == gio::FileType::Directory,
                "Images" => i.content_type().is_some_and(|v| v.starts_with("image/")),
                _ => true,
            })
            .cloned()
            .collect();
        let saved = self.saved.borrow();
        let ranks: HashMap<_, _> = saved.iter().enumerate().map(|(i, n)| (n, i)).collect();
        items.sort_by_cached_key(|i| {
            (
                if matches!(self.order.get(), Order::Saved) {
                    ranks.get(&i.name()).copied().unwrap_or(usize::MAX)
                } else {
                    0
                },
                match self.order.get() {
                    Order::Type => i.content_type().unwrap_or_default().to_string(),
                    _ => String::new(),
                },
                if matches!(self.order.get(), Order::Modified) {
                    u64::MAX - i.attribute_uint64("time::modified")
                } else if matches!(self.order.get(), Order::Size) {
                    u64::MAX - i.size().max(0) as u64
                } else {
                    0
                },
                i.display_name().to_lowercase(),
                i.name(),
            )
        });
        items
    }
    fn draw(self: &Rc<Self>) {
        self.icons.borrow_mut().clear();
        while let Some(c) = self.grid.first_child() {
            self.grid.remove(&c)
        }
        let items = self.visible();
        let page = self.page.get().min(items.len().saturating_sub(1) / PAGE);
        self.page.set(page);
        for info in items.iter().skip(PAGE * page).take(PAGE) {
            let item = gtk::Box::new(gtk::Orientation::Vertical, 2);
            let img = gtk::Image::from_icon_name("text-x-generic");
            if let Some(icon) = info.icon() {
                img.set_from_gicon(&icon);
            }
            img.set_pixel_size(self.size.get());
            let label = gtk::Label::new(Some(&info.display_name()));
            label.set_max_width_chars(15);
            label.set_ellipsize(gtk::pango::EllipsizeMode::Middle);
            item.append(&img);
            self.icons.borrow_mut().push(img);
            item.append(&label);
            let c = gtk::FlowBoxChild::new();
            c.set_child(Some(&item));
            self.grid.insert(&c, -1);
            let weak = Rc::downgrade(self);
            if let Some(f) = &self.folder {
                aurora_ui::file_clipboard::drag_file(
                    &c,
                    gio::File::for_path(f.path.join(info.name())),
                );
            }
            let info = info.clone();
            aurora_ui::item_menu(
                &c,
                &[
                    ("open", "Open"),
                    ("choose", "Open with…"),
                    ("trash", "Move to trash…"),
                    ("copy", "Copy file"),
                    ("earlier", "Move one place earlier"),
                    ("later", "Move one place later"),
                    ("properties", "Properties"),
                    ("folder", "Open containing folder"),
                ],
                move |a| {
                    if let Some(d) = weak.upgrade() {
                        match a {
                            "earlier" | "later" => d.reposition(&info, a == "later"),
                            "open" => d.open_info(&info, false),
                            "choose" => d.open_info(&info, true),
                            "trash" => d.trash(&info),
                            "copy" => {
                                if let Some(f) = d.folder.as_ref().filter(|f| f.current()) {
                                    if let Err(e) = aurora_ui::file_clipboard::write(
                                        &d.widget.clipboard(),
                                        vec![f.path.join(info.name())],
                                        false,
                                    ) {
                                        d.note.set_text(&e);
                                    }
                                }
                            }
                            "properties" => d.note.set_text(&format!(
                                "{} · {} · {} bytes",
                                info.display_name(),
                                info.content_type().as_deref().unwrap_or("unknown type"),
                                info.size()
                            )),
                            _ => d.action("folder"),
                        }
                    }
                },
            );
        }
        self.note.set_text(&if items.is_empty() {
            format!("{} · no matching items", self.filter.get())
        } else {
            format!(
                "{} · {} items · page {} of {}{}",
                self.filter.get(),
                items.len(),
                page + 1,
                items.len().div_ceil(PAGE),
                if self.capped.get() {
                    " · listing limit reached"
                } else {
                    ""
                }
            )
        });
    }
    fn open(&self, index: usize) {
        let Some(info) = self.visible().get(PAGE * self.page.get() + index).cloned() else {
            return;
        };
        self.open_info(&info, false);
    }
    fn trash(&self, info: &gio::FileInfo) {
        let Some(parent) = self.widget.root().and_downcast::<gtk::Window>() else {
            return;
        };
        let Some(folder) = self.folder.clone().filter(|f| f.current()) else {
            return;
        };
        let path = folder.path.join(info.name());
        let file = gio::File::for_path(&path);
        let identity = (
            u64::from(info.attribute_uint32("unix::device")),
            info.attribute_uint64("unix::inode"),
        );
        if identity.1 == 0 {
            return;
        }
        let d = gtk::MessageDialog::builder()
            .transient_for(&parent)
            .modal(true)
            .text("Move this item to trash?")
            .secondary_text(info.display_name())
            .build();
        d.add_buttons(&[
            ("Cancel", gtk::ResponseType::Cancel),
            ("Move to trash", gtk::ResponseType::Ok),
        ]);
        d.set_default_response(gtk::ResponseType::Cancel);
        let note = self.note.clone();
        glib::spawn_future_local(async move {
            let ok = d.run_future().await == gtk::ResponseType::Ok;
            d.destroy();
            if ok {
                use std::os::unix::fs::MetadataExt;
                if !folder.current()
                    || !path
                        .symlink_metadata()
                        .is_ok_and(|m| (m.dev(), m.ino()) == identity)
                {
                    note.set_text("Item changed; nothing was trashed");
                    return;
                }
                if let Err(e) = file.trash_future(glib::Priority::DEFAULT).await {
                    note.set_text(&format!("Could not move item to trash: {e}"));
                }
            }
        });
    }
    fn open_info(&self, info: &gio::FileInfo, choose: bool) {
        let Some(f) = self.folder.as_ref().filter(|f| f.current()) else {
            return;
        };
        let path = f.path.join(info.name());
        let Ok(meta) = path.symlink_metadata() else {
            return;
        };
        use std::os::unix::fs::PermissionsExt;
        if !meta.is_dir()
            && (!meta.is_file()
                || meta.permissions().mode() & 0o111 != 0
                || path
                    .extension()
                    .is_some_and(|s| s.eq_ignore_ascii_case("desktop"))
                || info.content_type().as_deref() == Some("application/x-desktop"))
        {
            self.note
                .set_text("This item cannot be launched from the desktop. Inspect it in Files.");
            return;
        }
        let file = gio::File::for_path(path);
        if meta.is_dir() {
            if !gio::DesktopAppInfo::new("org.aurora.Files.desktop")
                .is_some_and(|a| a.launch(&[file], None::<&gio::AppLaunchContext>).is_ok())
            {
                self.note.set_text("Files is unavailable")
            }
            return;
        }
        if choose {
            let Some(parent) = self.widget.root().and_downcast::<gtk::Window>() else {
                return;
            };
            let chooser = gtk::AppChooserDialog::for_content_type(
                Some(&parent),
                gtk::DialogFlags::MODAL,
                info.content_type()
                    .as_deref()
                    .unwrap_or("application/octet-stream"),
            );
            let folder = f.clone();
            let note = self.note.clone();
            glib::spawn_future_local(async move {
                let ok = chooser.run_future().await == gtk::ResponseType::Ok;
                let app = chooser.app_info();
                chooser.destroy();
                if ok && folder.current() {
                    use std::os::unix::fs::MetadataExt;
                    if !file
                        .path()
                        .and_then(|p| p.symlink_metadata().ok())
                        .is_some_and(|m| {
                            m.is_file()
                                && (m.dev(), m.ino()) == (meta.dev(), meta.ino())
                                && m.permissions().mode() & 0o111 == 0
                        })
                    {
                        note.set_text("Item changed; it was not opened");
                        return;
                    }
                    if !app.is_some_and(|app| {
                        app.launch(&[file], None::<&gio::AppLaunchContext>).is_ok()
                    }) {
                        note.set_text("Application could not open the file");
                    }
                }
            });
            return;
        }
        let uri = file.uri();
        let note = self.note.clone();
        glib::spawn_future_local(async move {
            if gio::AppInfo::launch_default_for_uri_future(&uri, None::<&gio::AppLaunchContext>)
                .await
                .is_err()
            {
                note.set_text("No available application could open this file")
            }
        });
    }
}

async fn enumerate(dir: &gio::File) -> Result<(Vec<gio::FileInfo>, bool), glib::Error> {
    let attributes="standard::name,standard::display-name,standard::icon,standard::type,standard::is-hidden,standard::is-symlink,standard::content-type,time::modified,unix::device,unix::inode,standard::size";
    let e = dir
        .enumerate_children_future(
            attributes,
            gio::FileQueryInfoFlags::NOFOLLOW_SYMLINKS,
            glib::Priority::DEFAULT_IDLE,
        )
        .await?;
    let mut items = Vec::new();
    loop {
        let batch = e
            .next_files_future(128, glib::Priority::DEFAULT_IDLE)
            .await?;
        if batch.is_empty() {
            return Ok((items, false));
        }
        if items.len() + batch.len() > LIMIT {
            items.extend(batch.into_iter().take(LIMIT - items.len()));
            return Ok((items, true));
        }
        items.extend(batch);
    }
}

impl Drop for Desktop {
    fn drop(&mut self) {
        self.cancel.store(true, Ordering::Relaxed);
    }
}

mod background_menu;
