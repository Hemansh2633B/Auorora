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
    if choices.len() > 8 || choices.values().any(|v| v.len() > 512 || v.is_empty()) {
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
    pub fn pending(&self) -> usize {
        self.remaining.len()
    }
}
#[cfg(test)]
mod tests {
    use super::*;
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
