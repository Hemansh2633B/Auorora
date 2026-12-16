//! On-demand host for an existing SNI watcher. No bus name replacement, passive
//! polling, pixel payload decoding or caller-supplied method names.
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
async fn populate(body: &gtk::Box) -> Option<()> {
    let bus = gio::bus_get_future(gio::BusType::Session).await.ok()?;
    let watcher = owner(&bus, WATCH).await?;
    let reply = bus
        .call_future(
            Some(&watcher),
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
    for item in items.get::<Vec<String>>()?.iter().take(16) {
        let Some((service, path)) = endpoint(item) else {
            continue;
        };
        let Some(peer) = owner(&bus, service).await else {
            continue;
        };
        let b = gtk::Button::with_label(service);
        b.set_tooltip_text(Some("Activate registered status item"));
        let (bus, path, watcher, service) = (
            bus.clone(),
            path.to_owned(),
            watcher.clone(),
            service.to_owned(),
        );
        b.connect_clicked(move |b| {
            let (bus, path, peer, watcher, service) = (
                bus.clone(),
                path.clone(),
                peer.clone(),
                watcher.clone(),
                service.clone(),
            );
            let b = b.clone();
            b.set_sensitive(false);
            glib::spawn_future_local(async move {
                if owner(&bus, WATCH).await.as_ref() != Some(&watcher)
                    || owner(&bus, &service).await.as_ref() != Some(&peer)
                {
                    b.set_label("Status item disconnected");
                    return;
                }
                let reply = bus
                    .call_future(
                        Some(&peer),
                        &path,
                        "org.kde.StatusNotifierItem",
                        "Activate",
                        Some(&(0i32, 0i32).to_variant()),
                        None,
                        gio::DBusCallFlags::NO_AUTO_START,
                        1200,
                    )
                    .await;
                if reply.is_err() {
                    b.set_label("Item could not activate");
                } else {
                    b.set_sensitive(true);
                }
            });
        });
        body.append(&b);
    }
    if body.first_child().is_none() {
        body.append(&gtk::Label::new(Some("No registered status items")))
    }
    Some(())
}
pub fn button() -> gtk::MenuButton {
    let b = gtk::MenuButton::builder().label("System tray").build();
    let pop = gtk::Popover::new();
    let task = Rc::new(RefCell::new(None::<glib::JoinHandle<()>>));
    let pending = task.clone();
    pop.connect_map(move |p| {
        let body = gtk::Box::new(gtk::Orientation::Vertical, 3);
        p.set_child(Some(&body));
        pending.replace(Some(glib::spawn_future_local(async move {
            if populate(&body).await.is_none() {
                body.append(&gtk::Label::new(Some(
                    "Status notifier watcher unavailable",
                )));
            }
        })));
    });
    pop.connect_unmap(move |_| {
        if let Some(t) = task.take() {
            t.abort();
        }
    });
    b.set_popover(Some(&pop));
    b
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
