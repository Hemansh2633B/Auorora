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
mod pairing;
pub use pairing::Prompt;
const LOGIN: &str = "org.freedesktop.login1";
const MANAGER: &str = "org.freedesktop.login1.Manager";
const LOGIN_PATH: &str = "/org/freedesktop/login1";
const PROPS: &str = "org.freedesktop.DBus.Properties";
const OM: &str = "org.freedesktop.DBus.ObjectManager";
const NM: &str = "org.freedesktop.NetworkManager";
const NET: &str = "/org/freedesktop/NetworkManager";
const BLUE: &str = "org.bluez";
const UP: &str = "org.freedesktop.UPower";
const POWER: &str = "/org/freedesktop/UPower";
#[derive(Clone, Copy)]
pub enum Service {
    Network,
    Bluetooth,
    Power,
    Session,
}
impl Service {
    fn name(self) -> &'static str {
        match self {
            Self::Network => NM,
            Self::Bluetooth => BLUE,
            Self::Power => UP,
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
    pub network_state: Option<u8>,
    pub battery: Option<(u8, bool)>,
    pub lines: Vec<String>,
    pub commands: Vec<Command>,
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
fn clean(s: &str) -> String {
    s.chars().take(96).filter(|c| !c.is_control()).collect()
}
fn network(objects: Objects) -> View {
    let mut v = View::default();
    let root = objects
        .iter()
        .find(|(p, _)| p.as_str() == NET)
        .and_then(|(_, i)| i.get(NM));
    v.network_state = root
        .and_then(|p| prop::<u32>(p, "State"))
        .filter(|n| matches!(n, 10 | 20 | 30 | 40 | 50 | 60 | 70))
        .map(|n| n as u8);
    let wireless = root.and_then(|p| prop::<bool>(p, "WirelessEnabled"));
    v.label(match root.and_then(|p| prop::<u32>(p, "State")) {
        Some(10) => "Asleep",
        Some(20) => "Disconnected",
        Some(30) => "Disconnecting",
        Some(40) => "Connecting",
        Some(50) => "Local connection",
        Some(60) => "Site connection",
        Some(70) => "Connected",
        _ => "Unknown",
    });
    if let Some(on) = wireless {
        v.action(
            if on { "Disable Wi-Fi" } else { "Enable Wi-Fi" },
            NET,
            PROPS,
            "Set",
            Some((NM, "WirelessEnabled", (!on).to_variant()).to_variant()),
        );
    }
    let mut devices = 0;
    for (path, ifaces) in objects.iter().take(512) {
        let Some(dev) = ifaces.get("org.freedesktop.NetworkManager.Device") else {
            continue;
        };
        let kind = prop::<u32>(dev, "DeviceType");
        if !matches!(kind, Some(1 | 2)) {
            continue;
        }
        devices += 1;
        let state = prop::<u32>(dev, "State");
        let status = match state {
            Some(10) => "Unmanaged",
            Some(20) => "Unavailable",
            Some(30) => "Disconnected",
            Some(100) => "Active",
            Some(110) => "Disconnecting",
            Some(120) => "Failed",
            Some(40 | 50 | 60 | 70 | 80 | 90) => "Connecting",
            _ => "Unknown",
        };
        v.label(format!(
            "{} · {status}",
            if kind == Some(1) { "Wired" } else { "Wi-Fi" }
        ));
        if state == Some(100) {
            v.action(
                "Disconnect",
                path,
                "org.freedesktop.NetworkManager.Device",
                "Disconnect",
                None,
            )
        } else if kind == Some(1)
            && prop::<Vec<ObjectPath>>(dev, "AvailableConnections").is_some_and(|p| !p.is_empty())
        {
            let slash = ObjectPath::try_from("/").expect("constant path");
            v.action(
                "Connect wired network",
                NET,
                NM,
                "ActivateConnection",
                Some((&slash, path, &slash).to_variant()),
            )
        }
        if kind == Some(2) && wireless == Some(true) {
            v.action(
                "Scan",
                path,
                "org.freedesktop.NetworkManager.Device.Wireless",
                "RequestScan",
                Some((Props::new(),).to_variant()),
            );
            if let Some(w) = ifaces.get("org.freedesktop.NetworkManager.Device.Wireless") {
                let active = prop::<ObjectPath>(w, "ActiveAccessPoint");
                for ap in prop::<Vec<ObjectPath>>(w, "AccessPoints")
                    .unwrap_or_default()
                    .into_iter()
                    .take(64)
                {
                    let Some(p) = objects
                        .get(&ap)
                        .and_then(|v| v.get("org.freedesktop.NetworkManager.AccessPoint"))
                    else {
                        continue;
                    };
                    let mut bytes = prop::<Vec<u8>>(p, "Ssid").unwrap_or_default();
                    bytes.truncate(32);
                    let mut caption = clean(&String::from_utf8_lossy(&bytes));
                    if caption.is_empty() {
                        caption = "Hidden network".into()
                    }
                    if let Some(n) = prop::<u8>(p, "Strength").filter(|n| *n <= 100) {
                        caption.push_str(&format!(" · {n}%"))
                    }
                    if active.as_ref() == Some(&ap) {
                        v.label(format!("{caption} · Connected"))
                    } else {
                        let slash = ObjectPath::try_from("/").expect("constant path");
                        v.action(
                            caption,
                            NET,
                            NM,
                            "ActivateConnection",
                            Some((&slash, path, ap).to_variant()),
                        )
                    }
                }
            }
        }
    }
    if devices == 0 {
        v.label("No wired or Wi-Fi adapter")
    }
    v
}
fn bluetooth(objects: Objects) -> View {
    let mut v = View::default();
    let mut adapters = 0;
    for (path, ifaces) in objects.iter().take(512) {
        let Some(p) = ifaces.get("org.bluez.Adapter1") else {
            continue;
        };
        adapters += 1;
        if adapters > 8 {
            break;
        }
        let alias =
            clean(&prop::<String>(p, "Alias").unwrap_or_else(|| "Bluetooth adapter".into()));
        v.label(alias);
        if let Some(on) = prop::<bool>(p, "Powered") {
            v.action(
                if on {
                    "Turn off Bluetooth"
                } else {
                    "Turn on Bluetooth"
                },
                path,
                PROPS,
                "Set",
                Some(("org.bluez.Adapter1", "Powered", (!on).to_variant()).to_variant()),
            );
            if on {
                let scanning = prop::<bool>(p, "Discovering") == Some(true);
                v.action(
                    if scanning {
                        "Stop discovery"
                    } else {
                        "Discover devices"
                    },
                    path,
                    "org.bluez.Adapter1",
                    if scanning {
                        "StopDiscovery"
                    } else {
                        "StartDiscovery"
                    },
                    None,
                )
            }
        }
        for (dev, ifaces) in objects.iter().take(512) {
            let Some(d) = ifaces.get("org.bluez.Device1") else {
                continue;
            };
            if prop::<ObjectPath>(d, "Adapter").as_ref() != Some(path) {
                continue;
            }
            let alias = clean(&prop::<String>(d, "Alias").unwrap_or_else(|| "Device".into()));
            let paired = prop::<bool>(d, "Paired");
            let connected = prop::<bool>(d, "Connected");
            v.label(format!(
                "{alias} · {} · {}",
                match paired {
                    Some(true) => "Paired",
                    Some(false) => "Not paired",
                    None => "Pairing unknown",
                },
                match connected {
                    Some(true) => "Connected",
                    Some(false) => "Disconnected",
                    None => "Connection unknown",
                }
            ));
            if paired == Some(false) && v.commands.len() < 256 {
                v.commands.push(Command {
                    label: "Pair".into(),
                    confirmation: Some(alias.clone()),
                    path: dev.to_string(),
                    iface: "org.bluez.Device1",
                    method: "Pair",
                    params: None,
                });
            }
            if paired == Some(true) {
                if let Some(c) = connected {
                    let method = if c { "Disconnect" } else { "Connect" };
                    v.action(method, dev, "org.bluez.Device1", method, None)
                }
                if let Some(t) = prop::<bool>(d, "Trusted") {
                    if v.commands.len() < 256 {
                        let title = if t {
                            "Stop trusting device"
                        } else {
                            "Trust device"
                        };
                        v.commands.push(Command {
                            label: title.into(),
                            confirmation: Some(alias.clone()),
                            path: dev.to_string(),
                            iface: PROPS,
                            method: "Set",
                            params: Some(
                                ("org.bluez.Device1", "Trusted", (!t).to_variant()).to_variant(),
                            ),
                        })
                    }
                }
                if v.commands.len() < 256 {
                    v.commands.push(Command {
                        label: "Forget device".into(),
                        confirmation: Some(alias),
                        path: path.to_string(),
                        iface: "org.bluez.Adapter1",
                        method: "RemoveDevice",
                        params: Some((dev,).to_variant()),
                    })
                }
            }
        }
    }
    if adapters == 0 {
        v.label("No Bluetooth adapter")
    }
    v
}
fn power(root: Props, battery: Props) -> View {
    let mut v = View::default();
    if let Some(b) = prop::<bool>(&root, "OnBattery") {
        v.label(if b { "On battery" } else { "External power" })
    }
    if prop::<bool>(&root, "LidIsPresent") == Some(true) {
        if let Some(closed) = prop::<bool>(&root, "LidIsClosed") {
            v.label(if closed { "Lid closed" } else { "Lid open" })
        }
    }
    if prop::<bool>(&battery, "IsPresent") != Some(true) {
        v.label("No battery reported");
        return v;
    }
    let state = prop::<u32>(&battery, "State");
    v.label(match state {
        Some(1) => "Charging",
        Some(2) => "Discharging",
        Some(3) => "Empty",
        Some(4) => "Fully charged",
        _ => "Status unknown",
    });
    if let Some(n) = prop::<f64>(&battery, "Percentage").filter(|n| (0.0..=100.0).contains(n)) {
        v.battery = Some((n.round_ties_even() as u8, state == Some(1)));
        v.label(format!("{n:.0}%"))
    }
    if matches!(state, Some(1 | 2)) {
        if let Some(s) = prop::<i64>(
            &battery,
            if state == Some(1) {
                "TimeToFull"
            } else {
                "TimeToEmpty"
            },
        )
        .filter(|s| *s > 0)
        {
            v.label(format!("Provider estimate: {} min", s / 60))
        }
    }
    v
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
                if s.generation.get() == gen {
                    done(r.map(|_| ()))
                }
                s.schedule();
            },
        )
    }
}
impl State {
    fn invalidate(&self) {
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
        self.generation.set(self.generation.get().wrapping_add(1));
        if self.busy.get() {
            self.dirty.set(true);
            return;
        }
        if self.scheduled.borrow().is_some() {
            return;
        }
        let s = self.clone();
        self.scheduled.replace(Some(glib::timeout_add_local_once(
            Duration::from_millis(180),
            move || {
                s.scheduled.take();
                s.fetch();
            },
        )));
    }
    fn finish(self: &Rc<Self>, r: Result<View, String>) {
        self.busy.set(false);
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
            for (title, method) in [
                ("Suspend", "Suspend"),
                ("Restart", "Reboot"),
                ("Shut down", "PowerOff"),
            ] {
                v.commands.push(Command {
                    label: title.into(),
                    confirmation: Some("This affects your running session.".into()),
                    path: LOGIN_PATH.into(),
                    iface: MANAGER,
                    method,
                    params: Some((true,).to_variant()),
                })
            }
            self.finish(Ok(v));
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
                    Ok((root,)) => next.call(
                        "/org/freedesktop/UPower/devices/DisplayDevice",
                        PROPS,
                        "GetAll",
                        Some(&("org.freedesktop.UPower.Device",).to_variant()),
                        false,
                        move |r| {
                            s.finish(r.and_then(|v| {
                                v.get::<(Props,)>()
                                    .map(|(b,)| power(root, b))
                                    .ok_or("Invalid battery response".into())
                            }))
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
        update: Box::new(update),
    });
    let s = state.clone();
    let lost = state.clone();
    let id = gio::bus_watch_name(
        gio::BusType::System,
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
                if let (Some(ep), Some(prompt)) = (s.endpoint.borrow().clone(), s.prompt.clone()) {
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
                        (PROPS, "PropertiesChanged")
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
    Watch(Some(Box::new(move || {
        gio::bus_unwatch_name(id);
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
