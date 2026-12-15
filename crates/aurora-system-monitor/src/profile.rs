//! Opt-in synthetic workload profiling. Never record process rows, searches or titles.
use rustix::time::{clock_gettime, ClockId};
use std::sync::{
    atomic::{AtomicU32, Ordering},
    OnceLock,
};

fn ns(clock: ClockId) -> u64 {
    let t = clock_gettime(clock);
    t.tv_sec as u64 * 1_000_000_000 + t.tv_nsec as u64
}

pub struct Scope(Option<(&'static str, u64)>);
impl Scope {
    pub fn new(stage: &'static str) -> Self {
        static ENABLED: OnceLock<bool> = OnceLock::new();
        Self(
            ENABLED
                .get_or_init(|| std::env::var_os("AURORA_MONITOR_PROFILE").is_some())
                .then(|| (stage, ns(ClockId::ThreadCPUTime))),
        )
    }
}
impl Drop for Scope {
    fn drop(&mut self) {
        static RECORDS: AtomicU32 = AtomicU32::new(0);
        if let Some((stage, start)) = self.0 {
            if RECORDS
                .fetch_update(Ordering::Relaxed, Ordering::Relaxed, |n| {
                    (n < 8192).then_some(n + 1)
                })
                .is_ok()
            {
                let cpu = ns(ClockId::ThreadCPUTime).saturating_sub(start);
                eprintln!("aurora-stage {} {stage} {cpu}", ns(ClockId::Monotonic));
            }
        }
    }
}
