//! No second session controller: measure suspended time on dispatch, not wall
//! clock steps or gaps between input events. A positive observation requests a
//! fresh acquisition; it never grants a seat. No periodic wakeup is required.
use smithay::reexports::rustix::time::{clock_gettime, ClockId};
#[derive(Default)]
pub struct SleepClock(Option<i128>);
impl SleepClock {
    pub fn resumed(&mut self) -> bool {
        fn ns(clock: ClockId) -> i128 {
            let t = clock_gettime(clock);
            i128::from(t.tv_sec) * 1_000_000_000 + i128::from(t.tv_nsec)
        }
        let before = ns(ClockId::Monotonic);
        let boot = ns(ClockId::Boottime);
        let after = ns(ClockId::Monotonic);
        self.sample(before, boot, after)
    }
    fn sample(&mut self, before: i128, boot: i128, after: i128) -> bool {
        // Discard widely separated reads, e.g. process preemption. The
        // upper bound before sleep must be below the lower bound after sleep.
        if !(0..=10_000_000).contains(&(after - before)) {
            return false;
        }
        let upper = boot - before;
        let previous = self.0.replace(upper);
        previous.is_some_and(|old| boot - after - old > 100_000_000)
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn workload_stalls_are_not_suspend() {
        let mut c = SleepClock::default();
        assert!(!c.sample(0, 0, 0));
        let idle = 900_000_000_000;
        assert!(!c.sample(idle, idle, idle + 300));
        assert!(!c.sample(idle, idle + 100_000_000, idle + 200_000_000));
        for i in 1..=20 {
            let boot = idle + i * 1_000_000_000;
            assert!(c.sample(idle, boot, idle + 200));
            assert!(!c.sample(idle, boot, idle + 100));
        }
    }
}
