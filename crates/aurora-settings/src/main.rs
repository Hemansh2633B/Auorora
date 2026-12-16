//! Ordinary settings client. No DRM authority and no direct profile filesystem writes.
mod appearance;
mod devices;
mod fields;
mod panel_editor;
mod recorder;
mod startup;
use aurora_ui::{ProfileWatch, Snapshot};
use gtk::{gio, glib, prelude::*};
use std::{cell::RefCell, collections::HashMap, rc::Rc};
use toml_edit::DocumentMut;
struct Loaded {
    snapshot: Snapshot,
    document: DocumentMut,
    original: Vec<String>,
}
struct Page {
    search: gtk::SearchEntry,
    sections: HashMap<&'static str, gtk::ToggleButton>,
    panels: Rc<panel_editor::Editor>,
    _audio: aurora_system_services::audio::Mixer,
    _providers: Vec<aurora_system_services::Watch>,
    window: gtk::Window,
    note: gtk::Label,
    monitor: gtk::Label,
    desktop_path: gtk::Label,
    inputs: Vec<fields::Input>,
    buttons: Vec<gtk::Button>,
    source: RefCell<Option<Snapshot>>,
    loaded: RefCell<Option<Loaded>>,
    pending: RefCell<Option<gio::Cancellable>>,
    watch: RefCell<Option<ProfileWatch>>,
}
impl Page {
    fn enable(&self) {
        let loaded = self.loaded.borrow();
        let current = self.source.borrow();
        let matches = loaded
            .as_ref()
            .zip(current.as_ref())
            .is_some_and(|(a, b)| a.snapshot.owner == b.owner && a.snapshot.revision == b.revision);
        for (i, b) in self.buttons.iter().enumerate() {
            b.set_sensitive(
                self.pending.borrow().is_none()
                    && if i == 0 {
                        current.is_some()
                    } else {
                        matches && (i != 1 || current.as_ref().is_some_and(|s| s.valid))
                    },
            )
        }
    }
    fn load(&self) {
        let Some(s) = self.source.borrow().clone() else {
            return;
        };
        let Ok(doc) = s.text.parse::<DocumentMut>() else {
            self.note.set_text("Unreadable profile response");
            return;
        };
        if let Ok(c) = aurora_core::config::Config::parse(&s.text) {
            self.panels.load(c.shell.panel_layout());
            self.desktop_path
                .set_text(
                    &match aurora_ui::desktop_dir::location(&c.shell.desktop_directory) {
                        Ok(p) => format!(
                            "Configured desktop folder: {} (used by GTK shell on next login)",
                            p.display()
                        ),
                        Err(e) => format!("Desktop folder unavailable: {e}"),
                    },
                );
        }
        for input in &self.inputs {
            input.put(&doc)
        }
        let original = self.inputs.iter().map(|v| v.value().to_string()).collect();
        self.note.set_text(if s.valid {
            "Per-user profile · save to apply appearance and panels; session changes take effect at next login"
        } else {
            "Invalid profile. Reset or restore a backup to recover."
        });
        self.loaded.replace(Some(Loaded {
            snapshot: s,
            document: doc,
            original,
        }));
        self.monitors();
        self.enable()
    }
    fn changed(&self, s: Option<Snapshot>) {
        let owner_changed =
            self.source.borrow().as_ref().map(|s| &s.owner) != s.as_ref().map(|s| &s.owner);
        if owner_changed {
            if let Some(cancel) = self.pending.take() {
                cancel.cancel()
            }
            self.loaded.take();
        }
        let absent = s.is_none();
        self.source.replace(s);
        if absent {
            self.note.set_text("Profile service unavailable")
        } else if self.loaded.borrow().is_none() {
            self.load()
        } else if self.loaded.borrow().as_ref().map(|l| &l.snapshot.revision)
            != self.source.borrow().as_ref().map(|s| &s.revision)
        {
            self.note
                .set_text("Profile changed. Reload before editing.")
        }
        self.enable()
    }
    fn submit(self: &Rc<Self>, action: usize, owner: &str, rev: &str) {
        let source = self.source.borrow().clone();
        let Some(s) = source.filter(|s| s.owner == owner && s.revision == rev) else {
            return;
        };
        if self.pending.borrow().is_some() {
            return;
        }
        let (method, params) = match action {
            1 => {
                if !s.valid {
                    return;
                }
                let loaded = self.loaded.borrow();
                let Some(l) = loaded.as_ref() else { return };
                let mut d = l.document.clone();
                for (v, old) in self.inputs.iter().zip(&l.original) {
                    v.apply(&mut d, old)
                }
                if let Err(e) = self.panels.apply(&mut d) {
                    self.note.set_text(&e);
                    return;
                }
                let text = d.to_string();
                if let Err(error) = aurora_core::config::Config::parse(&text) {
                    self.note.set_text(&format!("Cannot save profile: {error}"));
                    return;
                }
                ("Apply", (rev, text).to_variant())
            }
            2 => ("Reset", (rev,).to_variant()),
            _ => ("RestoreBackup", (rev,).to_variant()),
        };
        let cancel = gio::Cancellable::new();
        self.pending.replace(Some(cancel.clone()));
        self.enable();
        let weak = Rc::downgrade(self);
        let guard = cancel.clone();
        s.bus.call(
            Some(owner),
            "/org/aurora/Settings1",
            "org.aurora.Settings1",
            method,
            Some(&params),
            None,
            gio::DBusCallFlags::NO_AUTO_START,
            5000,
            Some(&cancel),
            move |r| {
                let Some(p) = weak.upgrade() else { return };
                if guard.is_cancelled() {
                    return;
                }
                p.pending.take();
                match r {
                    Ok(v) => {
                        let revision = v.get::<(String,)>().map(|v| v.0);
                        p.loaded.take();
                        if revision.as_ref() == p.source.borrow().as_ref().map(|s| &s.revision) {
                            p.load()
                        } else {
                            p.note.set_text("Saved. Waiting for the updated profile…")
                        }
                    }
                    Err(e) => p.note.set_text(&format!(
                        "Request failed: {}",
                        gio::DBusError::remote_error(&e)
                            .as_deref()
                            .unwrap_or("service unavailable")
                    )),
                }
                p.enable()
            },
        );
    }
    fn action(self: &Rc<Self>, i: usize) {
        if i == 0 {
            self.load();
            return;
        }
        let Some((owner, rev)) = self
            .loaded
            .borrow()
            .as_ref()
            .map(|l| (l.snapshot.owner.clone(), l.snapshot.revision.clone()))
        else {
            return;
        };
        if i == 1 {
            self.submit(i, &owner, &rev);
            return;
        }
        let d = gtk::MessageDialog::builder()
            .transient_for(&self.window)
            .modal(true)
            .text(if i == 2 {
                "Back up this profile and reset to defaults?"
            } else {
                "Restore the last validated backup?"
            })
            .build();
        d.add_buttons(&[
            ("_Cancel", gtk::ResponseType::Cancel),
            (
                if i == 2 { "_Reset" } else { "_Restore" },
                gtk::ResponseType::Ok,
            ),
        ]);
        d.set_default_response(gtk::ResponseType::Cancel);
        let weak = Rc::downgrade(self);
        glib::spawn_future_local(async move {
            if d.run_future().await == gtk::ResponseType::Ok {
                if let Some(p) = weak.upgrade() {
                    p.submit(i, &owner, &rev)
                }
            }
            d.destroy();
        });
    }
    fn monitors(&self) {
        let list = gtk::prelude::WidgetExt::display(&self.window).monitors();
        let mut text = vec![];
        for i in 0..list.n_items().min(32) {
            if let Some(m) = list.item(i).and_downcast::<gtk::gdk::Monitor>() {
                let g = m.geometry();
                let rate = m.refresh_rate();
                let refresh = if rate > 0 {
                    format!("{:.2} Hz", f64::from(rate) / 1000.)
                } else {
                    "refresh unavailable".into()
                };
                text.push(format!(
                    "{} · {}×{} logical at {}, {} · scale {} · {refresh}",
                    m.model().as_deref().unwrap_or("Output"),
                    g.width(),
                    g.height(),
                    g.x(),
                    g.y(),
                    m.scale_factor()
                ));
            }
        }
        let snapshot = self.loaded.borrow();
        let keys = snapshot
            .as_ref()
            .and_then(|s| s.document.get("keybindings"));
        let modifier = keys
            .and_then(|k| k.get("modifier"))
            .and_then(toml_edit::Item::as_str)
            .unwrap_or("super");
        let chord = keys
            .and_then(|k| k.get("bindings"))
            .and_then(|b| b.get("display_settings"))
            .and_then(toml_edit::Item::as_str)
            .unwrap_or("mod+shift+d");
        if chord.is_empty() {
            text.push("Saved display editor shortcut disabled.".into())
        } else {
            text.push(format!(
                "Saved display editor shortcut: {}",
                chord
                    .split('+')
                    .map(|s| if s == "mod" { modifier } else { s })
                    .collect::<Vec<_>>()
                    .join("+")
            ));
        }
        text.push("The running session may use a different profile. Native previews use one atomic DRM card and linear XRGB8888 GLES composition. No multi-GPU, HDR or VRR control. A disconnected output cannot be restored. Settings has no device access.".into());
        self.monitor.set_text(&text.join("\n"));
    }
}
fn main() -> glib::ExitCode {
    let app = gtk::Application::builder()
        .application_id("org.aurora.Settings")
        .flags(gio::ApplicationFlags::HANDLES_COMMAND_LINE)
        .build();
    let state = Rc::new(RefCell::new(None::<Rc<Page>>));
    let current = state.clone();
    app.connect_activate(move |app| activate(app, &current));
    let target = state.clone();
    app.connect_command_line(move |app, cmd| {
        let args = cmd.arguments();
        let section = match args.as_slice() {
            [_] => None,
            [_, name] => name.to_str().filter(|s| {
                aurora_core::settings_catalog::SECTIONS
                    .iter()
                    .any(|(name, _)| name == s)
            }),
            _ => return 2,
        };
        if args.len() > 1 && section.is_none() {
            return 2;
        }
        app.activate();
        if let Some(page) = target.borrow().as_ref() {
            if let Some(b) = section.and_then(|s| page.sections.get(s)) {
                page.search.set_text("");
                b.set_active(true);
            }
        }
        0
    });
    let code = app.run();
    state.take();
    code
}
fn activate(app: &gtk::Application, current: &RefCell<Option<Rc<Page>>>) {
    if let Some(p) = current.borrow().as_ref() {
        p.window.present();
        return;
    }
    let window = gtk::ApplicationWindow::builder()
        .application(app)
        .title("Aurora Settings")
        .default_width(700)
        .default_height(510)
        .build();
    let root = gtk::Box::new(gtk::Orientation::Vertical, 8);
    window.set_child(Some(&root));
    window.add_css_class("aurora-chrome");
    let bar = gtk::HeaderBar::new();
    let nav = gtk::ToggleButton::with_label("Sections");
    nav.set_active(true);
    bar.pack_start(&nav);
    window.set_titlebar(Some(&bar));
    let body = gtk::Box::new(gtk::Orientation::Horizontal, 8);
    body.set_vexpand(true);
    root.append(&body);
    let stack = gtk::Stack::builder()
        .hexpand(true)
        .vexpand(true)
        .hhomogeneous(false)
        .vhomogeneous(false)
        .build();
    let sidebar = gtk::Box::new(gtk::Orientation::Vertical, 4);
    sidebar.update_property(&[gtk::accessible::Property::Label("Settings sections")]);
    let mut group: Option<gtk::ToggleButton> = None;
    let scroll = gtk::ScrolledWindow::builder()
        .child(&sidebar)
        .min_content_width(128)
        .hscrollbar_policy(gtk::PolicyType::Never)
        .build();
    nav.bind_property("active", &scroll, "visible")
        .sync_create()
        .build();
    let toggle = nav.downgrade();
    window.connect_realize(move |w| {
        if let Some(surface) = w.surface() {
            let toggle = toggle.clone();
            let narrow = std::cell::Cell::new(None);
            surface.connect_layout(move |_, width, _| {
                let compact = width < 560;
                if narrow.replace(Some(compact)) != Some(compact) {
                    if let Some(b) = toggle.upgrade() {
                        b.set_active(!compact)
                    }
                }
            });
        }
    });
    body.append(&scroll);
    body.append(&stack);
    let mut pages = HashMap::new();
    let mut sections = HashMap::new();
    let search = gtk::SearchEntry::new();
    search.set_placeholder_text(Some("Find a setting…"));
    search.update_property(&[gtk::accessible::Property::Label("Find a settings section")]);
    sidebar.append(&search);
    let no_match = gtk::Label::new(Some("No matching sections"));
    sidebar.append(&no_match);
    no_match.set_visible(false);
    for &(title, description) in aurora_core::settings_catalog::SECTIONS {
        let page = gtk::Box::builder()
            .orientation(gtk::Orientation::Vertical)
            .spacing(8)
            .margin_top(8)
            .margin_bottom(8)
            .margin_start(8)
            .margin_end(8)
            .build();
        let scroll = gtk::ScrolledWindow::builder().child(&page).build();
        stack.add_titled(&scroll, Some(title), title);
        let item = gtk::ToggleButton::with_label(title);
        item.set_group(group.as_ref());
        item.set_tooltip_text(Some(description));
        let target = stack.clone();
        item.connect_toggled(move |button| {
            if button.is_active() {
                target.set_visible_child_name(title)
            }
        });
        if group.is_none() {
            item.set_active(true);
            group = Some(item.clone());
        }
        sidebar.append(&item);
        sections.insert(title, item);
        pages.insert(title, page);
    }
    let items = sections.clone();
    search.connect_search_changed(move |entry| {
        let query = entry.text();
        let mut first = None;
        let mut current_visible = false;
        for &(title, hint) in aurora_core::settings_catalog::SECTIONS {
            let button = &items[title];
            let visible = aurora_core::settings_catalog::matches(title, hint, &query);
            button.set_visible(visible);
            if visible && first.is_none() {
                first = Some(button)
            }
            current_visible |= visible && button.is_active();
        }
        no_match.set_visible(first.is_none());
        if !current_visible {
            if let Some(b) = first {
                b.set_active(true);
            }
        }
    });
    startup::build(&pages["Startup Applications"]);
    devices::input(&pages["Mouse"]);
    let test_key = gtk::Button::with_label("Test a physical function key…");
    test_key.connect_clicked(recorder::probe);
    pages["Keyboard"].prepend(&test_key);
    devices::hotkey_test(&pages["Keyboard"]);
    devices::input(&pages["Keyboard"]);
    pages["Keyboard"].append(&gtk::Label::builder().wrap(true).xalign(0.).label("Function row: F1–F24 go to applications unless bound. Fn may be handled in firmware. Fn-lock state: not exposed. Use a supported firmware control. Record listens only inside its dialog; Save validates conflicts for next login.").build());
    devices::locks(&pages["Keyboard"]);
    let inputs = fields::Input::all(|title, row| pages[title].append(row));
    let monitor = gtk::Label::builder().wrap(true).xalign(0.).build();
    pages["Displays"].append(&monitor);
    let desktop_path = gtk::Label::builder().wrap(true).xalign(0.).build();
    pages["Appearance"].append(&desktop_path);
    pages["About"].append(&gtk::Label::builder().label(concat!("Aurora ", env!("CARGO_PKG_VERSION"), " · native DRM is experimental. Device controls use existing system services and their authorization policies.")).wrap(true).build());
    let kernel = gtk::Label::builder().xalign(0.).build();
    pages["About"].append(&kernel);
    pages["Power"].append(
        &gtk::Label::builder()
            .xalign(0.)
            .wrap(true)
            .label("For sleep inhibition, suspend, restart and shutdown, open Session.")
            .build(),
    );
    glib::spawn_future_local(async move {
        if let Ok(Ok(release)) =
            gio::spawn_blocking(|| std::fs::read_to_string("/proc/sys/kernel/osrelease")).await
        {
            kernel.set_text(&format!(
                "Kernel {} · {}",
                release.trim(),
                std::env::consts::ARCH
            ));
        }
    });
    pages["Keyboard"].append(&gtk::Label::builder().xalign(0.).wrap(true).label("Use mod for the primary modifier. Empty chords disable an action. Conflicts are rejected on save.").build());
    let note = gtk::Label::builder()
        .label("Connecting to profile service…")
        .wrap(true)
        .build();
    root.append(&note);
    let actions = gtk::FlowBox::builder()
        .selection_mode(gtk::SelectionMode::None)
        .min_children_per_line(1)
        .max_children_per_line(4)
        .build();
    root.append(&actions);
    let buttons = [
        "Reload profile",
        "Save profile",
        "Reset profile",
        "Restore backup",
    ]
    .map(|t| {
        let b = gtk::Button::with_label(t);
        actions.insert(&b, -1);
        b
    });
    let mut _providers: Vec<_> = [
        ("Network", aurora_system_services::Service::Network),
        ("Bluetooth", aurora_system_services::Service::Bluetooth),
        ("Power", aurora_system_services::Service::Power),
        ("Power", aurora_system_services::Service::Profiles),
        ("Keyboard", aurora_system_services::Service::KeyboardLight),
        ("Session", aurora_system_services::Service::Session),
    ]
    .into_iter()
    .map(|(title, service)| devices::attach(window.upcast_ref(), &pages[title], service))
    .collect();
    for (label, name) in [
        ("Profile service", "org.aurora.Settings1"),
        ("Notification center", "org.freedesktop.Notifications"),
        ("Public portal", "org.freedesktop.portal.Desktop"),
    ] {
        let state = gtk::Label::builder().xalign(0.).build();
        pages["About"].append(&state);
        _providers.push(aurora_system_services::session_presence(
            name,
            move |present| {
                state.set_text(&format!(
                    "{label}: {}",
                    if present { "running" } else { "not running" }
                ));
            },
        ));
    }
    let p = Rc::new(Page {
        sections,
        search,
        panels: panel_editor::Editor::new(&pages["Panels"]),
        _audio: devices::audio(&pages["Audio"]),
        _providers,
        window: window.upcast(),
        monitor,
        desktop_path,
        note,
        inputs,
        buttons: buttons.into(),
        watch: RefCell::default(),
        source: RefCell::default(),
        loaded: RefCell::default(),
        pending: RefCell::default(),
    });
    appearance::palettes(&pages["Appearance"], &p);
    for (i, b) in p.buttons.iter().enumerate() {
        let weak = Rc::downgrade(&p);
        b.connect_clicked(move |_| {
            if let Some(p) = weak.upgrade() {
                p.action(i)
            }
        });
    }
    p.enable();
    p.monitors();
    let weak = Rc::downgrade(&p);
    gtk::prelude::WidgetExt::display(&p.window)
        .monitors()
        .connect_items_changed(move |_, _, _, _| {
            if let Some(p) = weak.upgrade() {
                for input in &p.inputs {
                    input.refresh_outputs();
                }
                p.monitors()
            }
        });
    let weak = Rc::downgrade(&p);
    let chrome = aurora_ui::Chrome::install();
    p.watch.replace(Some(aurora_ui::watch_snapshot(move |s| {
        if let (Some(c), Some(profile)) = (
            &chrome,
            s.as_ref()
                .filter(|s| s.valid)
                .and_then(|s| aurora_core::config::Config::parse(&s.text).ok()),
        ) {
            c.configure(&profile.shell)
        }
        if let Some(p) = weak.upgrade() {
            p.changed(s)
        }
    })));
    p.window.present();
    current.replace(Some(p));
}
