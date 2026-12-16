//! No payload logging, rich markup, image data, file icons, or on-disk notification history.
use aurora_core::config::Notifications;
use gtk::{gio, glib, prelude::*};
use gtk4_layer_shell::{Edge, KeyboardMode, Layer, LayerShell};
use std::{
    cell::{Cell, RefCell},
    collections::{HashMap, HashSet, VecDeque},
    rc::Rc,
    time::Duration,
};
const NAME: &str = "org.freedesktop.Notifications";
const PATH: &str = "/org/freedesktop/Notifications";
type Notify = (
    String,
    u32,
    String,
    String,
    String,
    Vec<String>,
    HashMap<String, glib::Variant>,
    i32,
);
fn clean(s: &str, n: usize) -> String {
    s.chars()
        .take(n)
        .filter(|c| {
            *c == '\n'
                || !c.is_control() && !matches!(*c,'\u{202a}'..='\u{202e}'|'\u{2066}'..='\u{2069}')
        })
        .collect()
}
#[derive(Clone)]
struct Item {
    id: u32,
    serial: u64,
    sender: String,
    app: String,
    icon: String,
    title: String,
    body: String,
    actions: Vec<(String, String)>,
    critical: bool,
    transient: bool,
    live: bool,
    time: String,
}
struct Center {
    bus: gio::DBusConnection,
    items: RefCell<VecDeque<Item>>,
    timers: RefCell<HashMap<u32, glib::SourceId>>,
    next: Cell<u32>,
    serial: Cell<u64>,
    dnd: Cell<bool>,
    muted: RefCell<HashSet<String>>,
    expiry: Cell<u32>,
    limit: Cell<usize>,
    panel: RefCell<Option<(gtk::Window, gtk::Box)>>,
    toast: RefCell<Option<(u32, gtk::Window, glib::SourceId)>>,
}
impl Center {
    fn emit(&self, sender: &str, signal: &str, args: glib::Variant) {
        let _ = self
            .bus
            .emit_signal(Some(sender), PATH, NAME, signal, Some(&args));
    }
    fn hide_toast(&self) {
        if let Some((_, w, id)) = self.toast.take() {
            id.remove();
            w.destroy();
        }
    }
    fn dismiss(self: &Rc<Self>, id: u32, reason: u32, forget: bool) {
        if self
            .toast
            .borrow()
            .as_ref()
            .is_some_and(|(n, _, _)| *n == id)
        {
            self.hide_toast()
        }
        if let Some(t) = self.timers.borrow_mut().remove(&id) {
            t.remove()
        }
        let mut items = self.items.borrow_mut();
        if let Some(pos) = items.iter().position(|e| e.id == id) {
            let e = &mut items[pos];
            if e.live {
                self.emit(&e.sender, "NotificationClosed", (id, reason).to_variant())
            }
            e.live = false;
            e.actions.clear();
            if forget || e.transient {
                items.remove(pos);
            }
        }
        drop(items);
        self.refresh()
    }
    fn trim(self: &Rc<Self>) {
        loop {
            let first = {
                let items = self.items.borrow();
                if items.len() <= self.limit.get() {
                    break;
                }
                items[0].id
            };
            self.dismiss(first, 4, true)
        }
    }
    fn configure(self: &Rc<Self>, p: Notifications) {
        self.dnd.set(p.do_not_disturb);
        self.expiry.set(p.normal_expiry_ms);
        self.limit.set(p.history_limit.into());
        self.muted.replace(p.muted_apps.into_iter().collect());
        if self.dnd.get()
            || self.toast.borrow().as_ref().is_some_and(|(id, _, _)| {
                self.items
                    .borrow()
                    .iter()
                    .any(|e| e.id == *id && self.muted.borrow().contains(&e.app))
            })
        {
            self.hide_toast()
        }
        self.trim();
        self.refresh()
    }
    fn notify(self: &Rc<Self>, sender: &str, n: Notify) -> Option<u32> {
        let (app, replace, icon, title, body, actions, hints, delay) = n;
        if actions.len() > 16 || actions.len() % 2 != 0 || delay < -1 {
            return None;
        }
        let mut items = self.items.borrow_mut();
        let position = items
            .iter()
            .position(|e| e.id == replace && e.live && e.sender == sender);
        let id = if let Some(i) = position {
            items.remove(i);
            if let Some(t) = self.timers.borrow_mut().remove(&replace) {
                t.remove()
            }
            replace
        } else {
            loop {
                let n = self.next.get();
                self.next.set(n.wrapping_add(1).max(1));
                if !items.iter().any(|e| e.id == n) {
                    break n;
                }
            }
        };
        let app = clean(&app, 96);
        let serial = self.serial.get().wrapping_add(1);
        self.serial.set(serial);
        let e = Item {
            id,
            serial,
            sender: sender.into(),
            app: if app.is_empty() {
                "Application".into()
            } else {
                app
            },
            icon: if !icon.is_empty()
                && icon.len() <= 96
                && icon
                    .bytes()
                    .all(|c| c.is_ascii_alphanumeric() || b"_.-".contains(&c))
            {
                icon
            } else {
                "dialog-information".into()
            },
            title: clean(&title, 256),
            body: clean(&body, 2048),
            actions: actions
                .chunks_exact(2)
                .map(|a| (a[0].clone(), clean(&a[1], 48)))
                .collect(),
            critical: hints.get("urgency").and_then(|v| v.get::<u8>()) == Some(2),
            transient: hints.get("transient").and_then(|v| v.get::<bool>()) == Some(true),
            live: true,
            time: glib::DateTime::now_local()
                .ok()
                .and_then(|v| v.format("%H:%M").ok())
                .map(|s| s.to_string())
                .unwrap_or_default(),
        };
        items.push_back(e.clone());
        drop(items);
        let visible = !self.dnd.get() && !self.muted.borrow().contains(&e.app);
        if !visible
            && self
                .toast
                .borrow()
                .as_ref()
                .is_some_and(|(n, _, _)| *n == id)
        {
            self.hide_toast()
        }
        self.trim();
        let ms = if delay < 0 {
            if e.critical {
                0
            } else {
                self.expiry.get()
            }
        } else {
            delay as u32
        };
        if ms > 0 {
            let weak = Rc::downgrade(self);
            let timer = glib::timeout_add_local_once(Duration::from_millis(ms.into()), move || {
                if let Some(c) = weak.upgrade() {
                    c.timers.borrow_mut().remove(&id);
                    c.dismiss(id, 1, false)
                }
            });
            self.timers.borrow_mut().insert(id, timer);
        }
        self.refresh();
        if visible {
            // Replacements change the content, not the Wayland role. In a burst
            // the previous initial configure may still be in flight.
            let w = if let Some((_, window, timer)) = self.toast.take() {
                timer.remove();
                window
            } else {
                Self::window(false)
            };
            if let Some(connector) = hints
                .get("x-aurora-output")
                .and_then(|v| v.get::<String>())
                .filter(|n| aurora_core::output::valid_name(n))
            {
                if let Some(m) = gtk::prelude::WidgetExt::display(&w)
                    .monitors()
                    .iter::<gtk::gdk::Monitor>()
                    .flatten()
                    .find(|m| m.connector().as_deref() == Some(connector.as_str()))
                {
                    w.set_monitor(Some(&m));
                }
            } else {
                w.set_monitor(None::<&gtk::gdk::Monitor>);
            }
            w.set_child(Some(&self.card(&e)));
            w.present();
            let weak = Rc::downgrade(self);
            let t = glib::timeout_add_local_once(
                Duration::from_millis(if e.critical {
                    10000
                } else {
                    self.expiry.get().into()
                }),
                move || {
                    if let Some(c) = weak.upgrade() {
                        if let Some((_, w, _)) = c.toast.take() {
                            w.destroy()
                        }
                    }
                },
            );
            self.toast.replace(Some((id, w, t)));
        }
        Some(id)
    }
    fn window(panel: bool) -> gtk::Window {
        let w = gtk::Window::builder()
            .title(if panel {
                "Notification center"
            } else {
                "Aurora notification"
            })
            .default_width(300)
            .default_height(if panel { 280 } else { -1 })
            .build();
        w.add_css_class("aurora-chrome");
        w.init_layer_shell();
        w.set_namespace(Some(if panel {
            "aurora-notification-center"
        } else {
            "aurora-toast"
        }));
        w.set_layer(Layer::Overlay);
        w.set_keyboard_mode(if panel {
            KeyboardMode::OnDemand
        } else {
            KeyboardMode::None
        });
        for (edge, margin) in [(Edge::Top, 40), (Edge::Right, 8)] {
            w.set_anchor(edge, true);
            LayerShell::set_margin(&w, edge, margin)
        }
        w
    }
    fn card(self: &Rc<Self>, e: &Item) -> gtk::Box {
        let b = gtk::Box::builder()
            .orientation(gtk::Orientation::Vertical)
            .spacing(4)
            .margin_top(8)
            .margin_start(8)
            .margin_end(8)
            .margin_bottom(8)
            .build();
        let row = gtk::Box::new(gtk::Orientation::Horizontal, 8);
        row.append(&gtk::Image::from_icon_name(&e.icon));
        row.append(
            &gtk::Label::builder()
                .label(format!("{}  {}", e.time, e.app))
                .ellipsize(gtk::pango::EllipsizeMode::End)
                .max_width_chars(24)
                .build(),
        );
        let close = gtk::Button::from_icon_name("window-close-symbolic");
        close.update_property(&[gtk::accessible::Property::Label("Dismiss notification")]);
        close.set_tooltip_text(Some("Dismiss notification"));
        let weak = Rc::downgrade(self);
        let (id, serial) = (e.id, e.serial);
        close.connect_clicked(move |_| {
            if let Some(c) = weak.upgrade() {
                if c.items
                    .borrow()
                    .iter()
                    .any(|e| e.id == id && e.serial == serial)
                {
                    c.dismiss(id, 2, true)
                }
            }
        });
        row.append(&close);
        b.append(&row);
        for s in [
            format!("{}{}", if e.critical { "Critical: " } else { "" }, e.title),
            e.body.clone(),
        ] {
            b.append(
                &gtk::Label::builder()
                    .label(s)
                    .xalign(0.)
                    .wrap(true)
                    .max_width_chars(35)
                    .lines(4)
                    .ellipsize(gtk::pango::EllipsizeMode::End)
                    .build(),
            )
        }
        if e.live {
            for (key, title) in &e.actions {
                let button = gtk::Button::with_label(title);
                let weak = Rc::downgrade(self);
                let key = key.clone();
                button.connect_clicked(move |_| {
                    if let Some(c) = weak.upgrade() {
                        let dest = c
                            .items
                            .borrow()
                            .iter()
                            .find(|e| e.id == id && e.serial == serial && e.live)
                            .map(|e| e.sender.clone());
                        if let Some(dest) = dest {
                            c.emit(&dest, "ActionInvoked", (id, &key).to_variant());
                            c.dismiss(id, 2, true)
                        }
                    }
                });
                b.append(&button)
            }
        }
        b
    }
    fn refresh(self: &Rc<Self>) {
        let Some((_, list)) = self.panel.borrow().clone() else {
            return;
        };
        while let Some(ch) = list.first_child() {
            list.remove(&ch)
        }
        if self.items.borrow().is_empty() {
            list.append(&gtk::Label::new(Some("No notifications")));
            return;
        }
        let mut groups: Vec<(String, Vec<Item>)> = vec![];
        for e in self.items.borrow().iter().rev() {
            if let Some((_, g)) = groups.iter_mut().find(|(app, _)| *app == e.app) {
                g.push(e.clone())
            } else {
                groups.push((e.app.clone(), vec![e.clone()]))
            }
        }
        for (app, entries) in groups {
            let mute = gtk::CheckButton::with_label(&format!("Mute {app}"));
            mute.set_active(self.muted.borrow().contains(&app));
            let weak = Rc::downgrade(self);
            mute.connect_toggled(move |w| {
                if let Some(c) = weak.upgrade() {
                    if w.is_active() {
                        if c.muted.borrow().len() >= 128 {
                            w.set_active(false);
                            return;
                        }
                        c.muted.borrow_mut().insert(app.clone());
                        if c.toast.borrow().as_ref().is_some_and(|(id, _, _)| {
                            c.items.borrow().iter().any(|e| e.id == *id && e.app == app)
                        }) {
                            c.hide_toast()
                        }
                    } else {
                        c.muted.borrow_mut().remove(&app);
                    }
                }
            });
            list.append(&mute);
            for e in entries {
                list.append(&self.card(&e))
            }
        }
    }
    fn show(self: &Rc<Self>) {
        self.hide_toast();
        if let Some((w, _)) = self.panel.borrow().as_ref() {
            w.present();
            return;
        }
        let w = Self::window(true);
        let root = gtk::Box::new(gtk::Orientation::Vertical, 6);
        let bar = gtk::Box::new(gtk::Orientation::Horizontal, 4);
        let dnd = gtk::CheckButton::with_label("Do not disturb");
        dnd.set_active(self.dnd.get());
        let weak = Rc::downgrade(self);
        dnd.connect_toggled(move |w| {
            if let Some(c) = weak.upgrade() {
                c.dnd.set(w.is_active());
                if w.is_active() {
                    c.hide_toast()
                }
            }
        });
        bar.append(&dnd);
        let clear = gtk::Button::with_label("Clear all");
        let weak = Rc::downgrade(self);
        clear.connect_clicked(move |_| {
            if let Some(c) = weak.upgrade() {
                let ids = c.items.borrow().iter().map(|e| e.id).collect::<Vec<_>>();
                for id in ids {
                    c.dismiss(id, 2, true)
                }
            }
        });
        bar.append(&clear);
        let done = gtk::Button::with_mnemonic("_Done");
        let win = w.downgrade();
        done.connect_clicked(move |_| {
            if let Some(w) = win.upgrade() {
                w.close()
            }
        });
        bar.append(&done);
        root.append(&bar);
        let list = gtk::Box::new(gtk::Orientation::Vertical, 6);
        root.append(
            &gtk::ScrolledWindow::builder()
                .child(&list)
                .vexpand(true)
                .build(),
        );
        w.set_child(Some(&root));
        self.panel.replace(Some((w.clone(), list)));
        let weak = Rc::downgrade(self);
        w.connect_close_request(move |_| {
            if let Some(c) = weak.upgrade() {
                c.panel.take();
            }
            glib::Propagation::Proceed
        });
        self.refresh();
        w.present();
    }
    fn dispatch(
        self: &Rc<Self>,
        sender: Option<&str>,
        method: &str,
        p: glib::Variant,
        inv: gio::DBusMethodInvocation,
    ) {
        let Some(sender) = sender.filter(|s| s.starts_with(':')) else {
            inv.return_dbus_error(
                "org.freedesktop.DBus.Error.AccessDenied",
                "Session peer required",
            );
            return;
        };
        if p.size() > 65536 {
            inv.return_dbus_error(
                "org.freedesktop.DBus.Error.LimitsExceeded",
                "Message too large",
            );
            return;
        }
        let value = match method {
            "GetServerInformation" => ("Aurora", "Aurora", "0.3-dev", "1.2").to_variant(),
            "GetCapabilities" => (vec!["body", "actions"],).to_variant(),
            "Show" => {
                self.show();
                ().to_variant()
            }
            "CloseNotification" => {
                if let Some((id,)) = p.get::<(u32,)>() {
                    if self
                        .items
                        .borrow()
                        .iter()
                        .any(|e| e.id == id && e.sender == sender)
                    {
                        self.dismiss(id, 3, true)
                    }
                }
                ().to_variant()
            }
            "Notify" => {
                let Some(id) = p.get::<Notify>().and_then(|v| self.notify(sender, v)) else {
                    inv.return_dbus_error(
                        "org.freedesktop.DBus.Error.InvalidArgs",
                        "Invalid notification",
                    );
                    return;
                };
                (id,).to_variant()
            }
            _ => {
                inv.return_dbus_error("org.freedesktop.DBus.Error.UnknownMethod", "Unknown method");
                return;
            }
        };
        inv.return_value(Some(&value))
    }
}
fn main() -> Result<(), Box<dyn std::error::Error>> {
    if std::env::var_os("GSK_RENDERER").is_none() {
        std::env::set_var("GSK_RENDERER", "cairo")
    }
    gtk::init()?;
    glib::set_application_name("Aurora Notifications");
    if !gtk4_layer_shell::is_supported() {
        return Err("Aurora layer-shell display required".into());
    }
    let bus = gio::bus_get_sync(gio::BusType::Session, None::<&gio::Cancellable>)?;
    let c = Rc::new(Center {
        bus: bus.clone(),
        items: RefCell::default(),
        timers: RefCell::default(),
        next: Cell::new(1),
        serial: Cell::default(),
        dnd: Cell::default(),
        muted: RefCell::default(),
        expiry: Cell::new(6000),
        limit: Cell::new(64),
        panel: RefCell::default(),
        toast: RefCell::default(),
    });
    let weak = Rc::downgrade(&c);
    let chrome = aurora_ui::Chrome::install();
    let _prefs = aurora_ui::watch_profile(move |profile| {
        if let (Some(c), Some(p)) = (&chrome, &profile) {
            c.configure(&p.shell)
        }
        if let (Some(c), Some(p)) = (weak.upgrade(), profile) {
            c.configure(p.notifications)
        }
    });
    let info = gio::DBusNodeInfo::for_xml(include_str!("api.xml"))?;
    let mut regs = vec![];
    for iface in info.interfaces() {
        let c = c.clone();
        regs.push(
            bus.register_object(PATH, iface)
                .method_call(move |_, sender, _, _, method, p, inv| {
                    c.dispatch(sender, method, p, inv)
                })
                .build()?,
        );
    }
    let loop_ = glib::MainLoop::new(None, false);
    let stop = loop_.clone();
    let name = gio::bus_own_name_on_connection(
        &bus,
        NAME,
        gio::BusNameOwnerFlags::DO_NOT_QUEUE,
        |_, _| {},
        move |_, _| stop.quit(),
    );
    loop_.run();
    gio::bus_unown_name(name);
    for reg in regs {
        bus.unregister_object(reg)?
    }
    Ok(())
}
