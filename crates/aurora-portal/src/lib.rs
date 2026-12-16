//! FileChooser, AppChooser and public appearance. No capture API and no document-grant implementation.
mod appchooser;
mod chooser;
use async_channel::{Receiver, Sender};
use aurora_core::config::{Config, Theme};
use futures_lite::StreamExt;
use gtk::{gio, glib};
use std::{
    collections::HashMap,
    sync::{Arc, Mutex},
    time::Duration,
};
use zbus::{
    interface,
    message::Header,
    zvariant::{OwnedObjectPath, OwnedValue, Value},
    Connection,
};
const FRONT: &str = "org.freedesktop.portal.Desktop";
const NAME: &str = "org.freedesktop.impl.portal.desktop.aurora";
const PATH: &str = "/org/freedesktop/portal/desktop";
const NS: &str = "org.freedesktop.appearance";
type Options = HashMap<String, OwnedValue>;
type Reply = (u32, Options);
fn reject() -> Reply {
    (2, Options::new())
}
#[derive(Default)]
struct Authority {
    owner: Option<String>,
    offers: HashMap<String, appchooser::Offer>,
    pending: HashMap<String, Sender<()>>,
}
impl Authority {
    fn change(&mut self, owner: Option<String>) {
        for cancel in self.pending.values() {
            let _ = cancel.try_send(());
        }
        self.offers.clear();
        self.owner = owner
    }
}
type Auth = Arc<Mutex<Authority>>;
fn access<'a>(auth: &Auth, h: &'a Header<'_>) -> zbus::fdo::Result<&'a str> {
    let sender = h
        .sender()
        .map(|v| v.as_str())
        .filter(|s| s.starts_with(':'));
    if sender.is_some()
        && sender
            == auth
                .lock()
                .map_err(|_| zbus::fdo::Error::Failed("Authority unavailable".into()))?
                .owner
                .as_deref()
    {
        Ok(sender.unwrap_or_default())
    } else {
        Err(zbus::fdo::Error::AccessDenied(
            "Portal frontend required".into(),
        ))
    }
}
// The owner-change subscription cancels live UI. Verify authority at the
// request/result boundaries as well: a queued name-change callback on the GTK
// context is not proof that a still-connected peer retains the frontend name.
async fn owns_frontend(c: &Connection, peer: &str) -> bool {
    let Ok(proxy) = zbus::fdo::DBusProxy::new(c).await else {
        return false;
    };
    let Ok(name) = zbus::names::BusName::try_from(FRONT) else {
        return false;
    };
    proxy
        .get_name_owner(name)
        .await
        .is_ok_and(|owner| owner.as_str() == peer)
}
struct Request {
    owner: String,
    auth: Auth,
    cancel: Sender<()>,
}
#[interface(name = "org.freedesktop.impl.portal.Request")]
impl Request {
    async fn close(
        &self,
        #[zbus(header)] h: Header<'_>,
        #[zbus(connection)] c: &Connection,
    ) -> zbus::fdo::Result<()> {
        if access(&self.auth, &h)? != self.owner || !owns_frontend(c, &self.owner).await {
            return Err(zbus::fdo::Error::AccessDenied(
                "Not this request's owner".into(),
            ));
        }
        let _ = self.cancel.try_send(());
        Ok(())
    }
}
enum Job {
    File(chooser::Spec),
    Apps(appchooser::Apps),
}
struct Work {
    spec: Job,
    cancel: Receiver<()>,
    done: Sender<Reply>,
}
#[derive(Clone)]
struct Backend {
    ui: Sender<Work>,
    auth: Auth,
}
struct Call<'a> {
    handle: OwnedObjectPath,
    app: &'a str,
    parent: &'a str,
    title: &'a str,
    options: Options,
}
impl Backend {
    async fn begin(
        &self,
        c: &Connection,
        h: Header<'_>,
        call: Call<'_>,
        save: bool,
    ) -> zbus::fdo::Result<Reply> {
        let sender = access(&self.auth, &h)?.to_owned();
        if h.primary().body_len() > 65536 {
            return Ok(reject());
        }
        let Some(spec) =
            chooser::Spec::parse(call.app, call.title, call.parent, save, call.options)
        else {
            return Ok(reject());
        };
        self.present(c, sender, call.handle, Job::File(spec)).await
    }
    async fn present(
        &self,
        c: &Connection,
        sender: String,
        handle: OwnedObjectPath,
        spec: Job,
    ) -> zbus::fdo::Result<Reply> {
        if !owns_frontend(c, &sender).await {
            return Err(zbus::fdo::Error::AccessDenied(
                "Portal frontend required".into(),
            ));
        }
        let path = handle.as_str();
        if !path.starts_with("/org/freedesktop/portal/desktop/request/") {
            return Ok(reject());
        }
        let (cancel, rx) = async_channel::bounded(1);
        {
            let mut a = self
                .auth
                .lock()
                .map_err(|_| zbus::fdo::Error::Failed("Authority unavailable".into()))?;
            if a.owner.as_deref() != Some(&sender)
                || a.pending.len() >= 4
                || a.pending.contains_key(path)
            {
                return Ok(reject());
            }
            if let Job::Apps(apps) = &spec {
                a.offers.insert(path.into(), apps.offer.clone());
            }
            a.pending.insert(path.into(), cancel.clone());
        }
        let reg = c
            .object_server()
            .at(
                path,
                Request {
                    owner: sender.clone(),
                    auth: self.auth.clone(),
                    cancel,
                },
            )
            .await;
        let mut response = reject();
        if matches!(reg, Ok(true)) {
            let (done, answer) = async_channel::bounded(1);
            if self
                .ui
                .try_send(Work {
                    spec,
                    cancel: rx.clone(),
                    done,
                })
                .is_ok()
            {
                response = answer.recv().await.unwrap_or_else(|_| reject())
            }
            let _ = c.object_server().remove::<Request, _>(path).await;
        }
        if response.0 == 0 && !owns_frontend(c, &sender).await {
            response = reject();
        }
        let mut a = self
            .auth
            .lock()
            .map_err(|_| zbus::fdo::Error::Failed("Authority unavailable".into()))?;
        a.pending.remove(path);
        if let Some(offer) = a.offers.remove(path) {
            if response.0 == 0
                && !response
                    .1
                    .get("choice")
                    .and_then(|v| <&str>::try_from(v).ok())
                    .is_some_and(|id| offer.contains(id))
            {
                response = reject();
            }
        }
        if a.owner.as_deref() != Some(&sender) {
            response = reject()
        } else if rx.try_recv().is_ok() {
            response = (1, Options::new())
        }
        Ok(response)
    }
}
#[interface(name = "org.freedesktop.impl.portal.FileChooser")]
impl Backend {
    #[allow(clippy::too_many_arguments)]
    #[zbus(out_args("response", "results"))]
    async fn open_file(
        &self,
        handle: OwnedObjectPath,
        app_id: &str,
        parent_window: &str,
        title: &str,
        options: Options,
        #[zbus(header)] h: Header<'_>,
        #[zbus(connection)] c: &Connection,
    ) -> zbus::fdo::Result<(u32, Options)> {
        self.begin(
            c,
            h,
            Call {
                handle,
                app: app_id,
                parent: parent_window,
                title,
                options,
            },
            false,
        )
        .await
    }
    #[allow(clippy::too_many_arguments)]
    #[zbus(out_args("response", "results"))]
    async fn save_file(
        &self,
        handle: OwnedObjectPath,
        app_id: &str,
        parent_window: &str,
        title: &str,
        options: Options,
        #[zbus(header)] h: Header<'_>,
        #[zbus(connection)] c: &Connection,
    ) -> zbus::fdo::Result<(u32, Options)> {
        self.begin(
            c,
            h,
            Call {
                handle,
                app: app_id,
                parent: parent_window,
                title,
                options,
            },
            true,
        )
        .await
    }
    #[zbus(out_args("response", "results"))]
    fn save_files(
        &self,
        _handle: OwnedObjectPath,
        _app_id: &str,
        _parent_window: &str,
        _title: &str,
        _options: Options,
        #[zbus(header)] h: Header<'_>,
    ) -> zbus::fdo::Result<(u32, Options)> {
        access(&self.auth, &h)?;
        Ok(reject())
    }
}
#[derive(Debug, zbus::DBusError)]
#[zbus(prefix = "org.freedesktop.portal.Error")]
enum ReadError {
    NotFound(String),
}
#[derive(Clone, Copy, PartialEq)]
struct Appearance(u32, u32);
impl Appearance {
    fn from_config(cfg: Option<Config>) -> Self {
        let shell = cfg.unwrap_or_default().shell;
        Self(
            match shell.theme {
                Theme::Dark => 1,
                Theme::Light => 2,
                Theme::System => 0,
            },
            shell.accent,
        )
    }
    fn value(self, key: &str) -> Option<OwnedValue> {
        match key {
            "color-scheme" => Some(self.0.into()),
            "accent-color" => {
                let component = |shift: u32| f64::from((self.1 >> shift) & 255) / 255.;
                Value::from((component(16), component(8), component(0)))
                    .try_to_owned()
                    .ok()
            }
            _ => None,
        }
    }
}
struct Settings(Arc<Mutex<Appearance>>);
#[interface(name = "org.freedesktop.impl.portal.Settings")]
impl Settings {
    #[zbus(property)]
    fn version(&self) -> u32 {
        1
    }
    fn read(&self, namespace: &str, key: &str) -> Result<OwnedValue, ReadError> {
        (namespace == NS)
            .then(|| self.0.lock().ok()?.value(key))
            .flatten()
            .ok_or_else(|| ReadError::NotFound("Unknown setting".into()))
    }
    fn read_all(&self, namespaces: Vec<String>) -> HashMap<String, Options> {
        let mut result = HashMap::new();
        if namespaces.is_empty()
            || namespaces
                .iter()
                .any(|n| n == NS || n.strip_suffix('*').is_some_and(|s| NS.starts_with(s)))
        {
            result.insert(
                NS.into(),
                ["color-scheme", "accent-color"]
                    .into_iter()
                    .filter_map(|key| self.read(NS, key).ok().map(|v| (key.into(), v)))
                    .collect(),
            );
        }
        result
    }
    #[zbus(signal)]
    async fn setting_changed(
        ctx: &zbus::object_server::SignalContext<'_>,
        namespace: &str,
        key: &str,
        value: OwnedValue,
    ) -> zbus::Result<()>;
}
pub fn run(deadline: Duration) -> Result<(), Box<dyn std::error::Error>> {
    // The backend creates its own local chooser. On a private login bus GTK
    // must not synchronously ask the public frontend for desktop settings
    // while the frontend is itself waiting for this backend to acquire its name.
    let flags = std::env::var("GDK_DEBUG").unwrap_or_default();
    std::env::set_var(
        "GDK_DEBUG",
        if flags.is_empty() {
            "no-portals".into()
        } else {
            format!("{flags},no-portals")
        },
    );
    gtk::init()?;
    glib::set_application_name("Aurora File Chooser");
    let ctx = glib::MainContext::default();
    ctx.block_on(async move {
        let auth = Auth::default();
        let found = auth.clone();
        let lost = auth.clone();
        let watch = gio::bus_watch_name(
            gio::BusType::Session,
            FRONT,
            gio::BusNameWatcherFlags::NONE,
            move |_, _, owner| {
                if let Ok(mut a) = found.lock() {
                    a.change(Some(owner.into()))
                }
            },
            move |_, _| {
                if let Ok(mut a) = lost.lock() {
                    a.change(None)
                }
            },
        );
        let (ui, events) = async_channel::bounded::<Work>(4);
        let values = Arc::new(Mutex::new(Appearance::from_config(None)));
        let c = zbus::connection::Builder::session()?
            .serve_at(
                PATH,
                Backend {
                    ui: ui.clone(),
                    auth: auth.clone(),
                },
            )?
            .serve_at(
                PATH,
                appchooser::AppBackend(Backend {
                    ui,
                    auth: auth.clone(),
                }),
            )?
            .serve_at(PATH, Settings(values.clone()))?
            .build()
            .await?;
        let connection = c.clone();
        let chrome = aurora_ui::Chrome::install();
        let _profile = aurora_ui::watch_profile(move |cfg| {
            if let (Some(c), Some(p)) = (&chrome, &cfg) {
                c.configure(&p.shell)
            }
            let next = Appearance::from_config(cfg);
            let Ok(mut v) = values.lock() else { return };
            let old = *v;
            *v = next;
            drop(v);
            let Some(owner) = auth.lock().ok().and_then(|a| a.owner.clone()) else {
                return;
            };
            let conn = connection.clone();
            glib::spawn_future_local(async move {
                for key in ["color-scheme", "accent-color"] {
                    let val = next.value(key);
                    if val != old.value(key) {
                        if let Some(v) = val {
                            let _ = conn
                                .emit_signal(
                                    Some(owner.as_str()),
                                    PATH,
                                    "org.freedesktop.impl.portal.Settings",
                                    "SettingChanged",
                                    &(NS, key, v),
                                )
                                .await;
                        }
                    }
                }
            });
        });
        let calls = glib::spawn_future_local(async move {
            while let Ok(work) = events.recv().await {
                glib::spawn_future_local(async move {
                    let response = match work.spec {
                        Job::File(s) => s.show(work.cancel, deadline).await,
                        Job::Apps(s) => s.show(work.cancel, deadline).await,
                    };
                    let _ = work.done.try_send(response);
                });
            }
        });
        let lost = zbus::MatchRule::builder()
            .msg_type(zbus::message::Type::Signal)
            .sender("org.freedesktop.DBus")?
            .interface("org.freedesktop.DBus")?
            .member("NameLost")?
            .add_arg(NAME)?
            .build();
        let mut stream = zbus::MessageStream::for_match_rule(lost, &c, Some(1)).await?;
        if c.request_name_with_flags(NAME, zbus::fdo::RequestNameFlags::DoNotQueue.into())
            .await?
            != zbus::fdo::RequestNameReply::PrimaryOwner
        {
            return Err("Portal backend already running".into());
        }
        let _ = stream.next().await;
        calls.abort();
        gio::bus_unwatch_name(watch);
        Ok(())
    })
}
