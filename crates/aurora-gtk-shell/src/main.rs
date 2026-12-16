//! Staged GTK shell. Only the compositor can validate and activate a task.
mod chooser;
mod desktop;
mod media;
mod trash;
mod tray;
use aurora_core::{
    config::Config,
    panels::{Kind as WidgetKind, Panel, PanelId, Style},
};
use gtk::{gdk, gio, glib, prelude::*};
use gtk4_layer_shell::{Edge, KeyboardMode, Layer, LayerShell};
use std::{
    cell::RefCell,
    collections::{HashMap, VecDeque},
    os::{fd::AsRawFd, unix::net::UnixDatagram},
    path::{Path, PathBuf},
    rc::Rc,
};
type Task = (u64, String, String);
#[derive(Clone, PartialEq)]
struct OverviewRow {
    ws: u8,
    out: u64,
    id: u64,
    label: String,
}
#[derive(Default)]
struct State {
    ids: HashMap<String, u64>,
    ws: u8,
    spaces: Vec<(u8, String, bool)>,
    panel_keyboard: Option<u64>,
    peeking: bool,
    open: u64,
    switch: bool,
    backward: bool,
    tasks: Vec<Task>,
    overview: Option<Vec<OverviewRow>>,
    titles: HashMap<u64, String>,
}
impl State {
    fn parse(text: &str) -> Option<Self> {
        let mut lines = text.lines();
        let mut header = lines.next()?.split_ascii_whitespace();
        if header.next() != Some("2") || header.next() != Some("state") {
            return None;
        }
        let mut s = Self {
            ws: header.next()?.parse().ok()?,
            open: header.next()?.parse().ok()?,
            ..Default::default()
        };
        for output in header.take(8) {
            let mut o = output.split(':');
            let id = o.next()?.parse().ok()?;
            s.ids.insert(o.next()?.into(), id);
        }
        for line in lines {
            let f: Vec<_> = line.split('\t').collect();
            match f.as_slice() {
                ["peek-desktop"] => s.peeking = true,
                ["panel-focus", out] => s.panel_keyboard = Some(out.parse().ok()?),
                ["switch", dir] => {
                    s.switch = true;
                    s.backward = *dir == "previous"
                }
                ["space", id, name, empty] => {
                    s.spaces
                        .push((id.parse().ok()?, (*name).into(), *empty == "1"))
                }
                ["overview"] => s.overview = Some(Vec::new()),
                ["row", ws, out, id, status, title, app] => {
                    s.overview.as_mut()?.push(OverviewRow {
                        ws: ws.parse().ok()?,
                        out: out.parse().ok()?,
                        id: id.parse().ok()?,
                        label: format!("{status}: {title} · {app}"),
                    })
                }
                ["task", id, title, app] => {
                    s.tasks
                        .push((id.parse().ok()?, (*title).into(), (*app).into()))
                }
                [id, count, title, app] => {
                    s.titles.insert(
                        id.parse().ok()?,
                        if *count == "0" {
                            String::new()
                        } else {
                            format!("{count} · {}", if title.is_empty() { app } else { title })
                        },
                    );
                }
                _ => (),
            }
        }
        Some(s)
    }
}
fn layer(mon: &gdk::Monitor, title: &str, kind: Layer, keyboard: KeyboardMode) -> gtk::Window {
    let w = gtk::Window::builder().title(title).decorated(false).build();
    w.init_layer_shell();
    w.set_namespace(Some(title));
    w.set_monitor(Some(mon));
    w.set_layer(kind);
    w.set_keyboard_mode(keyboard);
    w.add_css_class("aurora-chrome");
    w
}
struct Head {
    mon: gdk::Monitor,
    bg: gtk::Window,
    backdrop: gtk::Overlay,
    panels: Vec<PanelView>,
    keyboard_panel: Option<PanelId>,
}
struct PanelView {
    spec: Panel,
    explicit: bool,
    panel: gtk::Window,
    hour12: bool,
    peek: gtk::Button,
    _trash_status: Option<Rc<trash::Status>>,
    volume: gtk::Button,
    battery: gtk::Button,
    spaces: gtk::ComboBoxText,
    space_rows: Vec<(u8, String, bool)>,
    numbers_only: bool,
    space_admin: gtk::MenuButton,
    first: Option<gtk::Widget>,
    listening: Rc<std::cell::Cell<bool>>,
    title: gtk::Label,
    clock: gtk::Label,
    network: gtk::Label,
}
impl Drop for PanelView {
    fn drop(&mut self) {
        self.panel.destroy()
    }
}
impl Drop for Head {
    fn drop(&mut self) {
        self.bg.destroy();
    }
}
struct Shell {
    ctl: UnixDatagram,
    config: Config,
    panel_settings: RefCell<aurora_core::config::ShellConfig>,
    monitors: gio::ListModel,
    state: RefCell<State>,
    heads: RefCell<HashMap<u64, Head>>,
    popup: RefCell<Option<(u64, gtk::Window)>>,
    recent: RefCell<VecDeque<String>>,
    desktop: Rc<desktop::Desktop>,
    wallpaper: RefCell<Option<gdk::Texture>>,
    artwork: aurora_shell_common::wallpaper::Loader,
    colors: gtk::CssProvider,
    network: gio::NetworkMonitor,
    service_status: RefCell<String>,
    trash_status: RefCell<std::rc::Weak<trash::Status>>,
}
fn set_picture(backdrop: &gtk::Overlay, image: Option<&gdk::Texture>) {
    if let Some(image) = image {
        let picture = gtk::Picture::for_paintable(image);
        picture.set_can_shrink(true);
        picture.set_content_fit(gtk::ContentFit::Cover);
        backdrop.set_child(Some(&picture));
    } else {
        backdrop.set_child(None::<&gtk::Widget>);
    }
}
fn set_colors(css: &gtk::CssProvider, shell: &aurora_core::config::ShellConfig) {
    css.load_from_data(&format!("window.wallpaper {{background-color: #{:06x};}} window.accent-panel {{background-color: #{:06x};}}",shell.background,shell.accent));
}
impl Shell {
    fn set_wallpaper(&self, image: Option<gdk::Texture>) {
        for h in self.heads.borrow().values() {
            set_picture(&h.backdrop, image.as_ref());
        }
        self.wallpaper.replace(image);
    }

