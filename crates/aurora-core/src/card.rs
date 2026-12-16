//! Card-local routing and completion policy. No kernel objects or Wayland globals here.
use std::collections::{BTreeMap, BTreeSet};

/// One feasible route, discovered on one acquired device. Encoder compatibility
/// must be kept with its CRTC mask (not flattened into independent lists).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct Route {
    pub encoder: u32,
    pub crtc: u32,
    pub plane: u32,
}
/// Solve constrained heads first; preserve caller's preference ordering among
/// legal routes. A bounded search can reject a complex topology, never return
/// a partial assignment. No hardware is touched by search.
pub fn assign(choices: &BTreeMap<u32, Vec<Route>>) -> Result<BTreeMap<u32, Route>, &'static str> {
    if choices.len() > 8
        || choices.iter().any(|(head, v)| {
            *head == 0
                || v.len() > 512
                || v.is_empty()
                || v.iter()
                    .any(|r| r.encoder == 0 || r.crtc == 0 || r.plane == 0)
        })
    {
        return Err("unsupported routing inventory");
    }
    let mut rows: Vec<_> = choices.iter().collect();
    rows.sort_by_key(|(_, v)| v.len());
    fn visit(
        rows: &[(&u32, &Vec<Route>)],
        out: &mut BTreeMap<u32, Route>,
        budget: &mut usize,
    ) -> bool {
        let Some((id, routes)) = rows.first() else {
            return true;
        };
        for &r in routes.iter() {
            if *budget == 0 {
                return false;
            }
            *budget -= 1;
            if out
                .values()
                .any(|p| p.encoder == r.encoder || p.crtc == r.crtc || p.plane == r.plane)
            {
                continue;
            }
            out.insert(**id, r);
            if visit(&rows[1..], out, budget) {
                return true;
            }
            out.remove(id);
        }
        false
    }
    let mut out = BTreeMap::new();
    if visit(&rows, &mut out, &mut 131072) {
        Ok(out)
    } else {
        Err("no complete routing within search budget")
    }
}
/// Test exactly the request which will be submitted, and re-check the seat and
/// inventory immediately before submitting it. A rejected/expired test must not
/// fall through to a second, partial request. Success means *accepted* only.
pub fn checked_submit<R: Clone, E>(
    request: R,
    mut issue: impl FnMut(Submission, R) -> Result<(), E>,
    current: impl FnOnce() -> Result<(), E>,
) -> Result<(), E> {
    issue(Submission::Test, request.clone())?;
    current()?;
    issue(Submission::Apply, request)
}
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum Submission {
    Test,
    Apply,
}
/// Allocate the complete set or release the partially built candidate via Drop.
/// The active generation is not borrowed or modified by preparation.
pub fn pair<T, E>(mut allocate: impl FnMut() -> Result<T, E>) -> Result<[T; 2], E> {
    Ok([allocate()?, allocate()?])
}
/// Generation fence: the old scanout is retained while even one enabled CRTC
/// is outstanding. Disabled heads are never part of this set. Deadlines are
/// recovery triggers, not completion signals.
#[derive(Debug)]
pub struct Barrier {
    epoch: u64,
    remaining: BTreeSet<u32>,
}
impl Barrier {
    pub fn new(epoch: u64, enabled: impl IntoIterator<Item = u32>) -> Self {
        Self {
            epoch,
            remaining: enabled.into_iter().collect(),
        }
    }
    pub fn acknowledge(&mut self, epoch: u64, crtc: u32) -> bool {
        epoch == self.epoch && self.remaining.remove(&crtc) && self.remaining.is_empty()
    }
    pub fn expects(&self, epoch: u64, crtc: u32) -> bool {
        self.epoch == epoch && self.remaining.contains(&crtc)
    }
    pub fn pending(&self) -> usize {
        self.remaining.len()
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn replacement_card_reusing_crtcs_requires_only_new_completions() {
        for epoch in 1..=32 {
            let mut old = Barrier::new(epoch, [2, 3]);
            assert!(!old.acknowledge(epoch, 3));
            // Card removal retires the entire old wait set. Connector and CRTC
            // numbers can be identical after a driver reset or replacement.
            let mut new = Barrier::new(epoch + 1, [2, 3]);
            assert!(!new.acknowledge(epoch, 2));
            assert!(!new.acknowledge(epoch + 1, 2));
            assert!(!new.acknowledge(epoch, 3));
            assert_eq!(new.pending(), 1);
            assert!(new.acknowledge(epoch + 1, 3));
            assert_eq!(old.pending(), 1);
        }
    }
    #[test]
    fn failed_second_allocation_does_not_leak_or_touch_front() {
        use std::rc::Rc;
        let front = Rc::new(());
        let allocator = Rc::new(());
        let mut calls = 0;
        let result = pair(|| {
            calls += 1;
            if calls == 2 {
                Err("out of memory")
            } else {
                Ok(allocator.clone())
            }
        });
        assert!(result.is_err());
        assert_eq!(Rc::strong_count(&front), 1);
        assert_eq!(Rc::strong_count(&allocator), 1);
    }
    #[test]
    fn test_rejection_stale_generation_and_real_rejection_never_publish() {
        for failure in [Some("test"), Some("epoch"), Some("commit"), None] {
            let props = [(4, 17, 0), (5, 17, 7), (7, 43, 100)];
            let mut log = Vec::new();
            let result = checked_submit(
                props,
                |stage, req| {
                    assert_eq!(req, props);
                    log.push(stage);
                    match (stage, failure) {
                        (Submission::Test, Some("test")) | (Submission::Apply, Some("commit")) => {
                            Err("rejected")
                        }
                        _ => Ok(()),
                    }
                },
                || {
                    if failure == Some("epoch") {
                        Err("revoked")
                    } else {
                        Ok(())
                    }
                },
            );
            assert_eq!(result.is_ok(), failure.is_none());
            assert_eq!(
                log.len(),
                if matches!(failure, Some("test" | "epoch")) {
                    1
                } else {
                    2
                }
            );
        }
    }
    fn r(e: u32, c: u32, p: u32) -> Route {
        Route {
            encoder: e,
            crtc: c,
            plane: p,
        }
    }
    #[test]
    fn avoids_greedy_encoder_and_plane_collisions() {
        let choices = BTreeMap::from([(12, vec![r(1, 3, 8), r(2, 4, 9)]), (13, vec![r(1, 3, 8)])]);
        assert_eq!(assign(&choices).unwrap()[&12], r(2, 4, 9));
        for conflict in [r(1, 4, 9), r(2, 3, 9), r(2, 4, 8)] {
            assert!(assign(&BTreeMap::from([
                (1, vec![r(1, 3, 8)]),
                (2, vec![conflict])
            ]))
            .is_err());
        }
    }
    #[test]
    fn disabled_heads_have_no_flip_and_bad_resources_fail_the_whole_plan() {
        assert!(assign(&BTreeMap::new()).unwrap().is_empty());
        let b = Barrier::new(9, []);
        assert_eq!(b.pending(), 0);
        assert!(!b.expects(9, 2));
        for broken in [r(0, 2, 3), r(1, 0, 3), r(1, 2, 0)] {
            assert!(assign(&BTreeMap::from([(4, vec![broken])])).is_err());
        }
        assert!(assign(&BTreeMap::from([(9, vec![r(1, 2, 3); 513])])).is_err());
    }
    #[test]
    fn duplicate_missing_out_of_order_and_revoked_events_do_not_retire() {
        let mut b = Barrier::new(4, [7, 8]);
        assert!(!b.acknowledge(4, 8));
        assert!(!b.acknowledge(4, 8));
        assert!(!b.acknowledge(3, 7));
        assert!(!b.acknowledge(4, 9));
        assert_eq!(b.pending(), 1);
        assert!(b.acknowledge(4, 7));
        assert!(!b.acknowledge(4, 7));
    }
}
