//! MPRIS controls, not a playback daemon. Never index or log track metadata.
use gio::{glib, prelude::*};
use std::time::Duration;
const DB: &str = "org.freedesktop.DBus";
const BUS: &str = "/org/freedesktop/DBus";
pub const IFACE: &str = "org.mpris.MediaPlayer2.Player";
pub const PATH: &str = "/org/mpris/MediaPlayer2";
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Transport {
    Toggle,
    Pause,
    Stop,
    Previous,
    Next,
}
impl Transport {
    pub fn method(self) -> &'static str {
        match self {
            Self::Toggle => "PlayPause",
            Self::Pause => "Pause",
            Self::Stop => "Stop",
            Self::Previous => "Previous",
            Self::Next => "Next",
        }
    }
}
#[derive(Clone)]
pub struct Player {
    pub name: String,
    pub owner: String,
    pub status: String,
    pub controls: Vec<Transport>,
}
impl Player {
    pub(crate) fn read(name: String, owner: String, reply: &glib::Variant) -> Option<Self> {
        if reply.type_().as_str() != "(a{sv})" || reply.size() > 131072 {
            return None;
        }
        let d = glib::VariantDict::new(Some(&reply.child_value(0)));
        let yes = |k| d.lookup::<bool>(k).ok().flatten() == Some(true);
        let status = d.lookup::<String>("PlaybackStatus").ok().flatten()?;
        if !matches!(status.as_str(), "Playing" | "Paused" | "Stopped") {
            return None;
        }
        let mut controls = vec![];
        if yes("CanControl") {
            for (allowed, t) in [
                (
                    yes(if status == "Playing" {
                        "CanPause"
                    } else {
                        "CanPlay"
                    }),
                    Transport::Toggle,
                ),
                (yes("CanPause"), Transport::Pause),
                (true, Transport::Stop),
                (yes("CanGoPrevious"), Transport::Previous),
                (yes("CanGoNext"), Transport::Next),
            ] {
                if allowed {
                    controls.push(t);
                }
            }
        }
        Some(Self {
            name,
            owner,
            status,
            controls,
        })
    }
}
async fn call(
    bus: &gio::DBusConnection,
    name: &str,
    path: &str,
    iface: &str,
    method: &str,
    args: Option<&glib::Variant>,
) -> Option<glib::Variant> {
    bus.call_future(
        Some(name),
        path,
        iface,
        method,
        args,
        None,
        gio::DBusCallFlags::NO_AUTO_START,
        700,
    )
    .await
    .ok()
}
async fn owner(bus: &gio::DBusConnection, name: &str) -> Option<String> {
    call(
        bus,
        DB,
        BUS,
        DB,
        "GetNameOwner",
        Some(&(name,).to_variant()),
    )
    .await?
    .get::<(String,)>()
    .map(|v| v.0)
}
async fn read(bus: &gio::DBusConnection, name: &str) -> Option<Player> {
    let peer = owner(bus, name).await?;
    let reply = call(
        bus,
        &peer,
        PATH,
        "org.freedesktop.DBus.Properties",
        "GetAll",
        Some(&(IFACE,).to_variant()),
    )
    .await?;
    Player::read(name.into(), peer, &reply)
}
pub async fn list(bus: &gio::DBusConnection) -> Option<Vec<Player>> {
    let reply = call(bus, DB, BUS, DB, "ListNames", None).await?;
    if reply.size() > 1024 * 1024 {
        return None;
    }
    let mut names = reply.get::<(Vec<String>,)>()?.0;
    names.retain(|s| s.starts_with("org.mpris.MediaPlayer2."));
    names.sort();
    let mut rows = vec![];
    for name in names.into_iter().take(16) {
        if let Some(p) = read(bus, &name).await {
            rows.push(p);
        }
    }
    Some(rows)
}
pub async fn control(bus: &gio::DBusConnection, p: &Player, cmd: Transport) -> bool {
    glib::future_with_timeout(Duration::from_secs(3), async {
        let live = read(bus, &p.name).await?;
        if live.owner != p.owner
            || !live.controls.contains(&cmd)
            || owner(bus, &p.name).await.as_ref() != Some(&p.owner)
        {
            return None;
        }
        call(bus, &p.owner, PATH, IFACE, cmd.method(), None).await?;
        Some(())
    })
    .await
    .ok()
    .flatten()
    .is_some()
}
