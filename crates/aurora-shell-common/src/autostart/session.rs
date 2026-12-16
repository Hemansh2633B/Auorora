//! One supervisor invocation per login. A submitted application is not a live PID.
use super::*;
use futures_util::{stream, StreamExt};
use gio::prelude::*;
use serde::{Deserialize, Serialize};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};
const SD: &str = "org.freedesktop.systemd1";
const MANAGER: &str = "/org/freedesktop/systemd1";
const SYSTEM: &str = "org.freedesktop.systemd1.Manager";
const UNIT: &str = "org.freedesktop.systemd1.Unit";
#[derive(Serialize, Deserialize, Default)]
pub struct Report {
    pub entries: BTreeMap<String, Record>,
    pub enumeration_us: u128,
    pub phase_ms: [u128; 3],
    pub complete: bool,
}
#[derive(Serialize, Deserialize)]
pub struct Record {
    pub backend: String,
    pub state: String,
    pub timestamp_ms: u128,
}
fn record(backend: &str, state: &str) -> Record {
    Record {
        backend: backend.into(),
        state: state.into(),
        timestamp_ms: SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default()
            .as_millis(),
    }
}
fn state_dir() -> io::Result<PathBuf> {
    let p = PathBuf::from(env::var_os("AURORA_SESSION_STATE").ok_or_else(invalid)?);
    let runtime = PathBuf::from(env::var_os("XDG_RUNTIME_DIR").ok_or_else(invalid)?);
    if !runtime.is_absolute() || p.parent() != Some(&runtime) {
        return Err(invalid());
    }
    let f = opened(&p, true)?;
    if f.metadata()?.uid() != rustix::process::geteuid().as_raw()
        || f.metadata()?.mode() & 0o077 != 0
    {
        return Err(invalid());
    }
    Ok(p)
}
impl Report {
    pub fn read() -> io::Result<Self> {
        let d = opened(&state_dir()?, true)?;
        let f = File::from(rfs::openat(
            &d,
            "autostart.json",
            OFlags::NOFOLLOW | OFlags::RDONLY | OFlags::NONBLOCK,
            Mode::empty(),
        )?);
        if !f.metadata()?.is_file() {
            return Err(invalid());
        }
        Ok(serde_json::from_reader(f.take(1024 * 1024))?)
    }
    fn save(&self, dir: &Path) -> io::Result<()> {
        let f = tempfile::NamedTempFile::new_in(dir)?;
        serde_json::to_writer(f.as_file(), self)?;
        f.persist(dir.join("autostart.json"))?;
        Ok(())
    }
}
async fn call(
    bus: &gio::DBusConnection,
    dest: &str,
    path: &str,
    iface: &str,
    method: &str,
    args: glib::Variant,
) -> Result<glib::Variant, glib::Error> {
    bus.call_future(
        Some(dest),
        path,
        iface,
        method,
        Some(&args),
        None,
        gio::DBusCallFlags::NO_AUTO_START,
        2500,
    )
    .await
}
fn unit_name(id: &str) -> String {
    let mut out = String::from("app-");
    for (i, b) in id.trim_end_matches(".desktop").bytes().enumerate() {
        if b.is_ascii_alphanumeric() || b == b'_' || b == b':' || b == b'.' && i != 0 {
            out.push(b as char)
        } else {
            use std::fmt::Write;
            write!(out, "\\x{b:02x}").unwrap()
        }
    }
    out.push_str("@autostart.service");
    out
}
async fn properties(
    bus: &gio::DBusConnection,
    name: &str,
) -> Result<Option<glib::VariantDict>, ()> {
    let object = match call(bus, SD, MANAGER, SYSTEM, "LoadUnit", (name,).to_variant()).await {
        Ok(v) => v,
        Err(e) => {
            let n = gio::DBusError::remote_error(&e);
            return if n.as_deref() == Some("org.freedesktop.systemd1.NoSuchUnit") {
                Ok(None)
            } else {
                Err(())
            };
        }
    };
    let (path,) = object.get::<(glib::variant::ObjectPath,)>().ok_or(())?;
    let reply = call(
        bus,
        SD,
        path.as_str(),
        "org.freedesktop.DBus.Properties",
        "GetAll",
        (UNIT,).to_variant(),
    )
    .await
    .map_err(|_| ())?;
    if reply.type_().as_str() != "(a{sv})" {
        return Err(());
    }
    Ok(Some(glib::VariantDict::new(Some(&reply.child_value(0)))))
}
fn value(dict: &glib::VariantDict, k: &str) -> String {
    dict.lookup::<String>(k).ok().flatten().unwrap_or_default()
}
async fn dispatch(bus: &gio::DBusConnection, manager: bool, e: &Entry) -> Record {
    if manager {
        let name = unit_name(&e.id);
        match properties(bus, &name).await {
            Err(()) => return record("systemd", "ownership-unknown"),
            Ok(Some(props)) if value(&props, "LoadState") != "not-found" => {
                if value(&props, "LoadState") != "loaded"
                    || value(&props, "SourcePath") != e.path.to_string_lossy()
                    || props.lookup::<bool>("NeedDaemonReload").ok().flatten() != Some(false)
                {
                    return record("systemd", "unit-unavailable-or-stale");
                }
                if value(&props, "ActiveState") != "inactive"
                    || props
                        .lookup::<u64>("InactiveExitTimestampMonotonic")
                        .ok()
                        .flatten()
                        != Some(0)
                {
                    return record("systemd", "already-handled");
                }
                // Generated units start Exec, not org.freedesktop.Application.Activate.
                if e.dbus {
                    return record("systemd", "unsupported-generated-dbus-activation");
                }
                return match call(
                    bus,
                    SD,
                    MANAGER,
                    SYSTEM,
                    "StartUnit",
                    (name, "fail").to_variant(),
                )
                .await
                {
                    Ok(_) => record("systemd", "job-submitted"),
                    Err(_) => record("systemd", "launch-failed"),
                };
            }
            _ => (),
        }
    }
    if e.submit().await.is_ok() {
        record("aurora", "submitted")
    } else {
        record("aurora", "launch-failed")
    }
}
async fn bus_owner(bus: &gio::DBusConnection) -> Result<bool, ()> {
    call(
        bus,
        "org.freedesktop.DBus",
        "/org/freedesktop/DBus",
        "org.freedesktop.DBus",
        "NameHasOwner",
        (SD,).to_variant(),
    )
    .await
    .map_err(|_| ())?
    .get::<(bool,)>()
    .map(|v| v.0)
    .ok_or(())
}
async fn execute(entries: Vec<Entry>, rep: &mut Report, dir: &Path) -> io::Result<()> {
    let bus = glib::future_with_timeout(
        Duration::from_secs(3),
        gio::bus_get_future(gio::BusType::Session),
    )
    .await
    .ok()
    .and_then(Result::ok);
    let manager = if let Some(b) = &bus {
        bus_owner(b).await.ok()
    } else {
        None
    };
    let external = if manager == Some(true) {
        match properties(bus.as_ref().unwrap(), "xdg-desktop-autostart.target").await {
            Ok(Some(p)) => !matches!(value(&p, "ActiveState").as_str(), "inactive"),
            Ok(None) => false,
            Err(()) => true,
        }
    } else {
        false
    };
    let limit = env::var("AURORA_AUTOSTART_CONCURRENCY")
        .ok()
        .and_then(|v| v.parse::<usize>().ok())
        .unwrap_or(3)
        .clamp(1, 8);
    let mut total = 0;
    for phase in 0..3 {
        let t = Instant::now();
        let mut pending: Vec<_> = entries
            .iter()
            .filter(|e| e.phase == phase && e.decision == "eligible")
            .collect();
        while !pending.is_empty() {
            let mut batch = Vec::new();
            for &e in &pending {
                if batch.len() == limit {
                    break;
                }
                if e.after.is_empty()
                    || !pending
                        .iter()
                        .any(|a| a.id.strip_suffix(".desktop") == Some(&e.after))
                {
                    batch.push(e)
                }
            }
            if batch.is_empty() {
                batch.push(pending[0])
            } // Plasma also breaks cycles rather than deadlocking login.
            pending.retain(|e| !batch.iter().any(|b| b.id == e.id));
            let mut work = stream::iter(batch.into_iter().map(|e| {
                let bus = bus.as_ref();
                let capped = total >= 128;
                total += 1;
                async move {
                    let r = match (bus, manager) {
                        _ if external => record("systemd", "external-target"),
                        _ if capped => record("aurora", "session-budget"),
                        (Some(b), Some(m)) => dispatch(b, m, e).await,
                        _ => record("none", "bus-unavailable"),
                    };
                    (&e.id, r)
                }
            }))
            .buffer_unordered(limit);
            while let Some((id, r)) = work.next().await {
                rep.entries.insert(id.clone(), r);
            }
            rep.save(dir)?;
        }
        rep.phase_ms[phase as usize] = t.elapsed().as_millis();
    }
    Ok(())
}
pub fn run() -> io::Result<()> {
    if rustix::process::geteuid().is_root() {
        return Err(invalid());
    }
    let dir = state_dir()?;
    File::create_new(dir.join("autostart.claim"))?;
    let t = Instant::now();
    let entries = discover()?;
    let mut rep = Report {
        enumeration_us: t.elapsed().as_micros(),
        ..Default::default()
    };
    for e in &entries {
        rep.entries.insert(
            e.id.clone(),
            record(
                "none",
                if e.decision == "eligible" {
                    "pending"
                } else {
                    e.decision
                },
            ),
        );
    }
    rep.save(&dir)?;
    glib::MainContext::default().block_on(execute(entries, &mut rep, &dir))?;
    rep.complete = true;
    rep.save(&dir)
}
