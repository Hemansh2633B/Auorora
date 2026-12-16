//! All blocking calls run in aurora-hotkeys, never on the compositor or GTK loop.
use super::{
    power::{KBD, KBD_PATH},
    LOGIN, LOGIN_PATH, MANAGER, NM, PROPS, UP,
};
use gio::{
    glib::{self, variant::ObjectPath, Variant},
    prelude::*,
};
use std::{collections::HashMap, fs, path::Path};
type Bus = gio::DBusConnection;
fn call(
    bus: &Bus,
    name: &str,
    path: &str,
    iface: &str,
    method: &str,
    p: Option<&Variant>,
) -> Option<Variant> {
    bus.call_sync(
        Some(name),
        path,
        iface,
        method,
        p,
        None,
        gio::DBusCallFlags::NO_AUTO_START,
        1800,
        None::<&gio::Cancellable>,
    )
    .ok()
}
const DB: &str = "org.freedesktop.DBus";
const DBPATH: &str = "/org/freedesktop/DBus";
fn owner(bus: &Bus, name: &str) -> Option<String> {
    let (v,) = call(
        bus,
        DB,
        DBPATH,
        DB,
        "GetNameOwner",
        Some(&(name,).to_variant()),
    )?
    .get::<(String,)>()?;
    Some(v)
}
fn property<T: glib::variant::FromVariant>(
    bus: &Bus,
    name: &str,
    path: &str,
    iface: &str,
    key: &str,
) -> Option<T> {
    call(
        bus,
        name,
        path,
        PROPS,
        "Get",
        Some(&(iface, key).to_variant()),
    )?
    .get::<(Variant,)>()?
    .0
    .get::<T>()
}
fn level(max: i32, now: i32, name: &str, step: i32) -> Option<i32> {
    if max <= 0 || !(0..=max).contains(&now) {
        return None;
    }
    Some(match name {
        "brightness_up" | "keyboard_light_up" => now.saturating_add(step).min(max),
        "brightness_down" | "keyboard_light_down" => now.saturating_sub(step).max(0),
        "brightness_cycle" if now < max => now.saturating_add(step).min(max),
        "brightness_cycle" => step.min(max),
        "keyboard_light_toggle" if now == 0 => max,
        "keyboard_light_toggle" => 0,
        _ => return None,
    })
}
fn percent(n: i32, max: i32) -> Option<String> {
    (max > 0 && (0..=max).contains(&n)).then(|| {
        format!(
            "{}% ({n}/{max})",
            (100 * i64::from(n) + i64::from(max) / 2) / i64::from(max)
        )
    })
}
fn keyboard(bus: &Bus, name: &str) -> Option<String> {
    let up = owner(bus, UP)?;
    let read = |m| {
        call(bus, &up, KBD_PATH, KBD, m, None)?
            .get::<(i32,)>()
            .map(|v| v.0)
    };
    let max = read("GetMaxBrightness")?;
    let next = level(max, read("GetBrightness")?, name, 1)?;
    call(
        bus,
        &up,
        KBD_PATH,
        KBD,
        "SetBrightness",
        Some(&(next,).to_variant()),
    )?;
    percent(read("GetBrightness")?, max)
}
fn brightness(bus: &Bus, name: &str) -> Option<String> {
    let login = owner(bus, LOGIN)?;
    let (session,) = call(
        bus,
        &login,
        LOGIN_PATH,
        MANAGER,
        "GetSessionByPID",
        Some(&(std::process::id(),).to_variant()),
    )?
    .get::<(ObjectPath,)>()?;
    let iface = "org.freedesktop.login1.Session";
    if !property::<bool>(bus, &login, &session, iface, "Active")?
        || property::<bool>(bus, &login, &session, iface, "Remote")?
    {
        return None;
    }
    // Only a unique kernel backlight class device. Never guess among adapters.
    let mut devices = fs::read_dir(Path::new("/sys/class/backlight")).ok()?;
    let d = devices.next()?.ok()?;
    if devices.next().is_some() {
        return None;
    }
    let device = d.file_name().into_string().ok()?;
    let read = |key: &str| {
        fs::read_to_string(d.path().join(key))
            .ok()?
            .trim()
            .parse::<i32>()
            .ok()
    };
    let max = read("max_brightness")?;
    let now = read("actual_brightness")?;
    let next = level(max, now, name, (max / 20).max(1))?;
    call(
        bus,
        &login,
        &session,
        iface,
        "SetBrightness",
        Some(&("backlight", device, next as u32).to_variant()),
    )?;
    percent(read("actual_brightness")?, max)
}
const PLAYER: &str = "org.mpris.MediaPlayer2.Player";
const MP: &str = "/org/mpris/MediaPlayer2";
fn media(bus: &Bus, action: &str) -> Option<()> {
    let (mut names,) = call(bus, DB, DBPATH, DB, "ListNames", None)?.get::<(Vec<String>,)>()?;
    names.retain(|n| n.starts_with("org.mpris.MediaPlayer2."));
    names.sort();
    let mut players = Vec::new();
    for n in names.into_iter().take(16) {
        let Some(id) = owner(bus, &n) else { continue };
        let Some((p,)) = call(bus, &id, MP, PROPS, "GetAll", Some(&(PLAYER,).to_variant()))
            .and_then(|v| v.get::<(HashMap<String, Variant>,)>())
        else {
            continue;
        };
        let yes = |k: &str| p.get(k).and_then(|v| v.get::<bool>()) == Some(true);
        let playing = p
            .get("PlaybackStatus")
            .and_then(|v| v.get::<String>())
            .as_deref()
            == Some("Playing");
        let (method, allowed) = match action {
            "media_play" => (
                "PlayPause",
                yes(if playing { "CanPause" } else { "CanPlay" }),
            ),
            "media_pause" => ("Pause", yes("CanPause")),
            "media_stop" => ("Stop", true),
            "media_previous" => ("Previous", yes("CanGoPrevious")),
            "media_next" => ("Next", yes("CanGoNext")),
            _ => return None,
        };
        if yes("CanControl") && allowed {
            players.push((!playing, n, id, method));
        }
    }
    players.sort();
    let (_, _, id, method) = players.first()?;
    call(bus, id, MP, PLAYER, method, None)?;
    Some(())
}
fn system() -> Option<Bus> {
    gio::bus_get_sync(gio::BusType::System, None::<&gio::Cancellable>).ok()
}
fn operation(action: &str, session: Option<&Bus>) -> Option<String> {
    match action {
        "volume_up" | "volume_down" | "mute" | "mic_mute" => glib::MainContext::default()
            .block_on(super::audio::hotkey(action))
            .ok(),
        "keyboard_light_up" | "keyboard_light_down" | "keyboard_light_toggle" => {
            keyboard(&system()?, action)
        }
        "brightness_up" | "brightness_down" | "brightness_cycle" => brightness(&system()?, action),
        "media_play" | "media_pause" | "media_stop" | "media_next" | "media_previous" => {
            media(session?, action).map(|_| String::new())
        }
        "wifi_toggle" => {
            let bus = system()?;
            let id = owner(&bus, NM)?;
            let path = "/org/freedesktop/NetworkManager";
            if !property::<bool>(&bus, &id, path, NM, "WirelessHardwareEnabled")? {
                return None;
            }
            let on = property::<bool>(&bus, &id, path, NM, "WirelessEnabled")?;
            call(
                &bus,
                &id,
                path,
                PROPS,
                "Set",
                Some(&(NM, "WirelessEnabled", (!on).to_variant()).to_variant()),
            )?;
            Some(
                if property::<bool>(&bus, &id, path, NM, "WirelessEnabled")? {
                    "Enabled"
                } else {
                    "Disabled"
                }
                .into(),
            )
        }
        "session_lock" => {
            let bus = session?;
            let iface = "org.freedesktop.ScreenSaver";
            call(
                bus,
                &owner(bus, iface)?,
                "/org/freedesktop/ScreenSaver",
                iface,
                "Lock",
                None,
            )?;
            Some(String::new())
        }
        "suspend" => {
            let bus = system()?;
            let id = owner(&bus, LOGIN)?;
            let (can,) =
                call(&bus, &id, LOGIN_PATH, MANAGER, "CanSuspend", None)?.get::<(String,)>()?;
            if can != "yes" {
                return None;
            }
            call(
                &bus,
                &id,
                LOGIN_PATH,
                MANAGER,
                "Suspend",
                Some(&(false,).to_variant()),
            )?;
            Some(String::new())
        }
        "pad_on" => Some("Enabled".into()),
        "pad_off" => Some("Disabled".into()),
        _ => None,
    }
}
/// Stable session connection preserves the notification sender identity across presses.
pub fn serve() -> std::io::Result<()> {
    use std::os::{fd::AsFd, unix::net::UnixDatagram};
    let sock = UnixDatagram::from(std::io::stdin().as_fd().try_clone_to_owned()?);
    sock.peer_addr()?;
    let session = gio::bus_get_sync(gio::BusType::Session, None::<&gio::Cancellable>).ok();
    let mut replacement = 0u32;
    loop {
        let mut buf = [0; 32];
        let n = sock.recv(&mut buf)?;
        let action = std::str::from_utf8(&buf[..n]).unwrap_or("");
        let (title, icon) = match action {
            "mute" | "volume_up" | "volume_down" => {
                ("Speaker volume", "audio-volume-high-symbolic")
            }
            "mic_mute" => ("Microphone", "audio-input-microphone-symbolic"),
            s if s.starts_with("keyboard_light_") => {
                ("Keyboard backlight", "keyboard-brightness-symbolic")
            }
            s if s.starts_with("brightness_") => {
                ("Screen brightness", "display-brightness-symbolic")
            }
            s if s.starts_with("media_") => ("Media player", "audio-x-generic-symbolic"),
            "wifi_toggle" => ("Wi-Fi", "network-wireless-symbolic"),
            "pad_on" | "pad_off" | "pad_unavailable" => ("Touchpad", "input-touchpad-symbolic"),
            "session_lock" | "suspend" => ("Session", "system-lock-screen-symbolic"),
            _ => return Err(std::io::Error::other("Unknown system action")),
        };
        let text = operation(action, session.as_ref()).unwrap_or_else(|| "NOT AVAILABLE".into());
        if !text.is_empty() {
            if let Some(bus) = &session {
                let iface = "org.freedesktop.Notifications";
                let hints = HashMap::from([("transient", true.to_variant())]);
                if let Some((id,)) = call(
                    bus,
                    iface,
                    "/org/freedesktop/Notifications",
                    iface,
                    "Notify",
                    Some(
                        &(
                            "Aurora",
                            replacement,
                            icon,
                            title,
                            text,
                            Vec::<String>::new(),
                            hints,
                            1400i32,
                        )
                            .to_variant(),
                    ),
                )
                .and_then(|v| v.get::<(u32,)>())
                {
                    replacement = id;
                }
            }
        }
        sock.send(&[1])?;
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn bounded_levels() {
        assert_eq!(level(3, 3, "brightness_up", 1), Some(3));
        assert_eq!(level(7, 0, "keyboard_light_toggle", 1), Some(7));
        assert_eq!(percent(1, 3).as_deref(), Some("33% (1/3)"));
        assert!(level(0, 0, "brightness_cycle", 1).is_none());
        assert!(percent(3, 2).is_none());
    }
}
