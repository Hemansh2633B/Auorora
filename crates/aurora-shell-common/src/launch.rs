//! GIO is the execution and MIME engine. Preserve the installed filename:
//! loading detached keyfile text loses the identity needed for D-Bus activation.
use crate::apps;
use gio::{glib, prelude::*};

pub fn registered(id: &str) -> Option<gio::DesktopAppInfo> {
    apps::lookup(id)?.desktop_info()
}
pub fn handlers(mime: &str) -> Vec<gio::AppInfo> {
    let registry = apps::registered_ids();
    gio::AppInfo::all_for_type(mime)
        .into_iter()
        .filter(|a| a.id().is_some_and(|id| registry.contains(id.as_str())))
        .take(128)
        .collect()
}
pub async fn open(id: &str, files: &[gio::File]) -> Result<(), String> {
    open_with_context(id, files, None).await
}
pub async fn open_with_context(
    id: &str,
    files: &[gio::File],
    context: Option<&gio::AppLaunchContext>,
) -> Result<(), String> {
    if files.len() > 256 {
        return Err("Too many launch targets".into());
    }
    let app = registered(id).ok_or("Application is no longer registered")?;
    let uris = files.iter().map(|f| f.uri()).collect::<Vec<_>>();
    let refs = uris.iter().map(|u| u.as_str()).collect::<Vec<_>>();
    glib::future_with_timeout(
        std::time::Duration::from_secs(15),
        app.launch_uris_future(&refs, context),
    )
    .await
    .map_err(|_| "Application activation timed out")?
    .map_err(|_| "Application activation failed".into())
}

/// Dispatch an advertised, validated desktop action. GIO has no per-action
/// success result. Flushing means submitted, not that a window opened.
pub async fn desktop_action(
    id: &str,
    key: &str,
    context: Option<&gio::AppLaunchContext>,
) -> Result<(), String> {
    let bus = glib::future_with_timeout(
        std::time::Duration::from_secs(2),
        gio::bus_get_future(gio::BusType::Session),
    )
    .await
    .map_err(|_| "Session bus timed out")?
    .map_err(|_| "Session bus unavailable")?;
    let entry = apps::lookup(id).ok_or("Application is no longer registered")?;
    let app = entry.desktop_info().ok_or("Desktop entry unavailable")?;
    if !entry.actions.iter().any(|a| a == key)
        || !app.list_actions().iter().any(|a| a.as_str() == key)
    {
        return Err("Desktop action unavailable".into());
    }
    app.launch_action(key, context);
    glib::future_with_timeout(std::time::Duration::from_secs(2), bus.flush_future())
        .await
        .map_err(|_| "Desktop action flush timed out")?
        .map_err(|_| "Desktop action flush failed".into())
}
