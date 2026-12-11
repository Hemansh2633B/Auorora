//! Pure single-output partitioning in logical pixels. No allocation per cell.
use crate::desktop::Rect;
use serde::Deserialize;

#[derive(Clone, Copy, Debug, Default, Deserialize, Eq, PartialEq)]
#[serde(rename_all = "snake_case")]
pub enum Layout {
    #[default]
    Floating,
    MasterStack,
    Monocle,
}
impl Layout {
    pub fn next(self) -> Self {
        match self {
            Self::Floating => Self::MasterStack,
            Self::MasterStack => Self::Monocle,
            Self::Monocle => Self::Floating,
        }
    }
}
#[derive(Clone, Copy, Debug, Deserialize, PartialEq)]
#[serde(default, deny_unknown_fields)]
pub struct Settings {
    pub default_layout: Layout,
    pub master_ratio: f64,
    pub master_count: u16,
    pub inner_gap: u16,
    pub outer_gap: u16,
    pub default_workspace_count: u8,
}
impl Default for Settings {
    fn default() -> Self {
        Self {
            default_layout: Layout::Floating,
            master_ratio: 0.55,
            master_count: 1,
            inner_gap: 8,
            outer_gap: 12,
            default_workspace_count: 9,
        }
    }
}
impl Settings {
    pub fn valid(self) -> bool {
        (0.05..=0.95).contains(&self.master_ratio)
            && (1..=256).contains(&self.master_count)
            && (1..=9).contains(&self.default_workspace_count)
    }
}

/// `None` means the column cannot provide even one pixel per member; the caller
/// falls back to monocle. Gaps shrink before cells disappear. At most 256 roles.
pub fn cell(s: Settings, size: (i32, i32), n: usize, i: usize) -> Option<Rect> {
    if n == 0 || n > 256 || i >= n || size.0 <= 0 || size.1 <= 0 {
        return None;
    }
    let w = size.0 as u32;
    let h = size.1 as u32;
    let m = (s.master_count as usize).clamp(1, n);
    let split = n > m;
    let rows = m.max(n - m) as u32;
    if h < rows || w < 1 + u32::from(split) {
        return None;
    }
    let ox = u32::from(s.outer_gap).min((w - 1 - u32::from(split)) / 2);
    let oy = u32::from(s.outer_gap).min((h - rows) / 2);
    let width = w - 2 * ox;
    let height = h - 2 * oy;
    let gap = u32::from(s.inner_gap);
    let (x, width, count, row) = if split {
        let gx = gap.min(width - 2);
        let net = width - gx;
        let master = ((net as f64 * s.master_ratio).round() as u32).clamp(1, net - 1);
        if i < m {
            (ox, master, m, i)
        } else {
            (ox + master + gx, net - master, n - m, i - m)
        }
    } else {
        (ox, width, n, i)
    };
    let count = count as u32;
    let row = row as u32;
    let gy = if count > 1 {
        gap.min((height - count) / (count - 1))
    } else {
        0
    };
    let net = height - gy * (count - 1);
    let base = net / count;
    let rem = net % count;
    Some(Rect {
        x: x as i32,
        y: (oy + row * (base + gy) + row.min(rem)) as i32,
        width,
        height: base + u32::from(row < rem),
    })
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn partitions() {
        let s = Settings::default();
        for n in [0, 1, 2, 5, 256] {
            for size in [(1, 1), (2, 255), (1280, 800), (i32::MAX, i32::MAX)] {
                let mut tiles = Vec::new();
                for i in 0..n {
                    if let Some(r) = cell(s, size, n, i) {
                        assert!(
                            r.width > 0
                                && r.height > 0
                                && r.x as u32 + r.width <= size.0 as u32
                                && r.y as u32 + r.height <= size.1 as u32
                        );
                        assert!(tiles
                            .iter()
                            .all(|o: &Rect| o.x + o.width as i32 <= r.x
                                || o.y + o.height as i32 <= r.y));
                        tiles.push(r)
                    }
                }
                assert!(tiles.is_empty() || tiles.len() == n)
            }
        }
    }
}
