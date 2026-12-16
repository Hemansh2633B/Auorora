//! Read-only Settings1 subscriptions on the caller’s GLib main context.
//! Only accept validated snapshots from the current service owner. No GTK or Wayland dependency.
use aurora_core::config::Config;
use gio::prelude::*;
use std::{cell::RefCell, rc::Rc};
const IFACE: &str = "org.aurora.Settings1";
const PATH: &str = "/org/aurora/Settings1";
struct State {
    signal: Option<(gio::DBusConnection, gio::SignalSubscriptionId)>,
    read: Option<gio::Cancellable>,
}
impl State {
    fn invalidate(&mut self) {
        if let Some(c) = self.read.take() {
            c.cancel()
        }
        if let Some((bus, sub)) = self.signal.take() {
            bus.signal_unsubscribe(sub)
        }
    }
}
#[derive(Clone)]
pub struct Snapshot {
    pub bus: gio::DBusConnection,
    pub owner: String,
    pub revision: String,
    pub text: String,
    pub valid: bool,
}
type Update = Rc<dyn Fn(Option<Snapshot>)>;
fn read(bus: &gio::DBusConnection, owner: &str, state: &Rc<RefCell<State>>, update: &Update) {
    let cancel = gio::Cancellable::new();
    if let Some(old) = state.borrow_mut().read.replace(cancel.clone()) {
        old.cancel()
    }
    let guard = cancel.clone();
    let callback = update.clone();
    let source = bus.clone();
    let sender = owner.to_string();
    bus.call(
        Some(owner),
        PATH,
        IFACE,
        "Read",
        None,
        None,
        gio::DBusCallFlags::NO_AUTO_START,
        4000,
        Some(&cancel),
        move |reply| {
            if !guard.is_cancelled() {
                callback(
                    reply
                        .ok()
                        .and_then(|v| v.get::<(String, String, bool)>())
                        .filter(|(_, s, _)| s.len() <= 65536)
                        .map(|(revision, text, valid)| Snapshot {
                            bus: source,
                            owner: sender,
                            revision,
                            text,
                            valid,
                        }),
                )
            }
        },
    )
}
pub struct ProfileWatch {
    stop: Option<Box<dyn FnOnce()>>,
}
impl Drop for ProfileWatch {
    fn drop(&mut self) {
        if let Some(f) = self.stop.take() {
            f()
        }
    }
}
pub fn watch_profile(update: impl Fn(Option<Config>) + 'static) -> ProfileWatch {
    watch_snapshot(move |s| {
        update(
            s.filter(|v| v.valid)
                .and_then(|v| Config::parse(&v.text).ok()),
        )
    })
}
pub fn watch_snapshot(update: impl Fn(Option<Snapshot>) + 'static) -> ProfileWatch {
    let update: Update = Rc::new(update);
    let state = Rc::new(RefCell::new(State {
        signal: None,
        read: None,
    }));
    let s = state.clone();
    let cb = update.clone();
    let lost = state.clone();
    let watcher = Rc::new(RefCell::new(None));
    let acquired = watcher.clone();
    let task = gio::glib::spawn_future_local(async move {
        let Ok(connection) = gio::bus_get_future(gio::BusType::Session).await else {
            update(None);
            return;
        };
        let id = gio::bus_watch_name_on_connection(
            &connection,
            IFACE,
            gio::BusNameWatcherFlags::AUTO_START,
            move |bus, _, owner| {
                s.borrow_mut().invalidate();
                let subscription = s.clone();
                let changed = cb.clone();
                let sub = bus.signal_subscribe(
                    Some(owner),
                    Some(IFACE),
                    Some("Changed"),
                    Some(PATH),
                    None,
                    gio::DBusSignalFlags::NONE,
                    move |conn, sender, _, _, _, _| read(conn, sender, &subscription, &changed),
                );
                s.borrow_mut().signal = Some((bus.clone(), sub));
                read(&bus, owner, &s, &cb)
            },
            move |_, _| {
                lost.borrow_mut().invalidate();
                update(None)
            },
        );
        acquired.replace(Some(id));
    });
    ProfileWatch {
        stop: Some(Box::new(move || {
            task.abort();
            if let Some(id) = watcher.take() {
                gio::bus_unwatch_name(id)
            }
            state.borrow_mut().invalidate()
        })),
    }
}
