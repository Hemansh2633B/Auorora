//! PipeWire Pulse endpoint control only. No PCM streams, server spawning or shell evaluation.
use gio::{glib, prelude::*};
use serde_json::Value;
use std::{cell::Cell, ffi::OsStr, rc::Rc, time::Duration};
type Result<T> = std::result::Result<T, &'static str>;
const DOWN: &str = "PipeWire audio unavailable";
const INVALID: &str = "Invalid audio inventory";
struct Process(gio::Subprocess);
impl Drop for Process {
    fn drop(&mut self) {
        if self.0.identifier().is_some() {
            self.0.force_exit()
        }
    }
}
fn start(args: &[&str]) -> Result<Process> {
    let launcher = gio::SubprocessLauncher::new(
        gio::SubprocessFlags::STDOUT_PIPE | gio::SubprocessFlags::STDERR_SILENCE,
    );
    launcher.setenv("LC_ALL", "C", true);
    launcher.setenv("PULSE_NO_AUTOSPAWN", "1", true);
    let argv = std::iter::once("pactl")
        .chain(args.iter().copied())
        .map(OsStr::new)
        .collect::<Vec<_>>();
    launcher.spawn(&argv).map(Process).map_err(|_| DOWN)
}
async fn command(args: &[&str]) -> Result<Vec<u8>> {
    let p = start(args)?;
    let out = p.0.stdout_pipe().ok_or(DOWN)?;
    glib::future_with_timeout(Duration::from_secs(4), async {
        let mut data = vec![];
        loop {
            let chunk = out
                .read_bytes_future(32768, glib::Priority::DEFAULT)
                .await
                .map_err(|_| DOWN)?;
            if chunk.is_empty() {
                break;
            }
            if data.len() + chunk.len() > 2 * 1024 * 1024 {
                return Err("Audio response exceeds limit");
            }
            data.extend_from_slice(&chunk)
        }
        p.0.wait_check_future().await.map_err(|_| DOWN)?;
        Ok(data)
    })
    .await
    .map_err(|_| "Audio request timed out")?
}
async fn json(args: &[&str]) -> Result<Value> {
    let bytes = command(args).await?;
    gio::spawn_blocking(move || serde_json::from_slice(&bytes))
        .await
        .map_err(|_| INVALID)?
        .map_err(|_| INVALID)
}
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Kind {
    Sink,
    Source,
    Playback,
    Recording,
}
impl Kind {
    pub fn name(self) -> &'static str {
        match self {
            Self::Sink => "sink",
            Self::Source => "source",
            Self::Playback => "sink-input",
            Self::Recording => "source-output",
        }
    }
    fn list(self) -> &'static str {
        match self {
            Self::Sink => "sinks",
            Self::Source => "sources",
            Self::Playback => "sink-inputs",
            Self::Recording => "source-outputs",
        }
    }
}
#[derive(Clone, Debug)]
pub struct Row {
    pub kind: Kind,
    index: u32,
    serial: Option<u64>,
    pub title: String,
    pub percent: Option<u32>,
    pub mute: Option<bool>,
    pub default: bool,
}
impl Row {
    pub fn actionable(&self) -> bool {
        self.serial.is_some()
    }
}
fn parse(kind: Kind, info: &Value, items: &Value) -> Result<Vec<Row>> {
    Ok(items
        .as_array()
        .ok_or(INVALID)?
        .iter()
        .take(128)
        .filter_map(|item| {
            let index = item["index"].as_u64()?.try_into().ok()?;
            let props = &item["properties"];
            let serial = &props["object.serial"];
            let serial = serial.as_u64().or_else(|| serial.as_str()?.parse().ok());
            let name = item["name"].as_str();
            let title = props["application.name"]
                .as_str()
                .or_else(|| item["description"].as_str())
                .or(name)
                .map(super::clean)
                .unwrap_or_else(|| format!("Stream {index}"));
            let pct = item["volume"].as_object().and_then(|v| {
                if v.is_empty() || v.len() > 256 {
                    return None;
                }
                let sum = v
                    .values()
                    .try_fold(0u64, |acc, c| acc.checked_add(c["value"].as_u64()?))?;
                Some((sum as f64 / v.len() as f64 / 65536. * 100.).round() as u32)
            });
            Some(Row {
                kind,
                index,
                serial,
                title,
                percent: pct,
                mute: item["mute"].as_bool(),
                default: name.is_some_and(|n| {
                    !n.is_empty()
                        && Some(n) == info[format!("default_{}_name", kind.name())].as_str()
                }),
            })
        })
        .collect())
}
pub async fn snapshot(compact: bool) -> Result<Vec<Row>> {
    let info = json(&["-f", "json", "info"]).await?;
    if !info["server_name"]
        .as_str()
        .is_some_and(|v| v.to_ascii_lowercase().contains("pipewire"))
    {
        return Err(DOWN);
    }
    let mut rows = vec![];
    for kind in [Kind::Sink, Kind::Source, Kind::Playback, Kind::Recording] {
        if compact && kind != Kind::Sink {
            break;
        }
        let items = json(&["-f", "json", "list", kind.list()]).await?;
        rows.extend(parse(kind, &info, &items)?)
    }
    Ok(rows)
}
#[derive(Clone, Copy)]
pub enum Action {
    Volume(u32),
    Mute(bool),
    Default,
}
async fn apply(row: &Row, op: Action, current: impl Fn() -> bool) -> Result<()> {
    if !current() || row.serial.is_none() {
        return Err("Audio object changed");
    }
    let rows = snapshot(false).await?;
    if !current()
        || !rows
            .iter()
            .any(|r| r.kind == row.kind && r.index == row.index && r.serial == row.serial)
    {
        return Err("Audio object changed");
    }
    let idx = row.index.to_string();
    let kind = row.kind.name();
    match op {
        Action::Volume(p) if p <= 100 => {
            command(&[&format!("set-{kind}-volume"), &idx, &format!("{p}%")]).await?
        }
        Action::Mute(m) => {
            command(&[&format!("set-{kind}-mute"), &idx, if m { "1" } else { "0" }]).await?
        }
        Action::Default if matches!(row.kind, Kind::Sink | Kind::Source) => {
            command(&[&format!("set-default-{kind}"), &idx]).await?
        }
        _ => return Err("Unsupported audio operation"),
    };
    Ok(())
}
struct Job(glib::JoinHandle<()>);
impl Drop for Job {
    fn drop(&mut self) {
        self.0.abort()
    }
}
#[derive(Clone)]
pub struct Ticket {
    generation: u64,
    clock: Rc<Cell<u64>>,
    busy: Rc<Cell<bool>>,
    refresh: async_channel::Sender<()>,
}
impl Ticket {
    pub async fn invoke(&self, row: &Row, op: Action) -> Result<()> {
        if self.clock.get() != self.generation || self.busy.replace(true) {
            return Err("Audio object changed or busy");
        }
        struct Release(Rc<Cell<bool>>);
        impl Drop for Release {
            fn drop(&mut self) {
                self.0.set(false)
            }
        }
        let _release = Release(self.busy.clone());
        let r = apply(row, op, || self.generation == self.clock.get()).await;
        let _ = self.refresh.try_send(());
        r
    }
}
pub struct Mixer {
    _monitor: Job,
    clock: Rc<Cell<u64>>,
}
impl Drop for Mixer {
    fn drop(&mut self) {
        self.clock.set(self.clock.get().wrapping_add(1))
    }
}
pub fn monitor(compact: bool, update: impl Fn(Result<Vec<Row>>, Ticket) + 'static) -> Mixer {
    let clock = Rc::new(Cell::new(0u64));
    let epoch = clock.clone();
    let task = glib::spawn_future_local(async move {
        let mut delay = 1;
        let busy = Rc::new(Cell::new(false));
        loop {
            let (tx, rx) = async_channel::bounded(1);
            let permit = || Ticket {
                generation: epoch.get(),
                clock: epoch.clone(),
                busy: busy.clone(),
                refresh: tx.clone(),
            };
            if let Ok(child) = start(&["subscribe"]) {
                if let Some(stream) = child.0.stdout_pipe() {
                    let events = tx.clone();
                    let alive = Rc::new(Cell::new(true));
                    let connected = alive.clone();
                    let serial = epoch.clone();
                    let _listen = Job(glib::spawn_future_local(async move {
                        let mut line = Vec::new();
                        'read: while let Ok(chunk) = stream
                            .read_bytes_future(4096, glib::Priority::DEFAULT)
                            .await
                        {
                            if chunk.is_empty() {
                                break;
                            }
                            for b in chunk.iter() {
                                if *b == b'\n' {
                                    if std::str::from_utf8(&line).is_ok_and(|s| {
                                        [
                                            " on sink ",
                                            " on source ",
                                            " on server ",
                                            " on sink-input ",
                                            " on source-output ",
                                        ]
                                        .iter()
                                        .any(|kind| s.contains(kind))
                                    }) {
                                        serial.set(serial.get().wrapping_add(1));
                                        let _ = events.try_send(());
                                    }
                                    line.clear()
                                } else if line.len() < 4096 {
                                    line.push(*b)
                                } else {
                                    break 'read;
                                }
                            }
                        }
                        connected.set(false);
                        serial.set(serial.get().wrapping_add(1));
                        let _ = events.try_send(());
                    }));
                    let _ = tx.try_send(());
                    while alive.get() && rx.recv().await.is_ok() {
                        glib::timeout_future(Duration::from_millis(150)).await;
                        let _ = rx.try_recv();
                        if !alive.get() {
                            break;
                        }
                        let generation = epoch.get();
                        match snapshot(compact).await {
                            Ok(rows) if alive.get() && generation == epoch.get() => {
                                epoch.set(epoch.get().wrapping_add(1));
                                update(Ok(rows), permit());
                                delay = 1
                            }
                            Ok(_) => (),
                            Err(_) => break,
                        }
                    }
                }
            }
            epoch.set(epoch.get().wrapping_add(1));
            update(Err(DOWN), permit());
            glib::timeout_future(Duration::from_secs(delay)).await;
            delay = (delay * 2).min(30);
        }
    });
    Mixer {
        _monitor: Job(task),
        clock,
    }
}
/// Same identity-checked PipeWire-Pulse path as Settings. Read the default
/// endpoint again after the write; never publish the requested value as telemetry.
pub async fn hotkey(name: &str) -> Result<String> {
    let kind = if name == "mic_mute" {
        Kind::Source
    } else {
        Kind::Sink
    };
    let target = snapshot(kind == Kind::Sink)
        .await?
        .into_iter()
        .find(|r| r.kind == kind && r.default && r.actionable())
        .ok_or(DOWN)?;
    let op = match name {
        "volume_up" => Action::Volume(target.percent.ok_or(DOWN)?.saturating_add(5).min(100)),
        "volume_down" => Action::Volume(target.percent.ok_or(DOWN)?.saturating_sub(5).min(100)),
        "mute" | "mic_mute" => Action::Mute(!target.mute.ok_or(DOWN)?),
        _ => return Err(INVALID),
    };
    apply(&target, op, || true).await?;
    let r = snapshot(kind == Kind::Sink)
        .await?
        .into_iter()
        .find(|r| {
            r.kind == kind && r.default && r.index == target.index && r.serial == target.serial
        })
        .ok_or(DOWN)?;
    Ok(if r.mute.ok_or(DOWN)? {
        "Muted".into()
    } else {
        format!("{}%", r.percent.ok_or(DOWN)?)
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn stale_and_unknown_are_not_volume_zero() {
        let item = serde_json::json!([{"index":1,"name":"fixture","properties":{}}]);
        let rows = parse(Kind::Sink, &serde_json::json!({}), &item).unwrap();
        assert_eq!(rows[0].percent, None);
        assert!(!rows[0].actionable());
        assert!(!rows[0].default);
    }
}