    fn send(&self, text: &str) {
        if let Err(e) = self.ctl.send(text.as_bytes()) {
            eprintln!("shell control: {e}")
        }
    }
    fn head(self: &Rc<Self>, mon: gdk::Monitor, id: u64) -> Head {
        let bg = layer(
            &mon,
            "Aurora background",
            Layer::Background,
            KeyboardMode::OnDemand,
        );
        for edge in [Edge::Top, Edge::Bottom, Edge::Left, Edge::Right] {
            bg.set_anchor(edge, true)
        }
        bg.add_css_class("wallpaper");
        bg.set_exclusive_zone(-1);
        let backdrop = gtk::Overlay::new();
        bg.set_child(Some(&backdrop));
        set_picture(&backdrop, self.wallpaper.borrow().as_ref());
        bg.add_tick_callback(|_, _| {
            aurora_shell_common::autostart::session::shell_ready();
            gtk::glib::ControlFlow::Break
        });
        bg.present();
        let panels = self
            .panel_settings
            .borrow()
            .panels_for(&mon.connector().unwrap_or_default())
            .iter()
            .map(|p| self.panel(&mon, id, p))
            .collect();
        Head {
            mon,
            bg,
            backdrop,
            panels,
            keyboard_panel: None,
        }
    }
    fn update_layout(self: &Rc<Self>, cfg: aurora_core::config::ShellConfig) {
        let old = self.panel_settings.replace(cfg.clone());
        if old.show_desktop_files != cfg.show_desktop_files {
            self.desktop.show_files(cfg.show_desktop_files);
        }
        if old.desktop_icon_size != cfg.desktop_icon_size {
            self.desktop.resize_icons(i32::from(cfg.desktop_icon_size));
        }
        if old.wallpaper != cfg.wallpaper {
            self.set_wallpaper(None);
            self.artwork.select(&cfg.wallpaper);
        }
        if old.background != cfg.background || old.accent != cfg.accent {
            set_colors(&self.colors, &cfg);
        }
        if old.panels == cfg.panels
            && old.panel_height == cfg.panel_height
            && old.panel_edge == cfg.panel_edge
        {
            return;
        }
        let explicit = self.panel_settings.borrow().panels.is_some();
        for (id, h) in self.heads.borrow_mut().iter_mut() {
            let mut prior = std::mem::take(&mut h.panels);
            h.panels = self
                .panel_settings
                .borrow()
                .panels_for(&h.mon.connector().unwrap_or_default())
                .iter()
                .map(|p| {
                    if let Some(idx) = prior
                        .iter()
                        .position(|v| v.spec == *p && v.explicit == explicit)
                    {
                        prior.remove(idx)
                    } else {
                        self.panel(&h.mon, *id, p)
                    }
                })
                .collect();
        }
        self.sync(false);
    }
    fn panel(self: &Rc<Self>, mon: &gdk::Monitor, id: u64, spec: &Panel) -> PanelView {
        let panel = layer(mon, "Aurora panel", Layer::Top, KeyboardMode::None);
        panel.set_title(Some(&format!(
            "Aurora panel · {}",
            mon.connector().unwrap_or_default()
        )));
        if std::env::var_os("AURORA_LAYER_TRACE").is_some() {
            panel.connect_map(move |w| {
                eprintln!(
                    "GTK map id={id} backend={} visible={} allocated={}x{}",
                    gtk::prelude::WidgetExt::display(w).type_().name(),
                    w.is_visible(),
                    w.width(),
                    w.height()
                )
            });
        }
        let explicit = self.panel_settings.borrow().panels.is_some();
        if explicit {
            panel.set_title(Some(&format!(
                "Aurora panel · {} · {}",
                mon.connector().unwrap_or_default(),
                spec.id.0
            )));
        }
        let (anchors, (w, h), zone) = spec.geometry();
        for ((bit, edge), margin) in [
            (1, Edge::Top),
            (8, Edge::Right),
            (2, Edge::Bottom),
            (4, Edge::Left),
        ]
        .into_iter()
        .zip(spec.margins())
        {
            panel.set_anchor(edge, anchors & bit != 0);
            LayerShell::set_margin(&panel, edge, margin);
        }
        if zone > 0 {
            panel.auto_exclusive_zone_enable()
        } else {
            panel.set_exclusive_zone(0)
        }
        panel.set_default_size(
            if w == 0 { -1 } else { w as i32 },
            if h == 0 { -1 } else { h as i32 },
        );
        if spec.style == Style::Accent {
            panel.add_css_class("accent-panel")
        }
        let bar = gtk::Box::new(
            if spec.vertical() {
                gtk::Orientation::Vertical
            } else {
                gtk::Orientation::Horizontal
            },
            4,
        );
        bar.set_margin_start(4);
        bar.set_margin_end(4);
        panel.set_child(Some(&bar));
        let apps = gtk::Button::with_label("Applications");
        let weak = Rc::downgrade(self);
        apps.connect_clicked(move |_| {
            if let Some(s) = weak.upgrade() {
                s.send(&format!("1 launcher {id}"))
            }
        });
        let spaces = gtk::ComboBoxText::new();
        let weak = Rc::downgrade(self);
        spaces.connect_changed(move |b| {
            if let (Some(s), Some(n)) = (
                weak.upgrade(),
                b.active_id().and_then(|s| s.parse::<u8>().ok()),
            ) {
                if s.state.borrow().ws != n {
                    s.send(&format!("1 workspace {n}"));
                }
            }
        });
        let pager = spec
            .widgets
            .iter()
            .find(|w| w.kind == WidgetKind::Pager)
            .map(|w| w.pager)
            .unwrap_or_default();
        let scroll = gtk::EventControllerScroll::new(
            gtk::EventControllerScrollFlags::BOTH_AXES | gtk::EventControllerScrollFlags::DISCRETE,
        );
        scroll.set_propagation_phase(gtk::PropagationPhase::Capture);
        let weak = Rc::downgrade(self);
        scroll.connect_scroll(move |_, dx, dy| {
            if let Some(shell) = weak.upgrade() {
                let state = shell.state.borrow();
                let ids: Vec<_> = state.spaces.iter().map(|r| r.0).collect();
                let delta = if dy != 0. { dy } else { dx };
                if let Some(n) = pager.scroll_target(&ids, state.ws, delta as i32) {
                    shell.send(&format!("1 workspace {n}"));
                }
            }
            glib::Propagation::Stop
        });
        spaces.add_controller(scroll);
        spaces.update_property(&[gtk::accessible::Property::Label("Current workspace")]);
        let title = gtk::Label::new(None);
        title.set_ellipsize(gtk::pango::EllipsizeMode::End);
        title.set_hexpand(true);
        let menu = gtk::MenuButton::builder().label("Desktop").build();
        let pop = gtk::Popover::new();
        let links = gtk::Box::new(gtk::Orientation::Vertical, 2);
        let status = gtk::Label::new(None);
        status.set_wrap(true);
        for (label, desktop) in [
            ("Files", "org.aurora.Files.desktop"),
            ("Terminal", "org.aurora.Terminal.desktop"),
            ("System Monitor", "org.aurora.SystemMonitor.desktop"),
            ("Notifications", "aurora-notifications.desktop"),
            ("Settings", "aurora-settings.desktop"),
        ] {
            let b = gtk::Button::with_label(label);
            links.append(&b);
            let status = status.clone();
            let weak = Rc::downgrade(self);
            b.connect_clicked(move |_| {
                if let Some(s) = weak.upgrade() {
                    s.send("3 dismiss-panel");
                }
                match gio::DesktopAppInfo::new(desktop) {
                    Some(a) => {
                        if let Err(e) = a.launch(&[], None::<&gio::AppLaunchContext>) {
                            status.set_text(&e.to_string())
                        }
                    }
                    None => status.set_text(&format!("{label} is not installed")),
                }
            });
        }
        let edit = gtk::Button::with_label("Edit panels");
        edit.set_sensitive(gio::DesktopAppInfo::new("aurora-settings.desktop").is_some());
        edit.connect_clicked(|_| {
            if let Some(a) = gio::DesktopAppInfo::new("aurora-settings.desktop") {
                a.launch_action("Panels", None::<&gio::AppLaunchContext>);
            }
        });
        links.append(&edit);
        let overview = gtk::Button::with_label("Task overview");
        let weak = Rc::downgrade(self);
        let menu_popup = pop.downgrade();
        overview.connect_clicked(move |_| {
            if let Some(p) = menu_popup.upgrade() {
                p.popdown();
            }
            if let Some(s) = weak.upgrade() {
                s.send(&format!("3 overview {id}"));
            }
        });
        links.append(&overview);
        links.append(&media::button());
        let space_admin = gtk::MenuButton::builder()
            .label("Manage workspaces")
            .build();
        links.append(&space_admin);
        links.append(&status);
        pop.set_child(Some(&links));
        menu.set_popover(Some(&pop));
        let network = gtk::Label::new(None);
        network.set_tooltip_text(Some("Network, battery and volume when available"));
        network.set_ellipsize(gtk::pango::EllipsizeMode::End);
        network.set_max_width_chars(22);
        network.set_margin_end(4);
        let clock = gtk::Label::new(None);
        let calendar = gtk::MenuButton::new();
        calendar.set_child(Some(&clock));
        let date = gtk::Popover::new();
        date.set_child(Some(&gtk::Calendar::new()));
        calendar.set_popover(Some(&date));
        calendar.update_property(&[gtk::accessible::Property::Label("Calendar")]);
        let net_button = gtk::Button::new();
        if explicit {
            net_button.set_child(Some(&network));
        }
        let volume = gtk::Button::with_label("Volume unavailable");
        let alerts = gtk::Button::with_label("Notifications");
        let battery = gtk::Button::with_label("Battery unavailable");
        let minimize_all = gtk::Button::with_label("Minimize or restore all");
        let weak = Rc::downgrade(self);
        minimize_all.connect_clicked(move |_| {
            if let Some(s) = weak.upgrade() {
                s.send("2 minimize-all");
            }
        });
        let peek = gtk::Button::with_label("Peek at desktop");
        let weak = Rc::downgrade(self);
        peek.connect_clicked(move |_| {
            if let Some(shell) = weak.upgrade() {
                shell.send("2 peek-desktop");
            }
        });
        let trash = gtk::Button::with_label("Trash");
        let files = gtk::Button::with_label("Files");
        let terminal = gtk::Button::with_label("Terminal");
        let monitor = gtk::Button::with_label("System Monitor");
        let clipboard = gtk::Button::with_label("Clipboard history");
        for (button, entry, action) in [
            (&trash, "org.aurora.Files.desktop", Some("Trash")),
            (&battery, "aurora-settings.desktop", Some("Power")),
            (&files, "org.aurora.Files.desktop", None),
            (&terminal, "org.aurora.Terminal.desktop", None),
            (&monitor, "org.aurora.SystemMonitor.desktop", None),
            (&clipboard, "aurora-clipboard.desktop", None),
            (&volume, "aurora-settings.desktop", Some("Audio")),
            (&net_button, "aurora-settings.desktop", Some("Network")),
            (&alerts, "aurora-notifications.desktop", None),
        ] {
            button.set_sensitive(gio::DesktopAppInfo::new(entry).is_some());
            button.connect_clicked(move |_| {
                if let Some(app) = gio::DesktopAppInfo::new(entry) {
                    if let Some(action) = action {
                        app.launch_action(action, None::<&gio::AppLaunchContext>)
                    } else if let Err(e) = app.launch(&[], None::<&gio::AppLaunchContext>) {
                        eprintln!("panel launch: {e}");
                    }
                }
            });
        }
        let tasks = gtk::Button::new();
        if explicit {
            tasks.set_child(Some(&title));
        }
        tasks.update_property(&[gtk::accessible::Property::Label("Task overview")]);
        let weak = Rc::downgrade(self);
        tasks.connect_clicked(move |_| {
            if let Some(s) = weak.upgrade() {
                s.send(&format!("3 overview {id}"));
            }
        });
        let tray = spec
            .widgets
            .iter()
            .any(|w| w.kind == WidgetKind::Tray)
            .then(tray::button);
        let mut first = None;
        let mut hour12 = false;
        for widget in &spec.widgets {
            let item: &gtk::Widget = match widget.kind {
                WidgetKind::Launcher => apps.upcast_ref(),
                WidgetKind::Tasks if !explicit => title.upcast_ref(),
                WidgetKind::Tasks => tasks.upcast_ref(),
                WidgetKind::Pager => spaces.upcast_ref(),
                WidgetKind::Desktop => menu.upcast_ref(),
                WidgetKind::Network if explicit => net_button.upcast_ref(),
                WidgetKind::Network => network.upcast_ref(),
                WidgetKind::Notifications => alerts.upcast_ref(),
                WidgetKind::Trash => trash.upcast_ref(),
                WidgetKind::Battery => battery.upcast_ref(),
                WidgetKind::MinimizeAll => minimize_all.upcast_ref(),
                WidgetKind::PeekDesktop => peek.upcast_ref(),
                WidgetKind::Clipboard => clipboard.upcast_ref(),
                WidgetKind::Files => files.upcast_ref(),
                WidgetKind::Terminal => terminal.upcast_ref(),
                WidgetKind::Monitor => monitor.upcast_ref(),
                WidgetKind::Volume => volume.upcast_ref(),
                WidgetKind::Tray => tray.as_ref().expect("tray configured").upcast_ref(),
                WidgetKind::Clock => {
                    hour12 = widget.hour12;
                    calendar.upcast_ref()
                }
            };
            if first.is_none()
                && item.is_sensitive()
                && (explicit || !matches!(widget.kind, WidgetKind::Tasks | WidgetKind::Network))
            {
                first = Some(item.clone());
            }
            if explicit {
                item.set_tooltip_text(Some(widget.kind.metadata().description));
            }
            bar.append(item);
        }
        let keys = gtk::EventControllerKey::new();
        let weak = Rc::downgrade(self);
        keys.set_propagation_phase(gtk::PropagationPhase::Capture);
        let source = spec.id.clone();
        keys.connect_key_pressed(move |_, key, _, mods| {
            let Some(shell) = weak.upgrade() else {
                return glib::Propagation::Proceed;
            };
            if key == gdk::Key::F6
                && (mods & !(gdk::ModifierType::SHIFT_MASK | gdk::ModifierType::LOCK_MASK))
                    .is_empty()
                && shell.cycle_panel(id, &source, mods.contains(gdk::ModifierType::SHIFT_MASK))
            {
                return glib::Propagation::Stop;
            }
            glib::Propagation::Proceed
        });
        // Let a popover consume Escape before relinquishing panel navigation.
        let dismiss = gtk::EventControllerKey::new();
        let weak = Rc::downgrade(self);
        dismiss.connect_key_pressed(move |_, key, _, _| {
            if key == gdk::Key::Escape {
                if let Some(shell) = weak.upgrade() {
                    shell.send("3 dismiss-panel");
                }
                return glib::Propagation::Stop;
            }
            glib::Propagation::Proceed
        });
        let listening = Rc::new(std::cell::Cell::new(false));
        let requested = listening.clone();
        let button = first.as_ref().map(|w| w.downgrade());
        panel.connect_is_active_notify(move |w| {
            if w.is_active() && requested.get() {
                if let Some(button) = button.as_ref().and_then(|w| w.upgrade()) {
                    button.grab_focus();
                }
            }
        });
        panel.add_controller(dismiss);
        panel.add_controller(keys);
        panel.present();
        PanelView {
            spec: spec.clone(),
            explicit,
            panel,
            hour12,
            _trash_status: spec
                .widgets
                .iter()
                .any(|w| w.kind == WidgetKind::Trash)
                .then(|| trash::Status::attach(&self.trash_status, &trash)),
            peek,
            battery,
            volume,
            spaces,
            space_admin,
            space_rows: vec![],
            numbers_only: pager.numbers_only,
            first,
            listening,
            title,
            clock,
            network,
        }
    }
    // The compositor grants navigation on one output. Only the shell knows
    // the profile order and stable panel IDs; no new compositor command needed.
    fn cycle_panel(self: &Rc<Self>, output: u64, source: &PanelId, reverse: bool) -> bool {
        if self.state.borrow().panel_keyboard != Some(output) {
            return false;
        }
        {
            let mut heads = self.heads.borrow_mut();
            let Some(h) = heads.get_mut(&output) else {
                return false;
            };
            let eligible: Vec<_> = h.panels.iter().filter(|p| p.first.is_some()).collect();
            let Some(i) = eligible
                .iter()
                .position(|v| &v.spec.id == source && v.listening.get())
            else {
                return false;
            };
            let n = eligible.len();
            let next = (i + if reverse { n - 1 } else { 1 }) % n;
            h.keyboard_panel = Some(eligible[next].spec.id.clone());
        }
        self.sync(false);
        true
    }
    fn network(&self) {
        let service = self.service_status.borrow();
        let text = if !service.is_empty() && service.as_str() != "Settings" {
            service.as_str()
        } else if self.network.is_network_available() {
            "Online"
        } else {
            "Offline"
        };
        for head in self.heads.borrow().values() {
            for p in &head.panels {
                p.network.set_text(if p.explicit {
                    service
                        .split(" · ")
                        .find(|s| matches!(*s, "Online" | "Offline" | "Connecting"))
                        .unwrap_or("Network unavailable")
                } else {
                    text
                });
                p.battery
                    .set_label(aurora_shell_common::status::battery_label(&service));
                p.volume.set_label(
                    service
                        .split(" · ")
                        .find(|s| s.starts_with("Vol ") || *s == "Muted")
                        .unwrap_or("Volume unavailable"),
                );
            }
        }
    }
    fn clock(&self) {
        if let Ok(now) = glib::DateTime::now_local() {
            for h in self.heads.borrow().values() {
                for p in &h.panels {
                    if let Ok(t) = now.format(if p.hour12 { "%I:%M %p" } else { "%H:%M" }) {
                        p.clock.set_text(&t);
                    }
                }
            }
        }
    }
    fn sync(self: &Rc<Self>, tasks_changed: bool) {
        let state = self.state.borrow();
        let mut heads = self.heads.borrow_mut();
        let mut live = vec![];
        for mon in self.monitors.iter::<gdk::Monitor>().flatten() {
            let Some(id) = mon
                .connector()
                .and_then(|c| state.ids.get(c.as_str()).copied())
            else {
                continue;
            };
            live.push(id);
            if heads.get(&id).is_some_and(|h| h.mon != mon) {
                heads.remove(&id);
            }
            let h = heads.entry(id).or_insert_with(|| {
                eprintln!(
                    "GTK creating panel for output {} ({id})",
                    mon.connector().unwrap_or_default()
                );
                self.head(mon, id)
            });
            if state.panel_keyboard != Some(id) {
                h.keyboard_panel = None;
            } else if !h
                .panels
                .iter()
                .any(|p| p.first.is_some() && Some(&p.spec.id) == h.keyboard_panel.as_ref())
            {
                h.keyboard_panel = h
                    .panels
                    .iter()
                    .find(|p| p.first.is_some())
                    .map(|p| p.spec.id.clone());
                if h.keyboard_panel.is_none() {
                    self.send("3 dismiss-panel");
                }
            }
            let selected = h.keyboard_panel.as_ref();
            for h in &mut h.panels {
                h.peek.set_label(if state.peeking {
                    "Restore windows"
                } else {
                    "Peek at desktop"
                });
                let focus = selected == Some(&h.spec.id);
                if h.listening.replace(focus) != focus {
                    eprintln!(
                        "GTK panel keyboard mode {} for output {id}",
                        if focus { "on" } else { "off" }
                    );
                    h.panel.set_keyboard_mode(if focus {
                        KeyboardMode::Exclusive
                    } else {
                        KeyboardMode::None
                    });
                    h.panel.queue_draw(); // commit updated layer interactivity even on a static desktop
                    if focus {
                        h.panel.set_focus_visible(true);
                        if let Some(first) = &h.first {
                            first.grab_focus();
                        }
                    }
                }
                if h.space_rows != state.spaces
                    || h.spaces.active_id().and_then(|s| s.parse::<u8>().ok()) != Some(state.ws)
                {
                    h.space_rows.clone_from(&state.spaces);
                    h.spaces.remove_all();
                    let box_ = gtk::Box::new(gtk::Orientation::Vertical, 2);
                    let mut changes = 0;
                    for n in 1..=9 {
                        let (label, op) = if let Some((_, name, empty)) =
                            state.spaces.iter().find(|r| r.0 == n)
                        {
                            let title = if h.numbers_only || name == &n.to_string() {
                                format!("Workspace {n}")
                            } else {
                                format!("{n}: {name}")
                            };
                            h.spaces.append(Some(&n.to_string()), &title);
                            if !*empty || state.ws == n {
                                continue;
                            }
                            (format!("Remove empty {title}"), "remove")
                        } else {
                            (format!("Create workspace {n}"), "add")
                        };
                        let b = gtk::Button::with_label(&label);
                        let weak = Rc::downgrade(self);
                        b.connect_clicked(move |_| {
                            if let Some(s) = weak.upgrade() {
                                s.send(&format!("3 space {op} {n}"));
                            }
                        });
                        box_.append(&b);
                        changes += 1;
                    }
                    if changes == 0 {
                        box_.append(&gtk::Label::new(Some("All workspaces are in use")));
                    }
                    let pop = gtk::Popover::new();
                    pop.set_child(Some(&box_));
                    h.space_admin.set_popover(Some(&pop));
                    h.spaces.set_active_id(Some(&state.ws.to_string()));
                }
                h.title
                    .set_text(state.titles.get(&id).map_or("", String::as_str));
            }
        }
        heads.retain(|id, _| live.contains(id));
        let home = heads.keys().min().and_then(|id| heads.get(id));
        let current = self.desktop.widget.parent().and_downcast::<gtk::Overlay>();
        if current.as_ref() != home.map(|h| &h.backdrop) {
            if let Some(old) = current {
                old.remove_overlay(&self.desktop.widget);
            }
            if let Some(head) = home {
                head.backdrop.add_overlay(&self.desktop.widget);
                if let Some(out) = head.mon.connector() {
                    self.desktop.set_output(out.to_string());
                }
            }
        }

        let mut popup = self.popup.borrow_mut();
        if popup
            .as_ref()
            .is_some_and(|(id, _)| *id != state.open || !live.contains(id) || tasks_changed)
        {
            if let Some((_, w)) = popup.take() {
                w.destroy();
            }
        }
        if popup.is_none() {
            if let Some(h) = heads.get(&state.open) {
                *popup = Some((
                    state.open,
                    if let Some(rows) = &state.overview {
                        chooser::overview(self, &h.mon, rows)
                    } else {
                        chooser::chooser(
                            self,
                            &h.mon,
                            state.open,
                            &state.tasks,
                            state.switch,
                            state.backward,
                        )
                    },
                ));
            }
        }
        drop(heads);
        self.network();
        self.clock();
    }
}
struct SocketPath(PathBuf);
impl Drop for SocketPath {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.0);
    }
}
fn main() -> Result<(), Box<dyn std::error::Error>> {
    let args: Vec<_> = std::env::args_os().skip(1).collect();
    if args.len() == 1 && args[0] == "--status-watcher" {
        tray::run_watcher()?;
        return Ok(());
    }
    let cfg = match args.as_slice() {
        [] => Config::load(None)?,
        [flag, path] if flag == "--config" => Config::read(Path::new(path))?,
        _ => return Err("usage: aurora-gtk-shell [--config PATH]".into()),
    };
    gtk::init()?;
    if !gtk4_layer_shell::is_supported() {
        return Err("Wayland layer shell required".into());
    }
    let chrome = aurora_ui::Chrome::install().ok_or("no GTK display")?;
    chrome.configure(&cfg.shell);
    let name = std::env::var("WAYLAND_DISPLAY")?;
    if name.contains('/') {
        return Err("expected session display basename".into());
    }
    let dir = PathBuf::from(std::env::var_os("XDG_RUNTIME_DIR").ok_or("no runtime directory")?);
    let path = dir.join(format!("{name}.shell.{}", std::process::id()));
    let ctl = UnixDatagram::bind(&path)?;
    let _guard = SocketPath(path);
    ctl.connect(dir.join(format!("aurora-control-{name}")))?;
    ctl.set_nonblocking(true)?;
    let monitors = gdk::Display::default().ok_or("no display")?.monitors();
    let (artwork, images) = aurora_shell_common::wallpaper::Loader::start(|| {})?;
    artwork.select(&cfg.shell.wallpaper);
    let css = gtk::CssProvider::new();
    set_colors(&css, &cfg.shell);
    gtk::style_context_add_provider_for_display(
        &gdk::Display::default().unwrap(),
        &css,
        gtk::STYLE_PROVIDER_PRIORITY_APPLICATION,
    );
    let shell = Rc::new(Shell {
        ctl,
        desktop: desktop::Desktop::new(&cfg.shell),
        panel_settings: RefCell::new(cfg.shell.clone()),
        config: cfg,
        monitors: monitors.clone(),
        state: Default::default(),
        heads: Default::default(),
        popup: Default::default(),
        recent: Default::default(),
        wallpaper: Default::default(),
        artwork,
        colors: css,
        network: gio::NetworkMonitor::default(),
        service_status: Default::default(),
        trash_status: Default::default(),
    });
    if std::env::var("AURORA_SNI_SESSION").as_deref() == Ok("1") {
        tray::session();
    }
    let weak = Rc::downgrade(&shell);
    let live_layout = args.is_empty();
    let peer = Rc::downgrade(&shell);
    glib::spawn_future_local(async move {
        while let Ok((key, image)) = images.recv().await {
            let Some(s) = peer.upgrade() else {
                break;
            };
            if s.panel_settings.borrow().wallpaper == key {
                s.set_wallpaper(image.map(|i| gdk::Texture::for_pixbuf(&i.pixbuf())));
            }
        }
    });
    let _profile = aurora_ui::watch_profile(move |profile| {
        let Some(c) = profile else { return };
        if let Some(s) = weak.upgrade().filter(|_| live_layout) {
            chrome.configure(&c.shell);
            s.update_layout(c.shell);
        }
    });
    let s = shell.clone();
    let net = Rc::downgrade(&shell);
    shell.network.connect_network_changed(move |_, _| {
        if let Some(s) = net.upgrade() {
            s.network()
        }
    });
    // GDK may announce a monitor before receiving its wl_output name. Subscribe
    // to that property on each new object, not just list membership changes.
    let watch = move |model: &gio::ListModel, start: u32, count: u32| {
        for i in start..start + count {
            if let Some(mon) = model.item(i).and_downcast::<gdk::Monitor>() {
                let weak = Rc::downgrade(&s);
                mon.connect_notify_local(Some("connector"), move |_, _| {
                    let weak = weak.clone();
                    glib::idle_add_local_once(move || {
                        if let Some(s) = weak.upgrade() {
                            s.sync(false)
                        }
                    });
                });
            }
        }
    };
    watch(&monitors, 0, monitors.n_items());
    let weak = Rc::downgrade(&shell);
    monitors.connect_items_changed(move |m, pos, _, added| {
        watch(m, pos, added);
        let weak = weak.clone();
        glib::idle_add_local_once(move || {
            if let Some(s) = weak.upgrade() {
                s.sync(false)
            }
        });
    });
    let s = shell.clone();
    glib::timeout_add_seconds_local(60, move || {
        s.clock();
        glib::ControlFlow::Continue
    });
    let _status = aurora_shell_common::status::start().map(|(guard, mut feed)| {
        let weak = Rc::downgrade(&shell);
        glib::source::unix_fd_add_local(
            feed.socket().as_raw_fd(),
            glib::IOCondition::IN | glib::IOCondition::HUP,
            move |_, _| {
                let Some(s) = weak.upgrade() else {
                    return glib::ControlFlow::Break;
                };
                match feed.receive() {
                    Ok(Some(text)) => {
                        s.service_status.replace(text);
                        s.network();
                    }
                    Ok(None) => (),
                    Err(_) => {
                        s.service_status.take();
                        s.network();
                        return glib::ControlFlow::Break;
                    }
                }
                glib::ControlFlow::Continue
            },
        );
        guard
    });
    let main = glib::MainLoop::new(None, false);
    for sig in [2, 15] {
        let q = main.clone();
        glib::unix_signal_add_local_once(sig, move || q.quit());
    }
    let s = shell.clone();
    let q = main.clone();
    glib::source::unix_fd_add_local(shell.ctl.as_raw_fd(), glib::IOCondition::IN, move |_, _| {
        let mut buf = [0u8; 16385];
        match s.ctl.recv(&mut buf) {
            Ok(n) if n < buf.len() => {
                if let Some(st) = std::str::from_utf8(&buf[..n]).ok().and_then(State::parse) {
                    let old = s.state.replace(st);
                    let changed = {
                        let st = s.state.borrow();
                        old.overview != st.overview
                            || old.switch != st.switch
                            || st.switch && old.tasks != st.tasks
                    };
                    s.sync(changed);
                }
            }
            Err(e) if e.kind() != std::io::ErrorKind::WouldBlock => {
                q.quit();
                return glib::ControlFlow::Break;
            }
            _ => (),
        }
        glib::ControlFlow::Continue
    });
    shell.ctl.send(b"3 hello")?;
    main.run();
    Ok(())
}
