//! One supervisor invocation per login. A submitted application is not a live PID.
use super::*;
use futures_util::{stream::FuturesUnordered, StreamExt};
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};
const SD: &str = "org.freedesktop.systemd1";
const MANAGER: &str = "/org/freedesktop/systemd1";
const SYSTEM: &str = "org.freedesktop.systemd1.Manager";
const UNIT: &str = "org.freedesktop.systemd1.Unit";
#[derive(Serialize, Deserialize, Default)]
pub struct Report {
    pub entries: BTreeMap<String, Record>,
    pub enumeration_us: u128,
    pub shell_ready_ms: Option<u128>,
    pub phase_ms: [u128; 3],
    #[serde(default)]
    pub direct_children_spawned: usize,
    #[serde(default)]
    pub peak_tracked_children: usize,
    #[serde(default)]
    pub worker_peak_rss_kib: Option<u64>,
    pub complete: bool,
}
#[derive(Serialize, Deserialize)]
pub struct Record {
    pub backend: String,
    pub state: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ordering_note: Option<String>,
    pub dispatch_us: u128,
    pub timestamp_ms: u128,
}
impl Record {
    pub fn is_failure(&self) -> bool {
        !matches!(
            self.state.as_str(),
            "pending"
                | "dispatching"
                | "cancelled"
                | "exited"
                | "running"
                | "condition-false"
                | "submitted"
                | "started"
                | "job-submitted"
                | "already-handled"
                | "external-target"
                | "other-graphical-session"
                | "hidden"
                | "desktop-filtered"
        )
    }
}
fn record(backend: &str, state: &str) -> Record {
    Record {
        backend: backend.into(),
        state: state.into(),
        ordering_note: None,
        dispatch_us: 0,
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
/// Taken before the compositor starts. systemd's *TimestampMonotonic values
/// and g_get_monotonic_time are microseconds on CLOCK_MONOTONIC on Linux.
pub fn begin_login() -> io::Result<()> {
    if rustix::process::geteuid().is_root() {
        return Err(invalid());
    }
    writeln!(
        File::create_new(state_dir()?.join("login.start"))?,
        "{}",
        glib::monotonic_time()
    )
}
const ADMISSION: &str = "startup-admission";
const SKIP: &str = "skip";

/// This is a one-login decision, independent of any next-login Hidden mask.
/// create() publishes the full request without replacing a winning admission.
pub fn skip_pending(id: &str) -> io::Result<()> {
    if rustix::process::geteuid().is_root() {
        return Err(invalid());
    }
    let report = Report::read()?;
    match report.entries.get(id).map(|r| r.state.as_str()) {
        Some("cancelled") => return Ok(()),
        Some("pending") => (),
        Some(_) => {
            return Err(io::Error::other(
                "Entry is no longer pending; nothing was stopped",
            ))
        }
        None => return Err(io::Error::other("Unknown entry in this login")),
    }
    let d = opened(&state_dir()?.join(ADMISSION), true)?;
    create(&d, id, SKIP)
        .map_err(|_| io::Error::other("Could not reserve the pending entry; refresh its status"))
}

// Both sides contend for the same filename. There is no check-then-launch
// window, PID signalling, service cancellation or durable preference change.
fn admit(dir: &File, id: &str) -> Result<(), &'static str> {
    match rfs::openat(
        dir,
        id,
        OFlags::CREATE | OFlags::EXCL | OFlags::WRONLY | OFlags::CLOEXEC | OFlags::NOFOLLOW,
        Mode::from_bits_truncate(0o600),
    ) {
        Ok(_) => Ok(()),
        Err(rustix::io::Errno::EXIST) if read_entry(dir, id).is_ok_and(|s| s == SKIP) => {
            Err("cancelled")
        }
        _ => Err("admission-unavailable"),
    }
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
        let mut report: Self = serde_json::from_reader(f.take(1024 * 1024))?;
        if let Ok(dir) = opened(&state_dir()?.join(ADMISSION), true) {
            for (id, r) in report
                .entries
                .iter_mut()
                .filter(|(_, r)| r.state == "pending")
            {
                if Path::new(id).file_name() != Some(id.as_ref()) {
                    continue;
                }
                if let Ok(s) = read_entry(&dir, id) {
                    r.state = if s == SKIP {
                        "cancelled"
                    } else {
                        "dispatching"
                    }
                    .into();
                }
            }
        }
        if let Ok(data) = read_entry(&d, "children.json") {
            if let Ok(states) = serde_json::from_str::<BTreeMap<String, String>>(&data) {
                for (id, state) in states {
                    if let Some(r) = report.entries.get_mut(&id) {
                        r.state = state
                    }
                }
            }
        }
        Ok(report)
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
    for (i, b) in stem(id).bytes().enumerate() {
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
fn generated(dict: &glib::VariantDict) -> bool {
    let path = PathBuf::from(value(dict, "FragmentPath"));
    let Some(runtime) = env::var_os("XDG_RUNTIME_DIR").map(PathBuf::from) else {
        return false;
    };
    ["generator", "generator.early", "generator.late"]
        .iter()
        .any(|s| path.parent() == Some(runtime.join("systemd").join(s).as_path()))
}
async fn dispatch(
    bus: &gio::DBusConnection,
    manager: bool,
    e: &Entry,
    children: &Children,
) -> Record {
    if manager {
        let name = unit_name(&e.id);
        match properties(bus, &name).await {
            Err(()) => return record("systemd", "ownership-unknown"),
            Ok(Some(props)) if value(&props, "LoadState") != "not-found" => {
                if !generated(&props)
                    || value(&props, "LoadState") != "loaded"
                    || value(&props, "SourcePath") != e.path.to_string_lossy()
                    || props.lookup::<bool>("NeedDaemonReload").ok().flatten() != Some(false)
                {
                    return record("systemd", "unit-unavailable-or-stale");
                }
                let state = value(&props, "ActiveState");
                let Some(previous) = props
                    .lookup::<u64>("InactiveExitTimestampMonotonic")
                    .ok()
                    .flatten()
                else {
                    return record("systemd", "ownership-unknown");
                };
                // A lingering user manager can retain an inactive (or failed)
                // service from yesterday. That is not an attempt at this login.
                let prior_login =
                    previous != 0 && children.login_start.is_some_and(|t| previous < t);
                if state == "failed" && !prior_login {
                    return record("systemd", "unit-failed");
                }
                if !matches!(state.as_str(), "inactive" | "failed") || previous != 0 && !prior_login
                {
                    return record("systemd", "already-handled");
                }
                if !children.target_ready.get() {
                    return record("systemd", "session-target-unavailable");
                }
                // This supervisor never pulls in the XDG target. Choose exactly
                // one route before dispatch; never fall back after StartUnit or Activate.
                if !e.dbus {
                    return start_generated(bus, &name, previous).await;
                }
            }
            _ => (),
        }
    }
    if e.submit(children).await.is_ok() {
        record("aurora", "submitted")
    } else {
        record("aurora", "launch-failed")
    }
}
async fn start_generated(bus: &gio::DBusConnection, name: &str, previous: u64) -> Record {
    if call(
        bus,
        SD,
        MANAGER,
        SYSTEM,
        "StartUnit",
        (name, "fail").to_variant(),
    )
    .await
    .is_err()
    {
        return record("systemd", "launch-failed");
    }
    // Job submission alone doesn't prove Exec succeeded. Bound the phase
    // barrier; never wait for the app's lifetime, nor retry an ambiguous start.
    let outcome = glib::future_with_timeout(Duration::from_secs(3), async {
        loop {
            match properties(bus, name).await {
                Ok(Some(p)) => match value(&p, "ActiveState").as_str() {
                    "active" => return "started",
                    "failed"
                        if previous == 0
                            || p.lookup::<u64>("InactiveExitTimestampMonotonic")
                                .ok()
                                .flatten()
                                .is_some_and(|t| t > previous) =>
                    {
                        return "unit-failed"
                    }
                    "inactive"
                        if p.lookup::<u64>("InactiveExitTimestampMonotonic")
                            .ok()
                            .flatten()
                            .unwrap_or(0)
                            > previous =>
                    {
                        return "exited"
                    }
                    _ => (),
                },
                Ok(None) => return "job-submitted",
                Err(()) => return "job-unknown",
            }
            glib::timeout_future(Duration::from_millis(80)).await
        }
    })
    .await
    .unwrap_or("job-submitted");
    record("systemd", outcome)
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
async fn execute(
    entries: Vec<Entry>,
    rep: &mut Report,
    dir: &Path,
    children: &Children,
) -> io::Result<()> {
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
    let mut defer = None;
    if let (Some(b), Some(true)) = (&bus, manager) {
        for (name, reason) in [
            ("xdg-desktop-autostart.target", "external-target"),
            ("graphical-session.target", "other-graphical-session"),
        ] {
            match properties(b, name).await {
                Ok(Some(p)) if value(&p, "ActiveState") != "inactive" => {
                    defer = Some(reason);
                    break;
                }
                Err(()) => {
                    defer = Some("ownership-unknown");
                    break;
                }
                _ => (),
            }
        }
    }
    let env_ready = match (&bus, manager) {
        (Some(b), Some(m)) if defer.is_none() => update_environment(b, m).await.is_ok(),
        _ => false,
    };
    if let (Some(b), Some(true), true) = (&bus, manager, env_ready) {
        // Unique, non-enabled instance. Stopping it releases the dependency on
        // graphical-session.target; systemd owns generated PartOf= services.
        let instance = dir.file_name().and_then(|s| s.to_str()).filter(|s| {
            s.len() <= 100
                && s.bytes()
                    .all(|b| b.is_ascii_alphanumeric() || b".-_".contains(&b))
        });
        if let Some(instance) = instance {
            let name = format!("aurora-login@{instance}.target");
            // Retain the unique cleanup address before yielding: SIGTERM or a lost
            // reply can race systemd accepting the job. This is not launch authority.
            children.target.replace(Some((b.clone(), name.clone())));
            if call(
                b,
                SD,
                MANAGER,
                SYSTEM,
                "StartUnit",
                (&name, "fail").to_variant(),
            )
            .await
            .is_ok()
            {
                children.target_ready.set(true);
            }
        }
    }
    let limit = env::var("AURORA_AUTOSTART_CONCURRENCY")
        .ok()
        .and_then(|v| v.parse::<usize>().ok())
        .unwrap_or(3)
        .clamp(1, 8);
    let mut total = 0;
    for phase in 0..3 {
        let t = Instant::now();
        let items: Vec<_> = entries
            .iter()
            .filter(|e| e.phase == phase && e.decision == "eligible")
            .collect();
        let indices: BTreeMap<_, _> = items
            .iter()
            .enumerate()
            .filter_map(|(i, e)| Some((e.id.strip_suffix(".desktop")?, i)))
            .collect();
        let parent: Vec<_> = items
            .iter()
            .map(|e| indices.get(e.after.as_str()).copied())
            .collect();
        let mut dependents = vec![Vec::new(); items.len()];
        let mut ready = BTreeSet::new();
        let mut waiting: BTreeSet<_> = (0..items.len()).collect();
        for (i, p) in parent.iter().enumerate() {
            if let Some(p) = *p {
                dependents[p].push(i)
            } else {
                ready.insert(i);
            }
        }
        let mut work = FuturesUnordered::new();
        while !waiting.is_empty() || !work.is_empty() {
            let mut cycle_break = None;
            if ready.is_empty() && work.is_empty() {
                // All remaining nodes are blocked. Follow the single predecessor
                // links to an actual cycle: its downstream clients must still wait.
                let mut i = *waiting.first().expect("blocked phase has waiting entries");
                let mut visited = BTreeSet::new();
                while visited.insert(i) {
                    i = parent[i].expect("blocked entry has predecessor");
                }
                ready.insert(i);
                cycle_break = Some(i);
            }
            while work.len() < limit {
                let Some(i) = ready.pop_first() else { break };
                waiting.remove(&i);
                let e = items[i];
                let bus = bus.as_ref();
                let capped = total >= 128;
                total += 1;
                let note = if cycle_break == Some(i) {
                    Some("cycle-ordering-hint-ignored")
                } else if parent[i].is_none() && !e.after.is_empty() {
                    Some("no-eligible-same-phase-predecessor")
                } else {
                    None
                };
                work.push(async move {
                    let start = Instant::now();
                    let mut r = if let Some(reason) = defer {
                        record("systemd", reason)
                    } else {
                        match (bus, manager) {
                            (None, _) => record("none", "bus-unavailable"),
                            (_, None) => record("none", "ownership-unknown"),
                            _ if !env_ready => record("none", "activation-environment-failed"),
                            _ if capped => record("aurora", "session-budget"),
                            (Some(b), Some(m)) => match admit(&children.admission, &e.id) {
                                Ok(()) => dispatch(b, m, e, children).await,
                                Err(reason) => record("aurora", reason),
                            },
                        }
                    };
                    r.ordering_note = note.map(str::to_owned);
                    r.dispatch_us = start.elapsed().as_micros();
                    (i, r)
                });
            }
            if let Some((i, r)) = work.next().await {
                rep.entries.insert(items[i].id.clone(), r);
                rep.direct_children_spawned = children.spawned.get();
                rep.peak_tracked_children = children.peak.get();
                rep.save(dir)?;
                for &j in &dependents[i] {
                    if waiting.contains(&j) {
                        ready.insert(j);
                    }
                }
            }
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
    fs::create_dir(dir.join(ADMISSION))?;
    let admission = opened(&dir.join(ADMISSION), true)?;
    let t = Instant::now();
    let entries = discover()?;
    let mut rep = Report {
        enumeration_us: t.elapsed().as_micros(),
        shell_ready_ms: (|| {
            let start = fs::metadata(dir.join("login.start"))
                .ok()?
                .modified()
                .ok()?;
            let end = fs::metadata(dir.join("shell.ready"))
                .ok()?
                .modified()
                .ok()?;
            end.duration_since(start).ok().map(|d| d.as_millis())
        })(),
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
    let children = Children::new(dir.clone(), admission);
    glib::MainContext::default().block_on(async {
        let work = async {
            execute(entries, &mut rep, &dir, &children).await?;
            rep.complete = true;
            rep.worker_peak_rss_kib = fs::read_to_string("/proc/self/status").ok().and_then(|s| {
                s.lines().find_map(|l| {
                    l.strip_prefix("VmHWM:")?
                        .split_whitespace()
                        .next()?
                        .parse()
                        .ok()
                })
            });
            rep.save(&dir)?;
            std::future::pending::<()>().await;
            Ok(())
        };
        let rc = match futures_util::future::select(Box::pin(work), glib::unix_signal_future(15))
            .await
        {
            futures_util::future::Either::Left((r, _)) => r,
            _ => Ok(()),
        };
        let shutdown = Instant::now();
        {
            children.signal(rustix::process::Signal::TERM);
            glib::timeout_future(Duration::from_millis(300)).await;
            children.signal(rustix::process::Signal::KILL)
        }
        let owned = children.target.take();
        if let Some((bus, unit)) = owned {
            let _ = call(
                &bus,
                SD,
                MANAGER,
                SYSTEM,
                "StopUnit",
                (unit, "fail").to_variant(),
            )
            .await;
        }
        eprintln!("autostart_shutdown_ms={}", shutdown.elapsed().as_millis());
        rc
    })
}

/// Called by shell clients after the background is configured for rendering.
pub fn shell_ready() {
    static ONCE: std::sync::Once = std::sync::Once::new();
    ONCE.call_once(|| {
        if let Ok(dir) = state_dir() {
            let _ = File::create_new(dir.join("shell.ready"));
        }
    });
}

#[derive(Clone)]
pub(crate) struct Children {
    dir: PathBuf,
    spawned: std::cell::Cell<usize>,
    peak: std::cell::Cell<usize>,
    admission: std::rc::Rc<File>,
    login_start: Option<u64>,
    target_ready: std::cell::Cell<bool>,
    handles: std::rc::Rc<std::cell::RefCell<BTreeMap<String, rustix::fd::OwnedFd>>>,
    target: std::cell::RefCell<Option<(gio::DBusConnection, String)>>,
    states: std::rc::Rc<std::cell::RefCell<BTreeMap<String, String>>>,
}
impl Children {
    fn new(dir: PathBuf, admission: File) -> Self {
        let login_start = opened(&dir, true)
            .ok()
            .and_then(|f| read_entry(&f, "login.start").ok())
            .and_then(|s| s.trim().parse::<u64>().ok())
            .filter(|t| *t > 0 && *t <= glib::monotonic_time() as u64);
        Self {
            dir,
            spawned: Default::default(),
            peak: Default::default(),
            admission: std::rc::Rc::new(admission),
            login_start,
            target_ready: Default::default(),
            handles: Default::default(),
            target: Default::default(),
            states: Default::default(),
        }
    }
    fn set(&self, id: &str, state: &str) {
        self.states.borrow_mut().insert(id.into(), state.into());
        let _ = (|| -> io::Result<()> {
            let f = tempfile::NamedTempFile::new_in(&self.dir)?;
            serde_json::to_writer(f.as_file(), &*self.states.borrow())?;
            f.persist(self.dir.join("children.json"))?;
            Ok(())
        })();
    }
    pub(super) fn track(&self, id: &str, pid: glib::Pid) {
        use rustix::process::{pidfd_open, Pid, PidfdFlags};
        self.spawned.set(self.spawned.get() + 1);
        if let Some(fd) = Pid::from_raw(pid.0).and_then(|p| pidfd_open(p, PidfdFlags::empty()).ok())
        {
            self.handles.borrow_mut().insert(id.into(), fd);
            self.peak
                .set(self.peak.get().max(self.handles.borrow().len()));
            self.set(id, "running")
        }
        let this = self.clone();
        let id = id.to_owned();
        glib::child_watch_add_local(pid, move |_, status| {
            this.handles.borrow_mut().remove(&id);
            this.set(
                &id,
                if status == 0 {
                    "exited"
                } else {
                    "exited-nonzero"
                },
            )
        });
    }
    fn signal(&self, sig: rustix::process::Signal) {
        for fd in self.handles.borrow().values() {
            let _ = rustix::process::pidfd_send_signal(fd, sig);
        }
    }
}
async fn update_environment(bus: &gio::DBusConnection, manager: bool) -> Result<(), ()> {
    let mut vars = BTreeMap::<String, String>::new();
    for key in [
        "XDG_RUNTIME_DIR",
        "WAYLAND_DISPLAY",
        "XDG_CURRENT_DESKTOP",
        "XDG_SESSION_TYPE",
        "XDG_SESSION_DESKTOP",
        "XDG_CONFIG_HOME",
        "XDG_CONFIG_DIRS",
        "XDG_DATA_DIRS",
        "XDG_STATE_HOME",
        "XDG_DATA_HOME",
        "PATH",
        "AURORA_SESSION_STATE",
        "DISPLAY",
        "XAUTHORITY",
    ] {
        if let Ok(v) = env::var(key) {
            vars.insert(key.into(), v);
        }
    }
    // An unset base-dir variable is meaningful. A persistent user manager
    // must not keep a non-default location imported by a previous login.
    for key in [
        "XDG_CONFIG_HOME",
        "XDG_CONFIG_DIRS",
        "XDG_DATA_HOME",
        "XDG_DATA_DIRS",
        "XDG_STATE_HOME",
        "DISPLAY",
        "XAUTHORITY",
    ] {
        vars.entry(key.into()).or_default();
    }
    call(
        bus,
        "org.freedesktop.DBus",
        "/org/freedesktop/DBus",
        "org.freedesktop.DBus",
        "UpdateActivationEnvironment",
        (&vars,).to_variant(),
    )
    .await
    .map_err(|_| ())?;
    if manager {
        let vars: Vec<String> = vars.into_iter().map(|(k, v)| format!("{k}={v}")).collect();
        call(
            bus,
            SD,
            MANAGER,
            SYSTEM,
            "SetEnvironment",
            (vars,).to_variant(),
        )
        .await
        .map_err(|_| ())?;
    }
    Ok(())
}
