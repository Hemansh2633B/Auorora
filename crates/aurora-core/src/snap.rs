//! Explicit user placement, relative to the local work area (not the canvas).
use crate::desktop::Rect;
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Snap {
    Left,
    Right,
    TopLeft,
    TopRight,
    BottomLeft,
    BottomRight,
}
impl Snap {
    pub fn cell(self, width: u32, height: u32) -> Rect {
        let right = matches!(self, Self::Right | Self::TopRight | Self::BottomRight);
        let bottom = matches!(self, Self::BottomLeft | Self::BottomRight);
        let full = matches!(self, Self::Left | Self::Right);
        let x = if right { width / 2 } else { 0 };
        let y = if bottom { height / 2 } else { 0 };
        Rect {
            x: x as i32,
            y: y as i32,
            width: if right { width - x } else { width / 2 }.max(1),
            height: if full {
                height
            } else if bottom {
                height - y
            } else {
                height / 2
            }
            .max(1),
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn odd_area_covered_without_gaps() {
        let a = Snap::TopLeft.cell(801, 599);
        let b = Snap::BottomRight.cell(801, 599);
        assert_eq!((a.width, a.height), (b.x as u32, b.y as u32));
        assert_eq!((b.x as u32 + b.width, b.y as u32 + b.height), (801, 599));
    }
}
