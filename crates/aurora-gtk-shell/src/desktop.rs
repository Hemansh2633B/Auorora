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
    Name,
    Type,
    Modified,
}
pub(super) struct Desktop {
    pub widget: gtk::Box,
    grid: gtk::FlowBox,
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
    size: Cell<i32>,
    items: RefCell<Vec<gio::FileInfo>>,
    capped: Cell<bool>,
}
impl Desktop {
    pub fn new(pref: &str) -> Rc<Self> {
        let widget = gtk::Box::new(gtk::Orientation::Vertical, 4);
        widget.set_margin_top(44);
        widget.set_margin_bottom(44);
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
        widget.append(&scroll);
        let note = gtk::Label::new(None);
        note.set_xalign(0.);
        widget.append(&note);
        let folder = Directory::open(pref);
        if folder.is_err() {
            note.set_text("Desktop folder unavailable. Choose an owned folder in Settings.")
        }
        let d = Rc::new(Self {
            widget,
            grid,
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
            size: Cell::new(40),
            items: Default::default(),
            capped: Cell::new(false),
        });
        let actions = gio::SimpleActionGroup::new();
        let menu = gio::Menu::new();
        for (name, label) in [
            ("folder", "Open desktop in Files"),
            ("new", "New Folder"),
            ("paste", "Paste copies"),
            ("cancel-copy", "Cancel copy"),
            ("settings", "Desktop Settings"),
            ("refresh", "Refresh Desktop"),
            ("hidden", "Toggle hidden files"),
            ("name", "Sort by name"),
            ("type", "Sort by type"),
            ("modified", "Sort by modification time"),
            ("size", "Change icon size"),
            ("prev", "Previous page"),
            ("next", "Next page"),
        ] {
            let a = gio::SimpleAction::new(name, None);
            let weak = Rc::downgrade(&d);
            a.connect_activate(move |_, _| {
                if let Some(d) = weak.upgrade() {
                    d.action(name)
                }
            });
            actions.add_action(&a);
            menu.append(Some(label), Some(&format!("desktop.{name}")));
        }
        d.widget.insert_action_group("desktop", Some(&actions));
        aurora_ui::context_menu(&d.widget, &menu);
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
            "size" => self.size.set(if self.size.get() == 40 { 64 } else { 40 }),
            "name" => self.order.set(Order::Name),
            "type" => self.order.set(Order::Type),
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
            let result = async {
                let e = dir.enumerate_children_future("standard::name,standard::display-name,standard::icon,standard::type,standard::is-hidden,standard::is-symlink,standard::content-type,time::modified",gio::FileQueryInfoFlags::NOFOLLOW_SYMLINKS,glib::Priority::DEFAULT_IDLE).await?;
                let mut items=Vec::new();let mut capped=false;loop{let batch=e.next_files_future(128,glib::Priority::DEFAULT_IDLE).await?;if batch.is_empty(){break}
                    if items.len()==LIMIT{capped=true;break}items.extend(batch.into_iter().take(LIMIT-items.len()));}Ok::<_,glib::Error>((items,capped))}.await;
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
    fn visible(&self) -> Vec<gio::FileInfo> {
        let mut items: Vec<_> = self
            .items
            .borrow()
            .iter()
            .filter(|i| self.hidden.get() || !i.is_hidden())
            .cloned()
            .collect();
        items.sort_by_cached_key(|i| {
            (
                match self.order.get() {
                    Order::Type => i.content_type().unwrap_or_default().to_string(),
                    _ => String::new(),
                },
                if matches!(self.order.get(), Order::Modified) {
                    u64::MAX - i.attribute_uint64("time::modified")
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
                    ("copy", "Copy file"),
                    ("properties", "Properties"),
                    ("folder", "Open containing folder"),
                ],
                move |a| {
                    if let Some(d) = weak.upgrade() {
                        match a {
                            "open" => d.open_info(&info),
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
                                "{} · {}",
                                info.display_name(),
                                info.content_type().as_deref().unwrap_or("unknown type")
                            )),
                            _ => d.action("folder"),
                        }
                    }
                },
            );
        }
        self.note.set_text(&if items.is_empty() {
            String::new()
        } else {
            format!(
                "{} items · page {} of {}{}",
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
        self.open_info(&info);
    }
    fn open_info(&self, info: &gio::FileInfo) {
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

impl Drop for Desktop {
    fn drop(&mut self) {
        self.cancel.store(true, Ordering::Relaxed);
    }
}
