//! Logical topology. Window rectangles are local to their output; only scene
//! assembly and absolute pointer hit testing add the canvas offset.
use crate::desktop::Rect;
use std::collections::BTreeMap;
use thiserror::Error;
#[derive(Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd, Hash)]
pub struct OutputId(pub u64);
#[derive(Debug, Error, PartialEq, Eq)]
pub enum OutputError {
    #[error("invalid output geometry, scale or name")]
    Invalid,
    #[error("overlapping output or duplicate connector")]
    Conflict,
    #[error("unknown output")]
    Unknown,
    #[error("output limit reached")]
    Limit,
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Orientation {
    #[default]
    Normal,
    Right,
    Inverted,
    Left,
}
/// Deployment of the virtual connectors on a single upright Winit canvas.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Axis {
    #[default]
    Horizontal,
    Vertical,
}
impl Axis {
    pub fn extent(self, r: Rect) -> u32 {
        match self {
            Self::Horizontal => r.width,
            Self::Vertical => r.height,
        }
    }
    pub fn regions(self, canvas: Rect, pair: bool, percent: u8) -> Vec<Rect> {
        let e = self.extent(canvas);
        if !pair || e < 2 {
            return vec![canvas];
        }
        let cut = ((u64::from(e) * u64::from(percent) / 100) as u32).clamp(1, e - 1);
        match self {
            Self::Horizontal => vec![
                Rect {
                    width: cut,
                    ..canvas
                },
                Rect {
                    x: canvas.x + cut as i32,
                    width: e - cut,
                    ..canvas
                },
            ],
            Self::Vertical => vec![
                Rect {
                    height: cut,
                    ..canvas
                },
                Rect {
                    y: canvas.y + cut as i32,
                    height: e - cut,
                    ..canvas
                },
            ],
        }
    }
}
#[derive(Clone, Debug)]
pub struct Monitor {
    pub name: String,
    pub bounds: Rect,
    pub work: Rect,
    pub scale: u8,
    pub orientation: Orientation,
    pub enabled: bool,
    pub pointer: (f64, f64),
}
impl Monitor {
    pub fn mode(&self) -> (i32, i32) {
        let (w, h) = (
            (self.bounds.width * u32::from(self.scale)) as i32,
            (self.bounds.height * u32::from(self.scale)) as i32,
        );
        if matches!(self.orientation, Orientation::Left | Orientation::Right) {
            (h, w)
        } else {
            (w, h)
        }
    }
    pub fn local(&self) -> Rect {
        Rect {
            x: 0,
            y: 0,
            ..self.bounds
        }
    }
}
#[derive(Clone, Debug, PartialEq)]
pub struct HeadLayout {
    pub name: String,
    pub bounds: Rect,
    pub scale: u8,
    pub transform: Orientation,
}
#[derive(Debug, Default)]
pub struct Topology {
    next: u64,
    pub active: Option<OutputId>,
    items: BTreeMap<OutputId, Monitor>,
}
impl Rect {
    pub fn contains(&self, x: f64, y: f64) -> bool {
        x >= self.x as f64
            && y >= self.y as f64
            && x < self.x as f64 + self.width as f64
            && y < self.y as f64 + self.height as f64
    }
    pub fn fit(&self, mut r: Rect) -> Rect {
        r.x = r.x.clamp(
            self.x,
            self.x.saturating_add(
                i32::try_from(self.width.saturating_sub(r.width)).unwrap_or(i32::MAX),
            ),
        );
        r.y = r.y.clamp(
            self.y,
            self.y.saturating_add(
                i32::try_from(self.height.saturating_sub(r.height)).unwrap_or(i32::MAX),
            ),
        );
        r
    }
}
pub fn valid_name(name: &str) -> bool {
    !name.is_empty()
        && name.len() <= 32
        && name.bytes().all(|c| c.is_ascii_alphanumeric() || c == b'-')
}
impl Topology {
    /// Plan replacement in a fresh coordinate space: swapping two monitors must
    /// not collide with either monitor's *old* rectangle. Never roll back `next`.
    pub fn projected(&self, layout: &[HeadLayout]) -> Result<Self, OutputError> {
        let mut staged = Self {
            next: self.next,
            ..Self::default()
        };
        for head in layout {
            let old = self.iter().find(|(_, m)| m.name == head.name);
            let id = staged.insert(
                head.name.clone(),
                head.bounds,
                head.scale,
                old.map(|(id, _)| id),
            )?;
            staged.orient(id, head.transform)?;
            if let Some((_, m)) = old {
                let h = staged.items.get_mut(&id).unwrap();
                h.pointer = (
                    m.pointer.0.clamp(0., f64::from(h.bounds.width - 1)),
                    m.pointer.1.clamp(0., f64::from(h.bounds.height - 1)),
                );
            }
        }
        staged.active = self
            .active
            .filter(|i| staged.items.contains_key(i))
            .or_else(|| staged.items.keys().next().copied());
        Ok(staged)
    }
    pub fn iter(&self) -> impl Iterator<Item = (OutputId, &Monitor)> {
        self.items
            .iter()
            .filter(|(_, m)| m.enabled)
            .map(|(id, m)| (*id, m))
    }
    pub fn get(&self, id: OutputId) -> Result<&Monitor, OutputError> {
        self.items.get(&id).ok_or(OutputError::Unknown)
    }
    fn validate(&self, id: Option<OutputId>, r: Rect, scale: u8) -> Result<(), OutputError> {
        if !(1..=4).contains(&scale)
            || r.width == 0
            || r.height == 0
            || r.width > 16384
            || r.height > 16384
            || !(0..=32768).contains(&r.x)
            || !(0..=32768).contains(&r.y)
        {
            return Err(OutputError::Invalid);
        }
        if self.iter().any(|(i, m)| {
            Some(i) != id
                && r.x < m.bounds.x + m.bounds.width as i32
                && m.bounds.x < r.x + r.width as i32
                && r.y < m.bounds.y + m.bounds.height as i32
                && m.bounds.y < r.y + r.height as i32
        }) {
            return Err(OutputError::Conflict);
        }
        Ok(())
    }
    /// Reuse the previous position when valid. Otherwise choose the first free
    /// horizontal span, not the right edge of the last historical plug event.
    pub fn place(
        &self,
        id: Option<OutputId>,
        mut rect: Rect,
        scale: u8,
        fixed: bool,
    ) -> Result<Rect, OutputError> {
        if fixed {
            self.validate(id, rect, scale)?;
            return Ok(rect);
        }
        if let Some(old) = id.and_then(|i| self.get(i).ok()) {
            rect.x = old.bounds.x;
            rect.y = old.bounds.y;
            if self.validate(id, rect, scale).is_ok() {
                return Ok(rect);
            }
        }
        rect.y = 0;
        let mut starts = vec![0];
        starts.extend(
            self.iter()
                .filter(|(i, _)| Some(*i) != id)
                .map(|(_, m)| m.bounds.x + m.bounds.width as i32),
        );
        starts.sort_unstable();
        for x in starts {
            rect.x = x;
            if self.validate(id, rect, scale).is_ok() {
                return Ok(rect);
            }
        }
        Err(OutputError::Conflict)
    }
    pub fn register(&mut self, name: String, r: Rect, scale: u8) -> Result<OutputId, OutputError> {
        self.insert(name, r, scale, None)
    }
    fn insert(
        &mut self,
        name: String,
        r: Rect,
        scale: u8,
        existing: Option<OutputId>,
    ) -> Result<OutputId, OutputError> {
        self.validate(None, r, scale)?;
        if !valid_name(&name) {
            return Err(OutputError::Invalid);
        }
        if self.items.values().any(|m| m.name == name) {
            return Err(OutputError::Conflict);
        }
        if self.items.len() >= 8 {
            return Err(OutputError::Limit);
        }
        let id = match existing {
            Some(id) => id,
            None => {
                self.next = self.next.checked_add(1).ok_or(OutputError::Limit)?;
                OutputId(self.next)
            }
        };
        self.items.insert(
            id,
            Monitor {
                name,
                bounds: r,
                work: Rect { x: 0, y: 0, ..r },
                scale,
                orientation: Orientation::Normal,
                enabled: true,
                pointer: (0., 0.),
            },
        );
        self.active.get_or_insert(id);
        Ok(id)
    }
    pub fn update(&mut self, id: OutputId, r: Rect, scale: u8) -> Result<(), OutputError> {
        self.get(id)?;
        self.validate(Some(id), r, scale)?;
        let m = self.items.get_mut(&id).unwrap();
        m.bounds = r;
        m.work = m.local();
        m.scale = scale;
        Ok(())
    }
    pub fn orient(&mut self, id: OutputId, value: Orientation) -> Result<(), OutputError> {
        self.items
            .get_mut(&id)
            .ok_or(OutputError::Unknown)?
            .orientation = value;
        Ok(())
    }
    pub fn set_work(&mut self, id: OutputId, r: Rect) -> Result<bool, OutputError> {
        let m = self.items.get_mut(&id).ok_or(OutputError::Unknown)?;
        if r.x < 0
            || r.y < 0
            || r.width == 0
            || r.height == 0
            || r.x as u64 + r.width as u64 > m.bounds.width as u64
            || r.y as u64 + r.height as u64 > m.bounds.height as u64
        {
            return Err(OutputError::Invalid);
        }
        let changed = m.work != r;
        m.work = r;
        Ok(changed)
    }
    /// Placement preference is independent of keyboard/pointer focus. Ignore
    /// missing or disabled connectors (including during a preview rollback).
    pub fn placement_output(&self, preferred: &str) -> Option<OutputId> {
        self.iter()
            .find(|(_, m)| m.name == preferred)
            .map(|(id, _)| id)
            .or(self.active)
    }
    pub fn select(&mut self, id: OutputId) -> Result<(), OutputError> {
        if !self.get(id)?.enabled {
            return Err(OutputError::Invalid);
        }
        self.active = Some(id);
        Ok(())
    }
    /// Clamp physical pointer motion to the closest enabled logical output, including gaps.
    pub fn nearest(&self, x: f64, y: f64) -> Option<(f64, f64)> {
        if !x.is_finite() || !y.is_finite() {
            return None;
        }
        self.iter()
            .map(|(_, m)| {
                let r = m.bounds;
                (
                    x.clamp(r.x as f64, r.x as f64 + r.width as f64 - 0.001),
                    y.clamp(r.y as f64, r.y as f64 + r.height as f64 - 0.001),
                )
            })
            .min_by(|a, b| ((x - a.0).hypot(y - a.1)).total_cmp(&(x - b.0).hypot(y - b.1)))
    }
    pub fn point(&mut self, x: f64, y: f64) {
        let id = self
            .iter()
            .find(|(_, m)| m.bounds.contains(x, y))
            .map(|(i, _)| i);
        if let Some(i) = id {
            self.active = id;
            let m = self.items.get_mut(&i).unwrap();
            m.pointer = (x - m.bounds.x as f64, y - m.bounds.y as f64);
        }
    }
    pub fn enable(&mut self, id: OutputId, on: bool) -> Result<(), OutputError> {
        let m = self.get(id)?;
        if on {
            self.validate(Some(id), m.bounds, m.scale)?
        }
        self.items.get_mut(&id).unwrap().enabled = on;
        self.fallback();
        Ok(())
    }
    fn fallback(&mut self) {
        let next = self.iter().next().map(|v| v.0);
        if !self
            .active
            .is_some_and(|i| self.items.get(&i).is_some_and(|m| m.enabled))
        {
            self.active = next;
        }
    }
    pub fn remove(&mut self, id: OutputId) -> Result<Option<OutputId>, OutputError> {
        self.items.remove(&id).ok_or(OutputError::Unknown)?;
        self.fallback();
        Ok(self.active)
    }
}
/// Position one layer using committed double-buffered state. Margins are T,R,B,L;
/// anchor bits follow layer-shell. Saturate before conversion to protocol sizes.
pub fn arrange(
    bounds: Rect,
    work: &mut Rect,
    anchor: u32,
    wanted: (i32, i32),
    m: [i32; 4],
    zone: i32,
    reserve: bool,
) -> Rect {
    let r = if zone < 0 { bounds } else { *work };
    let axis = |pos: i32, extent: u32, w: i32, lo: bool, hi: bool, ml: i32, mh: i32| {
        let p = i64::from(pos);
        let e = i64::from(extent);
        let l = if lo { i64::from(ml) } else { 0 };
        let h = if hi { i64::from(mh) } else { 0 };
        let n = if w == 0 { e - l - h } else { i64::from(w) }.clamp(1, e);
        let at = match (lo, hi) {
            (true, false) => l,
            (false, true) => e - h - n,
            _ => (e + l - h - n) / 2,
        };
        ((p + at.clamp(0, e - n)) as i32, n as u32)
    };
    let (x, width) = axis(
        r.x,
        r.width,
        wanted.0,
        anchor & 4 != 0,
        anchor & 8 != 0,
        m[3],
        m[1],
    );
    let (y, height) = axis(
        r.y,
        r.height,
        wanted.1,
        anchor & 1 != 0,
        anchor & 2 != 0,
        m[0],
        m[2],
    );
    if reserve && zone > 0 {
        let cut = |margin: i32, dim: u32| {
            i64::from(zone)
                .saturating_add(i64::from(margin))
                .clamp(0, i64::from(dim - 1)) as u32
        };
        match anchor {
            1 | 13 => {
                let n = cut(m[0], work.height);
                work.y += n as i32;
                work.height -= n
            }
            2 | 14 => work.height -= cut(m[2], work.height),
            4 | 7 => {
                let n = cut(m[3], work.width);
                work.x += n as i32;
                work.width -= n
            }
            8 | 11 => work.width -= cut(m[1], work.width),
            _ => (),
        }
    }
    Rect {
        x,
        y,
        width,
        height,
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn topology_and_zones() {
        let r = Rect {
            x: 0,
            y: 0,
            width: 640,
            height: 480,
        };
        let mut t = Topology::default();
        let a = t.register("A".into(), r, 1).unwrap();
        assert!(t.register("B".into(), r, 1).is_err());
        let b = t.register("B".into(), Rect { x: 640, ..r }, 2).unwrap();
        assert_eq!(t.get(b).unwrap().mode(), (1280, 960));
        t.point(820., 111.);
        assert_eq!(t.placement_output("A"), Some(a));
        assert_eq!(t.placement_output("unplugged"), Some(b));
        assert_eq!(t.active, Some(b));
        assert_eq!(t.get(b).unwrap().pointer, (180., 111.));
        t.orient(b, Orientation::Right).unwrap();
        assert_eq!(t.get(b).unwrap().mode(), (960, 1280));
        t.enable(b, false).unwrap();
        assert_eq!(t.active, Some(a));
        assert_eq!(t.placement_output("B"), Some(a));
        assert!(t.select(b).is_err());
        t.enable(b, true).unwrap();
        let mut w = r;
        for y in [2, 34] {
            assert_eq!(arrange(r, &mut w, 13, (0, 30), [2, 0, 0, 0], 30, true).y, y);
        }
        assert_eq!(w.y, 64);
        assert_eq!(arrange(r, &mut w, 15, (0, 0), [0; 4], -1, true), r);
        assert_eq!(t.remove(a), Ok(Some(b)));
        assert_eq!(t.remove(b), Ok(None));
    }
}
