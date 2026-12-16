//! One-shot observation, not another daemon or an authorization decision.
use gio::{glib, prelude::*};
use serde_json::{json, Map, Value};
use std::time::Duration;
const FRONT: &str = "org.freedesktop.portal.Desktop";
const ROOT: &str = "/org/freedesktop/portal/desktop";
async fn get(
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
        500,
    )
    .await
    .ok()
}
pub async fn observe() -> Value {
    let mut report = json!({"schema":1,"uri_schemes_advertised":gio::Vfs::default().supported_uri_schemes().iter().map(|s|s.as_str()).collect::<Vec<_>>(),"session_bus":"unavailable"});
    let Ok(Ok(bus)) = glib::future_with_timeout(
        Duration::from_secs(2),
        gio::bus_get_future(gio::BusType::Session),
    )
    .await
    else {
        return report;
    };
    let db = "org.freedesktop.DBus";
    let path = "/org/freedesktop/DBus";
    let Some((names,)) = get(&bus, db, path, db, "ListNames", None)
        .await
        .and_then(|v| v.get::<(Vec<String>,)>())
    else {
        return report;
    };
    report["session_bus"] = json!("reachable");
    report["mpris_named_players"] = json!(names
        .iter()
        .filter(|n| n.starts_with("org.mpris.MediaPlayer2."))
        .count());
    let mut owners = Map::new();
    for name in [
        FRONT,
        "org.freedesktop.Notifications",
        "org.kde.StatusNotifierWatcher",
        "org.freedesktop.secrets",
        "org.kde.kglobalaccel",
    ] {
        owners.insert(name.into(), json!(names.iter().any(|n| n == name)));
    }
    report["owned_session_names"] = owners.into();
    if names.iter().any(|n| n == FRONT) {
        if let Some((owner,)) = get(
            &bus,
            db,
            path,
            db,
            "GetNameOwner",
            Some(&(FRONT,).to_variant()),
        )
        .await
        .and_then(|v| v.get::<(String,)>())
        {
            let mut versions = Map::new();
            for iface in [
                "FileChooser",
                "OpenURI",
                "Settings",
                "Screenshot",
                "ScreenCast",
                "RemoteDesktop",
                "GlobalShortcuts",
                "Clipboard",
                "Background",
                "Inhibit",
            ] {
                let full = format!("org.freedesktop.portal.{iface}");
                let version = get(
                    &bus,
                    &owner,
                    ROOT,
                    "org.freedesktop.DBus.Properties",
                    "Get",
                    Some(&(full, "version").to_variant()),
                )
                .await
                .and_then(|v| v.get::<(glib::Variant,)>())
                .and_then(|(n,)| n.get::<u32>());
                versions.insert(iface.into(), json!(version));
            }
            // Don't publish the vanished frontend's versions for its replacement.
            if get(
                &bus,
                db,
                path,
                db,
                "GetNameOwner",
                Some(&(FRONT,).to_variant()),
            )
            .await
            .and_then(|v| v.get::<(String,)>())
                == Some((owner,))
            {
                report["public_portal_versions"] = versions.into();
            }
        }
    }
    report
}
