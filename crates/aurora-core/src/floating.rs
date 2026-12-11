//! Single-output floating geometry. All coordinates refer to the XDG window geometry,
//! not the SHM allocation (which may include a client-side shadow).
use crate::desktop::Rect;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Direction {
    Before,
    Fixed,
    After,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Drag {
    Move,
    Resize(Direction, Direction),
}

impl Drag {
    /// Choose edges by thirds. In the center use the conventional bottom-right handle.
    pub fn resize_at(rect: Rect, x: f64, y: f64) -> Self {
        let axis = |p: f64, len: u32| {
            if p < f64::from(len) / 3.0 {
                Direction::Before
            } else if p >= f64::from(len) * 2.0 / 3.0 {
                Direction::After
            } else {
                Direction::Fixed
            }
        };
        match (
            axis(x - f64::from(rect.x), rect.width),
            axis(y - f64::from(rect.y), rect.height),
        ) {
            (Direction::Fixed, Direction::Fixed) => {
                Self::Resize(Direction::After, Direction::After)
            }
            (h, v) => Self::Resize(h, v),
        }
    }

    /// Calculate from the press snapshot, never from an intermediate configure.
    pub fn apply(
        self,
        start: Rect,
        delta: (i32, i32),
        output: (i32, i32),
        min: (i32, i32),
        max: (i32, i32),
    ) -> Rect {
        let axis = |dir: Option<Direction>,
                    pos: i32,
                    len: u32,
                    (d, bound, min, max): (i32, i32, i32, i32)| {
            let len = i32::try_from(len).unwrap_or(i32::MAX).max(1);
            let bound = bound.max(1);
            let end = pos.saturating_add(len).clamp(1, bound);
            let pos = pos.clamp(0, bound - 1);
            let Some(dir) = dir else {
                return (
                    pos.saturating_add(d).clamp(0, (bound - len).max(0)),
                    len as u32,
                );
            };
            if dir == Direction::Fixed {
                return (pos, len as u32);
            }
            let available = if dir == Direction::Before {
                end
            } else {
                bound - pos
            };
            let upper = if max > 0 {
                max.min(available)
            } else {
                available
            };
            let proposed = if dir == Direction::Before {
                len.saturating_sub(d)
            } else {
                len.saturating_add(d)
            };
            let size = proposed.clamp(min.max(32).min(upper), upper);
            (
                if dir == Direction::Before {
                    end - size
                } else {
                    pos
                },
                size as u32,
            )
        };
        let (h, v) = match self {
            Self::Move => (None, None),
            Self::Resize(h, v) => (Some(h), Some(v)),
        };
        let (x, width) = axis(h, start.x, start.width, (delta.0, output.0, min.0, max.0));
        let (y, height) = axis(v, start.y, start.height, (delta.1, output.1, min.1, max.1));
        Rect {
            x,
            y,
            width,
            height,
        }
    }
}

/// A drag proposes absolute geometry from its press snapshot. A resize proposal
/// becomes visible only when the compositor receives the client's content commit.
#[derive(Clone, Copy, Debug)]
pub struct DragSession {
    pub kind: Drag,
    start: Rect,
    proposal: Rect,
}
impl DragSession {
    pub fn begin(kind: Drag, start: Rect) -> Self {
        Self {
            kind,
            start,
            proposal: start,
        }
    }
    pub fn update(
        &mut self,
        delta: (i32, i32),
        output: (i32, i32),
        min: (i32, i32),
        max: (i32, i32),
    ) -> Rect {
        self.proposal = self.kind.apply(self.start, delta, output, min, max);
        self.proposal
    }
    pub fn update_in(
        &mut self,
        delta: (i32, i32),
        area: Rect,
        min: (i32, i32),
        max: (i32, i32),
    ) -> Rect {
        let local = Rect {
            x: self.start.x - area.x,
            y: self.start.y - area.y,
            ..self.start
        };
        let r = self.kind.apply(
            local,
            delta,
            (area.width as i32, area.height as i32),
            min,
            max,
        );
        self.proposal = Rect {
            x: r.x + area.x,
            y: r.y + area.y,
            ..r
        };
        self.proposal
    }
    pub fn finish(self, released: bool) -> Rect {
        if released {
            self.proposal
        } else {
            self.start
        }
    }
}

#[derive(Clone, Copy, Default, Debug, PartialEq, Eq)]
pub struct Modes {
    pub fullscreen: bool,
    pub maximized: bool,
}
impl Modes {
    pub fn floating(self) -> bool {
        !self.fullscreen && !self.maximized
    }
}

#[derive(Clone, Default, Debug)]
pub struct Placement {
    pub requested: Modes,
    pub committed: Modes,
    restore: Option<Rect>,
}
impl Placement {
    pub fn saved(&self) -> Option<Rect> {
        self.restore
    }
    pub fn set_restore(&mut self, rect: Rect) {
        self.restore = Some(rect);
    }
    /// A temporarily expanded window must remain reachable when restored onto a smaller output.
    pub fn constrain_restore(&mut self, output: (u32, u32)) {
        if let Some(r) = self.restore.as_mut() {
            r.constrain_origin(output);
        }
    }
    pub fn request(&mut self, modes: Modes, current: Rect) {
        if !modes.floating() && self.restore.is_none() {
            self.restore = Some(current);
        }
        self.requested = modes;
    }
    pub fn target(&self, current: Rect, output: (i32, i32)) -> Rect {
        if self.requested.floating() {
            self.restore.unwrap_or(current)
        } else {
            Rect {
                x: 0,
                y: 0,
                width: output.0.max(1) as u32,
                height: output.1.max(1) as u32,
            }
        }
    }
    /// Apply mode origin only on a surface commit using an acknowledged configure.
    pub fn commit(&mut self, modes: Modes, mut rect: Rect) -> Rect {
        if !modes.floating() {
            (rect.x, rect.y) = (0, 0);
        } else if !self.committed.floating() {
            if let Some(old) = self.restore {
                (rect.x, rect.y) = (old.x, old.y);
            }
        }
        self.committed = modes;
        if modes.floating() && self.requested.floating() {
            self.restore = None;
        }
        rect
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    const R: Rect = Rect {
        x: 50,
        y: 80,
        width: 150,
        height: 100,
    };
    #[test]
    fn every_edge_keeps_its_opposite_fixed() {
        use Direction::*;
        for h in [Before, Fixed, After] {
            for v in [Before, Fixed, After] {
                let r = Drag::Resize(h, v).apply(R, (12, 14), (800, 600), (0, 0), (0, 0));
                assert_eq!(r.x, if h == Before { 62 } else { 50 });
                assert_eq!(r.y, if v == Before { 94 } else { 80 });
                assert_eq!(
                    r.width,
                    match h {
                        Before => 138,
                        Fixed => 150,
                        After => 162,
                    }
                );
                assert_eq!(
                    r.height,
                    match v {
                        Before => 86,
                        Fixed => 100,
                        After => 114,
                    }
                );
            }
        }
    }
    #[test]
    fn constraints_and_press_offset() {
        let r = Drag::Resize(Direction::Before, Direction::After).apply(
            R,
            (-500, -500),
            (800, 600),
            (70, 60),
            (170, 240),
        );
        assert_eq!((r.x, r.width, r.height), (30, 170, 60));
        let r = Drag::Move.apply(R, (-12, 14), (800, 600), (0, 0), (0, 0));
        assert_eq!((r.x, r.y), (38, 94));
        let r = Drag::Move.apply(R, (-500, 900), (800, 600), (0, 0), (0, 0));
        assert_eq!((r.x, r.y), (0, 500));
        let r = Drag::Resize(Direction::After, Direction::Before).apply(
            R,
            (900, -900),
            (800, 600),
            (0, 0),
            (0, 0),
        );
        assert_eq!((r.width, r.y, r.height), (750, 0, 180));
    }
    #[test]
    fn cancelled_interaction_restores_snapshot_not_last_proposal() {
        for kind in [
            Drag::Move,
            Drag::Resize(Direction::Before, Direction::After),
        ] {
            let mut drag = DragSession::begin(kind, R);
            drag.update((1, 1), (800, 600), (0, 0), (0, 0));
            let proposed = drag.update((14, 20), (800, 600), (0, 0), (0, 0));
            assert_ne!(proposed, R);
            assert_eq!(drag.finish(true), proposed);
            assert_eq!(drag.finish(false), R);
        }
    }
    #[test]
    fn restore_survives_layered_modes() {
        let mut p = Placement::default();
        let max = Modes {
            maximized: true,
            fullscreen: false,
        };
        let full = Modes {
            fullscreen: true,
            ..max
        };
        for mode in [max, full, max] {
            p.request(mode, R);
            let target = p.target(R, (800, 600));
            assert_eq!(target.width, 800);
            assert_eq!(p.commit(mode, target).x, 0);
        }
        p.request(Modes::default(), Rect::default());
        assert_eq!(p.target(Rect::default(), (800, 600)), R);
        assert_eq!(p.commit(Modes::default(), Rect { x: 0, y: 0, ..R }), R);
    }
}
