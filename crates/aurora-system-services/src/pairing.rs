//! One DisplayYesNo agent per Settings client, never the default system agent.
use super::{clean, Endpoint, ObjectPath};
use gio::{glib, prelude::*};
use std::{
    cell::{Cell, RefCell},
    rc::Rc,
    time::Duration,
};
const PATH: &str = "/org/aurora/Settings/Pairing";
type Answer = Box<dyn FnOnce(bool)>;
/// The UI closes its dialog when cancelled and must explicitly answer true to authorize.
pub type Prompt = Rc<dyn Fn(String, gio::Cancellable, Answer)>;
pub(super) struct Agent {
    ep: Endpoint,
    reg: RefCell<Option<gio::RegistrationId>>,
    ready: Cell<bool>,
    target: RefCell<Option<(String, String)>>,
    question: RefCell<Option<(gio::DBusMethodInvocation, gio::Cancellable, glib::SourceId)>>,
    ask: Prompt,
}
impl Agent {
    pub fn start(ep: Endpoint, ask: Prompt, changed: impl FnOnce() + 'static) -> Option<Rc<Self>> {
        let agent = Rc::new(Self {
            ep,
            reg: RefCell::default(),
            ready: Cell::default(),
            target: RefCell::default(),
            question: RefCell::default(),
            ask,
        });
        let api = gio::DBusNodeInfo::for_xml(include_str!("agent.xml")).ok()?;
        let weak = Rc::downgrade(&agent);
        let id = agent
            .ep
            .bus
            .register_object(PATH, api.interfaces().first()?)
            .method_call(move |_, sender, _, _, method, params, inv| {
                if let Some(agent) = weak.upgrade() {
                    agent.dispatch(sender, method, &params, inv)
                } else {
                    inv.return_dbus_error("org.bluez.Error.Rejected", "Agent closed")
                }
            })
            .build()
            .ok()?;
        agent.reg.replace(Some(id));
        agent.register(0, changed);
        Some(agent)
    }
    fn register(self: &Rc<Self>, attempt: u8, changed: impl FnOnce() + 'static) {
        let weak = Rc::downgrade(self);
        self.ep.call(
            "/org/bluez",
            "org.bluez.AgentManager1",
            "RegisterAgent",
            Some(
                &(
                    ObjectPath::try_from(PATH).expect("constant path"),
                    "DisplayYesNo",
                )
                    .to_variant(),
            ),
            false,
            move |r| {
                let Some(a) = weak.upgrade() else { return };
                // A name-acquired notification can precede the service exporting
                // AgentManager1. Retry only definite missing-object responses,
                // never ambiguous timeout, policy denial or an existing agent.
                if attempt < 3
                    && matches!(
                        r.as_ref().err().map(String::as_str),
                        Some(
                            "org.freedesktop.DBus.Error.UnknownMethod"
                                | "org.freedesktop.DBus.Error.UnknownObject"
                                | "org.freedesktop.DBus.Error.UnknownInterface"
                        )
                    )
                {
                    glib::timeout_add_local_once(
                        Duration::from_millis(150 << attempt),
                        move || {
                            if let Some(a) = weak.upgrade() {
                                a.register(attempt + 1, changed);
                            }
                        },
                    );
                    return;
                }
                if let Err(error) = &r {
                    eprintln!("Pairing agent registration unavailable: {error}");
                }
                a.ready.set(r.is_ok());
                changed()
            },
        );
    }
    pub fn available(&self) -> bool {
        self.ready.get() && self.target.borrow().is_none() && !self.ep.cancel.is_cancelled()
    }
    pub fn begin(&self, path: &str, alias: &str) -> bool {
        if !self.available() {
            return false;
        }
        self.target.replace(Some((path.into(), alias.into())));
        true
    }
    pub fn clear(&self) {
        self.target.take();
        self.answer(false, true)
    }
    fn answer(&self, ok: bool, remove_timer: bool) {
        if let Some((inv, cancel, id)) = self.question.take() {
            if remove_timer {
                id.remove()
            }
            cancel.cancel();
            if ok && !self.ep.cancel.is_cancelled() {
                inv.return_value(None)
            } else {
                inv.return_dbus_error("org.bluez.Error.Rejected", "Pairing not approved")
            }
        }
    }
    fn dispatch(
        self: &Rc<Self>,
        sender: Option<&str>,
        method: &str,
        p: &glib::Variant,
        inv: gio::DBusMethodInvocation,
    ) {
        if sender != Some(&self.ep.owner) || self.ep.cancel.is_cancelled() {
            inv.return_dbus_error("org.freedesktop.DBus.Error.AccessDenied", "BlueZ required");
            return;
        }
        if matches!(method, "Release" | "Cancel") {
            self.clear();
            if method == "Release" {
                self.ready.set(false)
            }
            inv.return_value(None);
            return;
        }
        let fail = |inv: gio::DBusMethodInvocation| {
            inv.return_dbus_error(
                "org.bluez.Error.Rejected",
                "No matching interactive pairing",
            )
        };
        let Some((target, alias)) = self.target.borrow().clone() else {
            fail(inv);
            return;
        };
        if !self.ready.get()
            || self.question.borrow().is_some()
            || p.size() > 4096
            || p.try_child_value(0)
                .and_then(|v| v.get::<ObjectPath>())
                .as_deref()
                != Some(target.as_str())
        {
            fail(inv);
            return;
        }
        let text = match method {
            "RequestConfirmation" => {
                let Some((_, n)) = p.get::<(ObjectPath, u32)>().filter(|(_, n)| *n < 1000000)
                else {
                    fail(inv);
                    return;
                };
                format!("Does {alias} show the code {n:06}? ")
            }
            "RequestAuthorization" => format!("Authorize pairing with {alias}?"),
            "AuthorizeService" => {
                let Some((_, uuid)) = p.get::<(ObjectPath, String)>() else {
                    fail(inv);
                    return;
                };
                format!("Allow service {} on {alias}?", clean(&uuid))
            }
            _ => {
                fail(inv);
                return;
            }
        };
        let weak = Rc::downgrade(self);
        let id = glib::timeout_add_local_once(Duration::from_secs(25), move || {
            if let Some(a) = weak.upgrade() {
                a.answer(false, false)
            }
        });
        let cancel = gio::Cancellable::new();
        self.question.replace(Some((inv, cancel.clone(), id)));
        let weak = Rc::downgrade(self);
        let guard = cancel.clone();
        (self.ask)(
            text,
            cancel,
            Box::new(move |ok| {
                if !guard.is_cancelled() {
                    if let Some(a) = weak.upgrade() {
                        a.answer(ok, true)
                    }
                }
            }),
        );
    }
}
impl Drop for Agent {
    fn drop(&mut self) {
        self.clear();
        if let Some(id) = self.reg.take() {
            let _ = self.ep.bus.unregister_object(id);
        }
        if self.ready.get() {
            // Best effort, directed to the old unique owner only. Bus disconnect also unregisters.
            self.ep.bus.call(
                Some(&self.ep.owner),
                "/org/bluez",
                "org.bluez.AgentManager1",
                "UnregisterAgent",
                Some(&(ObjectPath::try_from(PATH).expect("constant path"),).to_variant()),
                None,
                gio::DBusCallFlags::NO_AUTO_START,
                1000,
                None::<&gio::Cancellable>,
                |_| {},
            );
        }
    }
}
