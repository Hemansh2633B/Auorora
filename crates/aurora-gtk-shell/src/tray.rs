//! Session-scoped StatusNotifier registry and on-demand host UI.
use gtk::{gio, glib, prelude::*};
use std::{cell::RefCell, rc::Rc};
const WATCH: &str = "org.kde.StatusNotifierWatcher";
const PATH: &str = "/StatusNotifierWatcher";
const BUS: &str = "org.freedesktop.DBus";
fn endpoint(item: &str) -> Option<(&str, &str)> {
    if item.len() > 512 {
        return None;
    }
    let (service, path) = item
        .find('/')
        .map_or((item, "/StatusNotifierItem"), |idx| item.split_at(idx));
    (gio::dbus_is_name(service) && glib::Variant::is_object_path(path)).then_some((service, path))
}
async fn owner(bus: &gio::DBusConnection, name: &str) -> Option<String> {
    bus.call_future(
        Some(BUS),
        "/org/freedesktop/DBus",
        BUS,
        "GetNameOwner",
        Some(&(name,).to_variant()),
        None,
        gio::DBusCallFlags::NO_AUTO_START,
        1000,
    )
    .await
    .ok()?
    .get::<(String,)>()
    .map(|v| v.0)
}
mod item;
async fn registered(bus: &gio::DBusConnection, watcher: &str) -> Option<Vec<String>> {
    let reply = bus
        .call_future(
            Some(watcher),
            PATH,
            "org.freedesktop.DBus.Properties",
            "Get",
            Some(&(WATCH, "RegisteredStatusNotifierItems").to_variant()),
            None,
            gio::DBusCallFlags::NO_AUTO_START,
            1200,
        )
        .await
        .ok()?;
    if reply.size() > 32768 {
        return None;
    }
    let (items,) = reply.get::<(glib::Variant,)>()?;
    items.get::<Vec<String>>()
}
#[derive(Default)]
struct Live {
    task: RefCell<Option<glib::JoinHandle<()>>>,
    queued: RefCell<Option<glib::SourceId>>,
    signals: RefCell<Vec<(gio::DBusConnection, gio::SignalSubscriptionId)>>,
}
impl Live {
    fn clear(&self) {
        if let Some(t) = self.task.take() {
            t.abort();
        }
        if let Some(s) = self.queued.take() {
            s.remove();
        }
        for (b, id) in self.signals.take() {
            b.signal_unsubscribe(id);
        }
    }
    fn listen(
        self: &Rc<Self>,
        body: &gtk::Box,
        bus: &gio::DBusConnection,
        sender: &str,
        path: &str,
        iface: &str,
        arg0: Option<&str>,
    ) {
        let weak = Rc::downgrade(self);
        let body = body.downgrade();
        let id = bus.signal_subscribe(
            Some(sender),
            Some(iface),
            None,
            Some(path),
            arg0,
            gio::DBusSignalFlags::NONE,
            move |_, _, _, _, _, _| {
                let (Some(live), Some(body)) = (weak.upgrade(), body.upgrade()) else {
                    return;
                };
                if live.queued.borrow().is_some() {
                    return;
                }
                let weak = weak.clone();
                let source = glib::timeout_add_local_once(
                    std::time::Duration::from_millis(180),
                    move || {
                        if let Some(l) = weak.upgrade() {
                            l.queued.take();
                            l.refresh(&body);
                        }
                    },
                );
                live.queued.replace(Some(source));
            },
        );
        self.signals.borrow_mut().push((bus.clone(), id));
    }
    fn refresh(self: &Rc<Self>, body: &gtk::Box) {
        self.clear();
        while let Some(c) = body.first_child() {
            body.remove(&c);
        }
        let (live, body) = (self.clone(), body.clone());
        self.task.replace(Some(glib::spawn_future_local(async move {
            if !matches!(
                glib::future_with_timeout(
                    std::time::Duration::from_secs(6),
                    populate(&body, &live)
                )
                .await,
                Ok(Some(()))
            ) {
                body.append(&gtk::Label::new(Some(
                    "Status notifier provider unavailable",
                )));
            }
        })));
    }
}
async fn populate(body: &gtk::Box, live: &Rc<Live>) -> Option<()> {
    let bus = gio::bus_get_future(gio::BusType::Session).await.ok()?;
    live.listen(body, &bus, BUS, "/org/freedesktop/DBus", BUS, Some(WATCH));
    let watcher = owner(&bus, WATCH).await?;
    live.listen(body, &bus, &watcher, PATH, WATCH, None);
    for item in registered(&bus, &watcher).await?.into_iter().take(32) {
        let Some((service, path)) = endpoint(&item) else {
            continue;
        };
        let Some(peer) = owner(&bus, service).await else {
            continue;
        };
        live.listen(body, &bus, &peer, path, "org.kde.StatusNotifierItem", None);
        live.listen(
            body,
            &bus,
            &peer,
            path,
            "org.freedesktop.DBus.Properties",
            Some("org.kde.StatusNotifierItem"),
        );
        let p = Rc::new(item::Peer {
            busy: Default::default(),
            bus: bus.clone(),
            watcher: watcher.clone(),
            service: service.to_owned(),
            path: path.to_owned(),
            peer,
            registration: item,
        });
        if let Some(row) = p.row().await {
            body.append(&row);
        }
    }
    if body.first_child().is_none() {
        body.append(&gtk::Label::new(Some("No registered status items")))
    }
    Some(())
}
pub fn button() -> gtk::MenuButton {
    let b = gtk::MenuButton::builder().label("System tray").build();
    let pop = gtk::Popover::new();
    let live = Rc::new(Live::default());
    let opened = live.clone();
    pop.connect_map(move |p| {
        let body = gtk::Box::new(gtk::Orientation::Vertical, 3);
        p.set_child(Some(&body));
        opened.refresh(&body);
    });
    pop.connect_unmap(move |_| live.clear());
    b.set_popover(Some(&pop));
    b
}
mod watcher;
pub(super) fn run_watcher() -> Result<(), glib::Error> {
    let bus = gio::bus_get_sync(gio::BusType::Session, None::<&gio::Cancellable>)?;
    watcher::install(&bus)?;
    glib::MainLoop::new(None, false).run();
    Ok(())
}
/// Start once, not per panel or output. Nested sessions sharing the host bus
/// must not install a watcher or advertise themselves as the host's tray.
pub(super) fn session() {
    glib::spawn_future_local(async {
        let Ok(bus) = gio::bus_get_future(gio::BusType::Session).await else {
            return;
        };
        if watcher::install(&bus).is_err() {
            return;
        }
        let name = format!("org.kde.StatusNotifierHost-{}", std::process::id());
        let watch = Rc::new(RefCell::new(None));
        let live = watch.clone();
        gio::bus_own_name_on_connection(
            &bus,
            &name,
            gio::BusNameOwnerFlags::DO_NOT_QUEUE,
            move |bus, host| {
                let host = host.to_owned();
                let id = gio::bus_watch_name_on_connection(
                    &bus,
                    WATCH,
                    gio::BusNameWatcherFlags::NONE,
                    move |bus, _, peer| {
                        let (peer, host) = (peer.to_owned(), host.clone());
                        glib::spawn_future_local(async move {
                            let _ = bus
                                .call_future(
                                    Some(&peer),
                                    PATH,
                                    WATCH,
                                    "RegisterStatusNotifierHost",
                                    Some(&(host,).to_variant()),
                                    None,
                                    gio::DBusCallFlags::NO_AUTO_START,
                                    1200,
                                )
                                .await;
                        });
                    },
                    |_, _| {},
                );
                live.replace(Some(id));
            },
            move |_, _| {
                if let Some(id) = watch.take() {
                    gio::bus_unwatch_name(id);
                }
            },
        );
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn endpoints_are_data_not_commands() {
        assert_eq!(endpoint(":1.13/Tray"), Some((":1.13", "/Tray")));
        assert_eq!(
            endpoint("org.example.Tray"),
            Some(("org.example.Tray", "/StatusNotifierItem"))
        );
        for bad in [
            "/x",
            "org.example.App/../x",
            "not a service",
            "org.example.Bad/bad name",
        ] {
            assert_eq!(endpoint(bad), None);
        }
    }
    #[test]
    #[ignore = "independent session bus item, menu provider and Xvfb required"]
    fn host_ui() {
        fn wait<T>(mut read: impl FnMut() -> Option<T>) -> T {
            let end = std::time::Instant::now() + std::time::Duration::from_secs(4);
            loop {
                while glib::MainContext::default().iteration(false) {}
                if let Some(value) = read() {
                    return value;
                }
                assert!(
                    std::time::Instant::now() < end,
                    "tray widget did not converge"
                );
                std::thread::sleep(std::time::Duration::from_millis(8));
            }
        }
        gtk::init().unwrap();
        let w = gtk::Window::new();
        let tray = button();
        w.set_child(Some(&tray));
        w.present();
        tray.popup();
        let popup = tray.popover().unwrap();
        let item = |expected: &str| {
            let row = popup.child()?.first_child()?;
            let b = row.first_child()?.downcast::<gtk::Button>().ok()?;
            let text = b.child()?.last_child()?.downcast::<gtk::Label>().ok()?;
            (text.text() == expected).then_some((row, b))
        };
        let (_, activate) = wait(|| item("Fixture"));
        assert!(activate.has_css_class("suggested-action"));
        activate.emit_clicked();
        let (row, _) = wait(|| item("Updated"));
        let menu = row
            .last_child()
            .unwrap()
            .downcast::<gtk::MenuButton>()
            .unwrap();
        menu.popup();
        let pop = menu.popover().unwrap();
        let action = wait(|| pop.child()?.first_child()?.downcast::<gtk::Button>().ok());
        assert_eq!(action.label().as_deref(), Some("Fixture action"));
        action.emit_clicked();
        // Await delivery by querying a public property that changes only on Event.
        wait(|| item("Completed"));
        w.close();
    }
}
