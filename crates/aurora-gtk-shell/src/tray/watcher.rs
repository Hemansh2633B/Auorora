//! Session-scoped SNI registry. No replacement of an existing watcher. The
//! registered public name/path is display data; its unique owner is authority.
use super::{gio, glib, owner, BUS, PATH, WATCH};
use gtk::prelude::*;
use std::{
    cell::{Cell, RefCell},
    collections::BTreeMap,
    rc::Rc,
};
const HOST: &str = "IsStatusNotifierHostRegistered";
const ITEMS: &str = "RegisteredStatusNotifierItems";
#[derive(Default)]
struct Registry {
    items: BTreeMap<String, String>,
    hosts: BTreeMap<String, String>,
}
impl Registry {
    fn property(&self, key: &str) -> glib::Variant {
        match key {
            ITEMS => self.items.keys().collect::<Vec<_>>().to_variant(),
            HOST => (!self.hosts.is_empty()).to_variant(),
            _ => 0i32.to_variant(),
        }
    }
    fn changed(&self, bus: &gio::DBusConnection, host: bool, added: bool, key: &str) {
        let signal = match (host, added) {
            (false, true) => "StatusNotifierItemRegistered",
            (false, false) => "StatusNotifierItemUnregistered",
            (true, true) => "StatusNotifierHostRegistered",
            (true, false) => "StatusNotifierHostUnregistered",
        };
        let args = (!host).then(|| (key,).to_variant());
        let _ = bus.emit_signal(None, PATH, WATCH, signal, args.as_ref());
        let prop = if host { HOST } else { ITEMS };
        let dict = glib::VariantDict::new(None);
        dict.insert_value(prop, &self.property(prop));
        let _ = bus.emit_signal(
            None,
            PATH,
            "org.freedesktop.DBus.Properties",
            "PropertiesChanged",
            Some(&glib::Variant::tuple_from_iter([
                WATCH.to_variant(),
                dict.end(),
                Vec::<String>::new().to_variant(),
            ])),
        );
    }
    fn lost(&mut self, bus: &gio::DBusConnection, name: &str, old: &str) {
        for host in [false, true] {
            let map = if host {
                &mut self.hosts
            } else {
                &mut self.items
            };
            let lost = map
                .iter()
                .filter(|(k, v)| {
                    v.as_str() == old && (name == old || k.split('/').next() == Some(name))
                })
                .map(|(k, _)| k.clone())
                .collect::<Vec<_>>();
            for k in &lost {
                map.remove(k);
            }
            for k in lost {
                self.changed(bus, host, false, &k);
            }
        }
    }
}
fn identity(service: &str, sender: &str, host: bool) -> Option<(String, String)> {
    if service.len() > 512 {
        return None;
    }
    if service.starts_with('/') && !host && glib::Variant::is_object_path(service) {
        return Some((sender.into(), format!("{sender}{service}")));
    }
    if !gio::dbus_is_name(service) {
        return None;
    }
    Some((
        service.into(),
        if host {
            service.into()
        } else {
            format!("{service}/StatusNotifierItem")
        },
    ))
}
/// Install for the lifetime of the session connection. Queue without replacement
/// so an already-running system watcher remains in charge until its owner exits.
pub(super) fn install(bus: &gio::DBusConnection) -> Result<(), glib::Error> {
    let state = Rc::new(RefCell::new(Registry::default()));
    let epoch = Rc::new(Cell::new(0u64));
    let active = Rc::new(Cell::new(false));
    let pending = Rc::new(Cell::new(0u8));
    let props = state.clone();
    let reg = state.clone();
    let valid = active.clone();
    let generation = epoch.clone();
    let xml = gio::DBusNodeInfo::for_xml(include_str!("watcher.xml"))?;
    bus.register_object(PATH, &xml.interfaces()[0])
        .property(move |_, _, _, _, key| props.borrow().property(key))
        .method_call(move |bus, sender, _, _, method, params, inv| {
            let host = method == "RegisterStatusNotifierHost";
            let Some((sender, service)) = sender.zip(params.get::<(String,)>().map(|v| v.0)) else {
                inv.return_dbus_error(
                    "org.freedesktop.DBus.Error.InvalidArgs",
                    "Invalid registration",
                );
                return;
            };
            let Some((name, key)) = identity(&service, sender, host) else {
                inv.return_dbus_error(
                    "org.freedesktop.DBus.Error.InvalidArgs",
                    "Invalid registration",
                );
                return;
            };
            if !valid.get() || pending.get() >= 32 {
                inv.return_dbus_error(
                    "org.freedesktop.DBus.Error.LimitsExceeded",
                    "Watcher unavailable or busy",
                );
                return;
            }
            pending.set(pending.get() + 1);
            let pending = pending.clone();
            let reg = reg.clone();
            let generation = generation.clone();
            let seen = generation.get();
            let sender = sender.to_owned();
            glib::spawn_future_local(async move {
                let actual = owner(&bus, &name).await;
                pending.set(pending.get() - 1);
                if actual.as_ref() != Some(&sender) || generation.get() != seen {
                    inv.return_dbus_error(
                        "org.freedesktop.DBus.Error.AccessDenied",
                        "Caller does not own registration",
                    );
                    return;
                }
                let mut r = reg.borrow_mut();
                let map = if host { &mut r.hosts } else { &mut r.items };
                if map.get(&key) == Some(&sender) {
                    inv.return_value(None);
                    return;
                }
                if map.len() >= 128 || map.values().filter(|o| **o == sender).count() >= 16 {
                    inv.return_dbus_error(
                        "org.freedesktop.DBus.Error.LimitsExceeded",
                        "Registration limit reached",
                    );
                    return;
                }
                map.insert(key.clone(), sender);
                r.changed(&bus, host, true, &key);
                inv.return_value(None);
            });
        })
        .build()?;
    let registry = state.clone();
    bus.signal_subscribe(
        Some(BUS),
        Some(BUS),
        Some("NameOwnerChanged"),
        Some("/org/freedesktop/DBus"),
        None,
        gio::DBusSignalFlags::NONE,
        move |bus, _, _, _, _, p| {
            if let Some((name, old, _)) = p.get::<(String, String, String)>() {
                if !old.is_empty() {
                    registry.borrow_mut().lost(bus, &name, &old);
                }
            }
        },
    );
    let live = active.clone();
    gio::bus_own_name_on_connection(
        bus,
        WATCH,
        gio::BusNameOwnerFlags::NONE,
        move |_, _| live.set(true),
        move |_, _| {
            active.set(false);
            epoch.set(epoch.get().wrapping_add(1));
            *state.borrow_mut() = Registry::default();
        },
    );
    Ok(())
}
