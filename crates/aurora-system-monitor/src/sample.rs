use rustix::process::{pidfd_open, pidfd_send_signal, Pid, PidfdFlags, Signal};
use std::{collections::HashMap, fs, path::Path, time::Instant};
#[derive(Clone, Debug)]
pub struct Proc {
    pub pid: i32,
    pub start: u64,
    pub uid: u32,
    pub name: String,
    pub state: String,
    pub rss: u64,
    pub ticks: u64,
    pub cpu: Option<f64>,
}
fn parse(stat: &str, pid: i32, uid: u32, page: u64) -> Option<Proc> {
    let (head, tail) = stat.rsplit_once(')')?;
    let name = head
        .split_once('(')?
        .1
        .chars()
        .filter(|c| !c.is_control())
        .take(80)
        .collect();
    let mut fields = tail.split_whitespace();
    let state = fields.next()?.to_string();
    let user = fields.nth(10)?.parse::<u64>().ok()?;
    let system = fields.next()?.parse().ok()?;
    let start = fields.nth(6)?.parse().ok()?;
    let resident = fields.nth(1)?.parse::<u64>().ok()?;
    Some(Proc {
        pid,
        start,
        uid,
        name,
        state,
        rss: resident.checked_mul(page)?,
        ticks: user.checked_add(system)?,
        cpu: None,
    })
}
fn process(pid: i32) -> Option<Proc> {
    use std::os::unix::fs::MetadataExt;
    let path = format!("/proc/{pid}");
    let uid = fs::metadata(&path).ok()?.uid();
    parse(
        &fs::read_to_string(format!("{path}/stat")).ok()?,
        pid,
        uid,
        rustix::param::page_size() as u64,
    )
}
/// Bind the signal to an open pidfd first. Then check identity; a PID reused
/// after this check cannot redirect the signal to its replacement.
pub fn signal(p: &Proc, force: bool) -> Result<(), String> {
    let err = || "Process disappeared or identity changed".to_owned();
    if p.uid == 0
        || rustix::process::geteuid() != rustix::process::getuid()
        || p.pid <= 1
        || p.pid == std::process::id() as i32
        || p.uid != rustix::process::getuid().as_raw()
    {
        return Err("Not an owned, manageable process".into());
    }
    let fd = pidfd_open(Pid::from_raw(p.pid).ok_or_else(err)?, PidfdFlags::empty())
        .map_err(|e| e.to_string())?;
    let now = process(p.pid).ok_or_else(err)?;
    if (now.uid, now.start) != (p.uid, p.start) {
        return Err(err());
    }
    pidfd_send_signal(fd, if force { Signal::KILL } else { Signal::TERM })
        .map_err(|e| e.to_string())
}
#[derive(Default, Clone)]
pub struct Prior {
    time: Option<Instant>,
    cpus: HashMap<String, (u64, u64)>,
    procs: HashMap<(i32, u64), u64>,
    net: Option<(u64, u64)>,
}
pub struct Sample {
    pub prior: Prior,
    pub processes: Vec<Proc>,
    pub summary: String,
    pub cores: String,
    pub cpu: Option<f64>,
    pub mem: Option<f64>,
    pub swap: Option<f64>,
    pub network: Option<(f64, f64)>,
}
fn delta(current: (u64, u64), old: (u64, u64)) -> Option<f64> {
    let all = current.0.checked_sub(old.0)?;
    let idle = current.1.checked_sub(old.1)?;
    (all > 0 && idle <= all).then(|| 100. * (all - idle) as f64 / all as f64)
}
pub fn collect(old: Prior) -> Sample {
    let text = |f| fs::read_to_string(Path::new("/proc").join(f)).unwrap_or_default();
    let now = Instant::now();
    let elapsed = old
        .time
        .map(|t| now.duration_since(t).as_secs_f64())
        .filter(|t| *t > 0.);
    let mut prior = Prior {
        time: Some(now),
        ..Default::default()
    };
    let mut cpu = None;
    let mut cores = vec![];
    for line in text("stat").lines().take_while(|l| l.starts_with("cpu")) {
        let mut f = line.split_whitespace();
        let Some(name) = f.next() else { continue };
        let vals: Vec<u64> = f.take(8).filter_map(|v| v.parse().ok()).collect();
        if vals.len() < 4 {
            continue;
        }
        let v = (vals.iter().sum(), vals[3] + vals.get(4).unwrap_or(&0));
        if let Some(d) = old.cpus.get(name).and_then(|o| delta(v, *o)) {
            if name == "cpu" {
                cpu = Some(d)
            } else if cores.len() < 256 {
                cores.push(format!("{name}: {d:.0}%"))
            }
        }
        prior.cpus.insert(name.to_owned(), v);
    }
    let meminfo = text("meminfo");
    let memval = |k: &str| {
        meminfo.lines().find_map(|l| {
            l.strip_prefix(k)?
                .split_whitespace()
                .next()?
                .parse::<u64>()
                .ok()
        })
    };
    let memory = |total, free| {
        memval(total)
            .zip(memval(free))
            .filter(|(t, f)| *t > 0 && f <= t)
            .map(|(t, f)| 100. * (t - f) as f64 / t as f64)
    };
    let mem = memory("MemTotal:", "MemAvailable:");
    let swap = memory("SwapTotal:", "SwapFree:");
    let net = text("net/dev");
    if !net.is_empty() {
        let mut n = (0u64, 0u64);
        for l in net
            .lines()
            .filter_map(|l| l.split_once(':').map(|(_, t)| t))
        {
            let v: Vec<_> = l.split_whitespace().collect();
            if let Some((r, t)) = v
                .first()
                .and_then(|p| p.parse::<u64>().ok())
                .zip(v.get(8).and_then(|p| p.parse::<u64>().ok()))
            {
                n.0 = n.0.saturating_add(r);
                n.1 = n.1.saturating_add(t)
            }
        }
        prior.net = Some(n)
    }
    let network = prior
        .net
        .zip(old.net)
        .zip(elapsed)
        .and_then(|(((r, t), (a, b)), s)| {
            Some((r.checked_sub(a)? as f64 / s, t.checked_sub(b)? as f64 / s))
        });
    let mut processes = vec![];
    if let Ok(entries) = fs::read_dir("/proc") {
        let _measure = super::profile::Scope::new("enumeration");
        for pid in entries
            .flatten()
            .filter_map(|e| e.file_name().to_str()?.parse::<i32>().ok())
            .take(32768)
        {
            if let Some(mut p) = process(pid) {
                let key = (pid, p.start);
                p.cpu = old
                    .procs
                    .get(&key)
                    .and_then(|o| p.ticks.checked_sub(*o))
                    .zip(elapsed)
                    .map(|(d, s)| {
                        100. * d as f64 / (s * rustix::param::clock_ticks_per_second() as f64)
                    });
                prior.procs.insert(key, p.ticks);
                processes.push(p)
            }
        }
    }
    let pct = |v: Option<f64>| v.map_or("—".into(), |v| format!("{v:.1}%"));
    let disk = rustix::fs::statvfs("/")
        .ok()
        .map(|v| {
            format!(
                "{:.1} GiB free",
                (v.f_bavail as f64 * v.f_frsize as f64) / 1073741824.
            )
        })
        .unwrap_or_else(|| "unknown".into());
    let rate = network.map_or("—".into(), |(r, t)| {
        format!("↓ {:.1}  ↑ {:.1} KiB/s", r / 1024., t / 1024.)
    });
    let summary=format!("CPU {}    Memory {}    Swap {}    Network {rate}\n{} readable processes    /: {disk}    Load {}    Uptime {} s",pct(cpu),pct(mem),pct(swap), processes.len(),text("loadavg").split_whitespace().take(3).collect::<Vec<_>>().join(" "),text("uptime").split_whitespace().next().unwrap_or("—"));
    Sample {
        prior,
        processes,
        summary,
        cores: cores.join("  "),
        cpu,
        mem,
        swap,
        network,
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn signals_bind_to_identity() {
        let mut child = std::process::Command::new("/bin/sleep")
            .arg("20")
            .spawn()
            .unwrap();
        let mut p = process(child.id() as i32).unwrap();
        p.start += 1;
        assert!(signal(&p, false).is_err());
        assert!(child.try_wait().unwrap().is_none());
        p.start -= 1;
        if rustix::process::getuid().is_root() {
            assert!(signal(&p, false).is_err());
            child.kill().unwrap();
            child.wait().unwrap();
            return;
        }
        signal(&p, false).unwrap();
        assert!(!child.wait().unwrap().success());
        assert!(signal(&p, true).is_err());
    }
    #[test]
    fn fractions() {
        assert_eq!(delta((120, 55), (100, 50)), Some(75.));
        assert_eq!(delta((1, 2), (3, 4)), None);
        assert_eq!(delta((4, 1), (4, 1)), None)
    }
    #[test]
    fn names_and_identity() {
        let mut fields = vec!["0"; 22];
        fields[0] = "S";
        fields[19] = "123";
        fields[21] = "5";
        let p = parse(&format!("7 (a ) b) {}", fields.join(" ")), 7, 1000, 4096).unwrap();
        assert_eq!((p.name.as_str(), p.start, p.rss), ("a ) b", 123, 20480));
        assert!(parse("dead", 1, 0, 4096).is_none());
    }
}
