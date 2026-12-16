//! Unprivileged system-bus adapters. No devices, secret agent, or daemon activation.
use gio::{
    glib::{self, variant::ObjectPath, Variant},
    prelude::*,
};
use std::{
    cell::{Cell, RefCell},
    collections::BTreeMap,
    rc::Rc,
    time::Duration,
};
mod bluetooth;
pub mod capabilities;
mod network;
pub mod players;
mod power;
use bluetooth::snapshot as bluetooth;
use network::snapshot as network;
use power::snapshot as power;
mod pairing;
pub use pairing::Prompt;
const PPD: &str = "org.freedesktop.UPower.PowerProfiles";
const PPD_PATH: &str = "/org/freedesktop/UPower/PowerProfiles";
const LOGIN: &str = "org.freedesktop.login1";
const MANAGER: &str = "org.freedesktop.login1.Manager";
const LOGIN_PATH: &str = "/org/freedesktop/login1";
const PROPS: &str = "org.freedesktop.DBus.Properties";
const OM: &str = "org.freedesktop.DBus.ObjectManager";
const NM: &str = "org.freedesktop.NetworkManager";
const NET: &str = "/org/freedesktop/NetworkManager";
const BLUE: &str = "org.bluez";
const UP: &str = "org.freedesktop.UPower";
const POWER_NOT_READY: &str = "UPower has not published its power-source state";
const POWER: &str = "/org/freedesktop/UPower";
#[derive(Clone, Copy)]
pub enum Service {
    Network,
    Bluetooth,
    Profiles,
    KeyboardLight,
    Power,
    Session,
}
impl Service {
    fn name(self) -> &'static str {
        match self {
            Self::Network => NM,
            Self::Bluetooth => BLUE,
            Self::Power | Self::KeyboardLight => UP,
            Self::Profiles => PPD,
            Self::Session => LOGIN,
        }
    }
}
#[derive(Clone)]
pub struct Command {
    pub label: String,
    pub confirmation: Option<String>,
    path: String,
    iface: &'static str,
    method: &'static str,
    params: Option<Variant>,
}
#[derive(Default)]
pub struct View {
    pub keyboard_light: Option<KeyboardLight>,
    pub network_state: Option<u8>,
    pub battery: Option<(u8, bool)>,
    pub lines: Vec<String>,
    pub commands: Vec<Command>,
}
#[derive(Clone, Copy)]
pub struct KeyboardLight {
    max: i32,
    level: i32,
}
impl KeyboardLight {
    pub fn levels(self) -> (i32, i32) {
        (self.max, self.level)
    }
    pub fn set(self, n: i32) -> Option<Command> {
        if !(0..=self.max).contains(&n) || n == self.level {
            return None;
        }
        Some(Command {
            label: "Set keyboard backlight".into(),
            confirmation: None,
            path: power::KBD_PATH.into(),
            iface: power::KBD,
            method: "SetBrightness",
            params: Some((n,).to_variant()),
        })
    }
}
impl View {
    fn label(&mut self, s: impl Into<String>) {
        self.lines.push(s.into())
    }
    fn action(
        &mut self,
        title: impl Into<String>,
        path: &str,
        iface: &'static str,
        method: &'static str,
        params: Option<Variant>,
    ) {
        if self.commands.len() < 256 {
            self.commands.push(Command {
                label: title.into(),
                confirmation: None,
                path: path.to_owned(),
                iface,
                method,
                params,
            })
        }
    }
}
type Props = BTreeMap<String, Variant>;
type Objects = BTreeMap<ObjectPath, BTreeMap<String, Props>>;
fn prop<T: glib::variant::FromVariant>(p: &Props, k: &str) -> Option<T> {
    p.get(k)?.get()
}
fn missing_object(name: &str) -> bool {
    matches!(
        name,
        "org.freedesktop.DBus.Error.UnknownMethod"
            | "org.freedesktop.DBus.Error.UnknownInterface"
            | "org.freedesktop.DBus.Error.UnknownObject"
    )
}
fn clean(s: &str) -> String {
    s.chars().take(96).filter(|c| !c.is_control()).collect()
}
#[derive(Clone)]
struct Endpoint {
    bus: gio::DBusConnection,
    owner: String,
    cancel: gio::Cancellable,
}
impl Endpoint {
    fn call(
        &self,
        path: &str,
        iface: &str,
        method: &str,
        params: Option<&Variant>,
        interactive: bool,
        cb: impl FnOnce(Result<Variant, String>) + 'static,
    ) {
        let mut flags = gio::DBusCallFlags::NO_AUTO_START;
        if interactive {
            flags |= gio::DBusCallFlags::ALLOW_INTERACTIVE_AUTHORIZATION
        }
        let guard = self.cancel.clone();
        self.bus.call(
            Some(&self.owner),
            path,
            iface,
            method,
            params,
            None,
            flags,
            if interactive { 30000 } else { 4000 },
            Some(&self.cancel),
            move |r| {
                if !guard.is_cancelled() {
                    cb(r.map_err(|e| {
                        gio::DBusError::remote_error(&e).map_or_else(
                            || "Service unavailable or timed out".into(),
                            |v| v.to_string(),
                        )
                    })
                    .and_then(|v| {
                        if v.size() <= 1048576 {
                            Ok(v)
                        } else {
                            Err("Service response exceeds limit".into())
                        }
                    }))
                }
            },
        )
    }
}
struct State {
    service: Service,
    endpoint: RefCell<Option<Endpoint>>,
    subscription: RefCell<Option<(gio::DBusConnection, gio::SignalSubscriptionId)>>,
    busy: Cell<bool>,
    dirty: Cell<bool>,
    scheduled: RefCell<Option<glib::SourceId>>,
    generation: Cell<u64>,
    action_pending: Cell<bool>,
    startup_retries: Cell<u8>,
    update: Box<dyn Fn(Result<View, String>, Permit)>,
    inhibitor: RefCell<Option<gio::UnixFDList>>,
    agent: RefCell<Option<Rc<pairing::Agent>>>,
    prompt: Option<Prompt>,
}
#[derive(Clone)]
pub struct Permit {
    state: std::rc::Weak<State>,
    generation: u64,
}
impl Permit {
    pub fn invoke(&self, c: &Command, done: impl FnOnce(Result<(), String>) + 'static) {
        let Some(s) = self.state.upgrade() else {
            return;
        };
        if self.generation != s.generation.get() || s.action_pending.get() {
            done(Err("Device state changed; choose the action again".into()));
            return;
        }
        let Some(ep) = s.endpoint.borrow().clone() else {
            return;
        };
        s.action_pending.set(true);
        let gen = self.generation;
        if c.method == "Inhibit" {
            if s.inhibitor.take().is_some() {
                s.action_pending.set(false);
                done(Ok(()));
                s.schedule();
                return;
            }
            let guard = ep.cancel.clone();
            ep.bus.call_with_unix_fd_list(
                Some(&ep.owner),
                LOGIN_PATH,
                MANAGER,
                "Inhibit",
                Some(
                    &(
                        "idle",
                        "Aurora Settings",
                        "User requested idle inhibition",
                        "block",
                    )
                        .to_variant(),
                ),
                None,
                gio::DBusCallFlags::NO_AUTO_START
                    | gio::DBusCallFlags::ALLOW_INTERACTIVE_AUTHORIZATION,
                10000,
                None::<&gio::UnixFDList>,
                Some(&ep.cancel),
                move |r| {
                    if guard.is_cancelled() {
                        return;
                    }
                    s.action_pending.set(false);
                    // Keep the owning FD list rather than duplicating a raw descriptor.
                    let owned = r.ok().and_then(|(v, fds)| {
                        if v.get::<(glib::variant::Handle,)>()
                            .is_some_and(|(h,)| h.0 == 0)
                        {
                            fds.filter(|l| l.length() == 1)
                        } else {
                            None
                        }
                    });
                    if let Some(fds) = owned {
                        s.inhibitor.replace(Some(fds));
                        done(Ok(()))
                    } else {
                        done(Err("Idle inhibition denied or unavailable".into()))
                    }
                    s.schedule();
                },
            );
            return;
        }
        let pairing = c.method == "Pair";
        if pairing
            && !s
                .agent
                .borrow()
                .as_ref()
                .is_some_and(|a| a.begin(&c.path, c.confirmation.as_deref().unwrap_or("Device")))
        {
            s.action_pending.set(false);
            done(Err("Pairing agent unavailable".into()));
            return;
        }
        ep.call(
            &c.path,
            c.iface,
            c.method,
            c.params.as_ref(),
            true,
            move |r| {
                if pairing {
                    if let Some(a) = s.agent.borrow().as_ref() {
                        a.clear()
                    }
                }
                s.action_pending.set(false);
                let refresh = r.is_ok() || pairing;
                if s.generation.get() == gen {
                    done(r.map(|_| ()))
                }
                if refresh {
                    s.schedule()
                }
            },
        )
    }
}
impl State {
    fn invalidate(&self) {
        self.startup_retries.set(0);
        self.agent.take();
        self.inhibitor.take();
        if let Some(e) = self.endpoint.take() {
            e.cancel.cancel()
        }
        if let Some((b, id)) = self.subscription.take() {
            b.signal_unsubscribe(id)
        }
        if let Some(id) = self.scheduled.take() {
            id.remove()
        }
        self.busy.set(false);
        self.dirty.set(false);
        self.action_pending.set(false);
        self.generation.set(self.generation.get().wrapping_add(1));
    }
    fn publish(self: &Rc<Self>, result: Result<View, String>) {
        self.generation.set(self.generation.get().wrapping_add(1));
        (self.update)(
            result,
            Permit {
                state: Rc::downgrade(self),
                generation: self.generation.get(),
            },
        );
    }
    fn schedule(self: &Rc<Self>) {
        self.schedule_after(Duration::from_millis(180))
    }
    fn schedule_after(self: &Rc<Self>, delay: Duration) {
        self.generation.set(self.generation.get().wrapping_add(1));
        if self.busy.get() {
            self.dirty.set(true);
            return;
        }
        if self.scheduled.borrow().is_some() {
            return;
        }
        let s = self.clone();
        self.scheduled
            .replace(Some(glib::timeout_add_local_once(delay, move || {
                s.scheduled.take();
                s.fetch();
            })));
    }
    fn finish(self: &Rc<Self>, r: Result<View, String>) {
        self.busy.set(false);
        // An owner may acquire its name just before exporting objects. Retry
        // only read-only discovery, bounded per unique owner. Never replay Set.
        if r.as_ref()
            .err()
            .is_some_and(|e| missing_object(e) || e == POWER_NOT_READY)
            && self.startup_retries.get() < 3
        {
            let retries = self.startup_retries.get();
            self.startup_retries.set(retries + 1);
            self.schedule_after(Duration::from_millis(180 << retries));
            return;
        }
        if self.dirty.replace(false) {
            self.schedule()
        } else {
            self.publish(r.map(|mut v| {
                if matches!(self.service, Service::Bluetooth)
                    && !self.agent.borrow().as_ref().is_some_and(|a| a.available())
                {
                    v.commands.retain(|c| c.method != "Pair")
                }
                v
            }))
        }
    }
    fn fetch(self: &Rc<Self>) {
        let Some(ep) = self.endpoint.borrow().clone() else {
            return;
        };
        self.busy.set(true);
        let s = self.clone();
        if matches!(self.service, Service::Session) {
            let mut v = View::default();
            v.action(
                if self.inhibitor.borrow().is_some() {
                    "Release idle sleep inhibitor"
                } else {
                    "Inhibit idle sleep while Settings is open"
                },
                LOGIN_PATH,
                MANAGER,
                "Inhibit",
                None,
            );
            power::session_actions(s, ep, v, 0);
        } else if matches!(self.service, Service::KeyboardLight) {
            power::keyboard(s, ep);
        } else if matches!(self.service, Service::Profiles) {
            ep.call(
                PPD_PATH,
                PROPS,
                "GetAll",
                Some(&(PPD,).to_variant()),
                false,
                move |r| {
                    s.finish(r.and_then(|v| {
                        v.get::<(Props,)>()
                            .map(|(p,)| power::profiles(p))
                            .ok_or("Invalid power profiles".into())
                    }));
                },
            );
        } else if matches!(self.service, Service::Power) {
            let next = ep.clone();
            ep.call(
                POWER,
                PROPS,
                "GetAll",
                Some(&(UP,).to_variant()),
                false,
                move |r| match r
                    .and_then(|v| v.get::<(Props,)>().ok_or("Invalid power response".into()))
                {
                    // Name acquisition can precede property publication. A
                    // successful empty GetAll is not an external-power report.
                    Ok((root,)) if prop::<bool>(&root, "OnBattery").is_none() => {
                        s.finish(Err(POWER_NOT_READY.into()))
                    }
                    Ok((root,)) => next.call(
                        "/org/freedesktop/UPower/devices/DisplayDevice",
                        PROPS,
                        "GetAll",
                        Some(&("org.freedesktop.UPower.Device",).to_variant()),
                        false,
                        move |r| {
                            let battery = r.and_then(|v| {
                                v.get::<(Props,)>()
                                    .map(|(b,)| b)
                                    .ok_or("Invalid battery response".into())
                            });
                            match battery {
                                Ok(b) => s.finish(Ok(power(root, b))),
                                Err(e) if missing_object(&e) => {
                                    s.finish(Ok(power(root, Props::new())))
                                }
                                Err(e) => s.finish(Err(e)),
                            }
                        },
                    ),
                    Err(e) => s.finish(Err(e)),
                },
            );
        } else {
            let net = matches!(self.service, Service::Network);
            ep.call(
                if net { "/org/freedesktop" } else { "/" },
                OM,
                "GetManagedObjects",
                None,
                false,
                move |r| {
                    s.finish(r.and_then(|v| {
                        v.get::<(Objects,)>()
                            .map(|(objects,)| {
                                if net {
                                    network(objects)
                                } else {
                                    bluetooth(objects)
                                }
                            })
                            .ok_or("Invalid inventory".into())
                    }))
                },
            );
        }
    }
}
pub struct Watch(Option<Box<dyn FnOnce()>>);
impl Drop for Watch {
    fn drop(&mut self) {
        if let Some(f) = self.0.take() {
            f()
        }
    }
}
/// Passive diagnostics. Never activate an optional service to paint a label.
pub fn session_presence(name: &'static str, update: impl Fn(bool) + 'static) -> Watch {
    let found = Rc::new(update);
    let lost = found.clone();
    let id = gio::bus_watch_name(
        gio::BusType::Session,
        name,
        gio::BusNameWatcherFlags::NONE,
        move |_, _, _| found(true),
        move |_, _| lost(false),
    );
    Watch(Some(Box::new(move || gio::bus_unwatch_name(id))))
}
pub fn watch(service: Service, update: impl Fn(Result<View, String>, Permit) + 'static) -> Watch {
    watch_interactive(service, None, update)
}
pub fn watch_interactive(
    service: Service,
    prompt: Option<Prompt>,
    update: impl Fn(Result<View, String>, Permit) + 'static,
) -> Watch {
    let state = Rc::new(State {
        agent: RefCell::default(),
        inhibitor: RefCell::default(),
        prompt,
        service,
        endpoint: RefCell::default(),
        subscription: RefCell::default(),
        busy: Cell::default(),
        dirty: Cell::default(),
        scheduled: RefCell::default(),
        generation: Cell::default(),
        action_pending: Cell::default(),
        startup_retries: Cell::default(),
        update: Box::new(update),
    });
    let s = state.clone();
    let lost = state.clone();
    // gio 0.20's vanished trampoline expects a non-null connection. GLib
    // can pass NULL if opening the system bus failed. Acquire it first and
    // explicitly publish the unavailable state rather than panicking in C.
    let watcher = Rc::new(RefCell::new(None));
    let acquired = watcher.clone();
    let task = glib::spawn_future_local(async move {
        let Ok(connection) = gio::bus_get_future(gio::BusType::System).await else {
            lost.publish(Err(format!("{} unavailable", service.name())));
            return;
        };
        let id = gio::bus_watch_name_on_connection(
            &connection,
            service.name(),
            gio::BusNameWatcherFlags::NONE,
            move |bus, _, owner| {
                s.invalidate();
                s.endpoint.replace(Some(Endpoint {
                    bus: bus.clone(),
                    owner: owner.into(),
                    cancel: gio::Cancellable::new(),
                }));
                let weak = Rc::downgrade(&s);
                if matches!(service, Service::Bluetooth) {
                    if let (Some(ep), Some(prompt)) =
                        (s.endpoint.borrow().clone(), s.prompt.clone())
                    {
                        let refreshed = weak.clone();
                        s.agent.replace(pairing::Agent::start(ep, prompt, move || {
                            if let Some(s) = refreshed.upgrade() {
                                s.schedule()
                            }
                        }));
                    }
                }
                let sub = bus.signal_subscribe(
                    Some(owner),
                    None,
                    None,
                    None,
                    None,
                    gio::DBusSignalFlags::NONE,
                    move |_, _, _, iface, signal, _| {
                        if matches!(
                            (iface, signal),
                            (
                                power::KBD,
                                "BrightnessChanged" | "BrightnessChangedWithSource"
                            ) | (PROPS, "PropertiesChanged")
                                | (OM, "InterfacesAdded" | "InterfacesRemoved")
                        ) {
                            if let Some(s) = weak.upgrade() {
                                s.schedule()
                            }
                        }
                    },
                );
                s.subscription.replace(Some((bus, sub)));
                s.fetch();
            },
            move |_, _| {
                lost.invalidate();
                lost.publish(Err(format!("{} unavailable", service.name())))
            },
        );
        acquired.replace(Some(id));
    });
    Watch(Some(Box::new(move || {
        task.abort();
        if let Some(id) = watcher.take() {
            gio::bus_unwatch_name(id);
        }
        state.invalidate()
    })))
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn missing_and_invalid_power_values_are_not_zero() {
        assert_eq!(
            power(Props::new(), Props::new()).lines,
            ["No battery reported"]
        );
        let props = Props::from([
            ("IsPresent".into(), true.to_variant()),
            ("Percentage".into(), f64::NAN.to_variant()),
        ]);
        assert_eq!(power(Props::new(), props).lines, ["Status unknown"]);
    }
    #[test]
    fn empty_inventory_and_sanitization() {
        assert_eq!(bluetooth(Objects::new()).lines, ["No Bluetooth adapter"]);
        assert_eq!(
            network(Objects::new()).lines,
            ["Unknown", "No wired or Wi-Fi adapter"]
        );
        assert_eq!(clean("Office\nAP"), "OfficeAP");
    }
}

pub mod audio;

pub mod hotkeys;
