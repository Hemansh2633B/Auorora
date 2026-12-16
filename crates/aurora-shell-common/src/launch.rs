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
/// The SCTK worker is not a GDK display client. For a no-document launch into
/// an existing or bus-activated application, send the specified platform data
/// directly. Keep all document/Flatpak export and Exec handling inside GIO.
/// Never try Exec after an ambiguous Activate result.
pub async fn from_worker(
    id: &str,
    files: &[gio::File],
    xstartup: Option<&str>,
) -> Result<(), String> {
    if files.is_empty() {
        let entry = apps::lookup(id).ok_or("Application is no longer registered")?;
        if entry.dbus_activatable && entry.startup_notify {
            let name = entry
                .path()
                .file_stem()
                .and_then(|s| s.to_str())
                .filter(|s| !s.starts_with(':') && gio::dbus_is_name(s));
            let grant = std::env::var("XDG_ACTIVATION_TOKEN")
                .ok()
                .filter(|s| !s.is_empty() && s.len() <= 4096);
            if let Some(name) = name.filter(|_| grant.is_some() || xstartup.is_some()) {
                activate(name, grant.as_deref(), xstartup).await?;
                return Ok(());
            }
        }
    }
    if let Some(seq) = xstartup {
        let ctx = gio::AppLaunchContext::new();
        ctx.setenv("DESKTOP_STARTUP_ID", seq);
        open_with_context(id, files, Some(&ctx)).await
    } else {
        open(id, files).await
    }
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
    submit(&app, files, context).await
}
pub(crate) async fn submit(
    app: &gio::DesktopAppInfo,
    files: &[gio::File],
    context: Option<&gio::AppLaunchContext>,
) -> Result<(), String> {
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

pub(crate) async fn activate(
    name: &str,
    grant: Option<&str>,
    xstartup: Option<&str>,
) -> Result<(), String> {
    let bus = glib::future_with_timeout(
        std::time::Duration::from_secs(2),
        gio::bus_get_future(gio::BusType::Session),
    )
    .await
    .map_err(|_| "Session bus timed out")?
    .map_err(|_| "Session bus unavailable")?;
    let path = format!("/{}", name.replace('.', "/").replace('-', "_"));
    let data = glib::VariantDict::new(None);
    if let Some(grant) = grant {
        data.insert("activation-token", grant);
    }
    if let Some(seq) = xstartup {
        data.insert("desktop-startup-id", seq);
    }
    bus.call_future(
        Some(name),
        &path,
        "org.freedesktop.Application",
        "Activate",
        Some(&glib::Variant::tuple_from_iter([data.end()])),
        Some(glib::VariantTy::UNIT),
        gio::DBusCallFlags::NONE,
        15000,
    )
    .await
    .map_err(|_| "Application activation failed")?;
    Ok(())
}

/// GIO owns Exec parsing, Path and Terminal handling. Block SIGCHLD reaping
/// until the supervisor has acquired a pidfd; never infer ownership from argv.
pub(crate) fn submit_child(
    app: &gio::DesktopAppInfo,
    mut observe: impl FnMut(glib::Pid),
) -> Result<(), String> {
    let devnull = || {
        std::fs::OpenOptions::new()
            .read(true)
            .write(true)
            .open("/dev/null")
            .map_err(|_| "stdio unavailable")
    };
    app.launch_uris_as_manager_with_fds(
        &[],
        None::<&gio::AppLaunchContext>,
        glib::SpawnFlags::SEARCH_PATH | glib::SpawnFlags::DO_NOT_REAP_CHILD,
        None,
        Some(&mut |_, pid| observe(pid)),
        &mut devnull()?,
        &mut devnull()?,
        &mut devnull()?,
    )
    .map_err(|_| "application launch failed".into())
}
