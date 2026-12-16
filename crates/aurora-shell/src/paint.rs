use ab_glyph::{point, Font, FontArc, PxScale, ScaleFont};
use font8x8::UnicodeFonts;
use gdk_pixbuf::Pixbuf;
use std::{fs::File, io::Read};
pub const BRAND: i32 = 96;
pub const STEP: i32 = 28;
pub fn font(family: &str) -> Option<FontArc> {
    let preferred = (!family.is_empty())
        .then(|| {
            std::process::Command::new("fc-match")
                .args(["--format=%{file}", "--", family])
                .output()
                .ok()
        })
        .flatten()
        .filter(|o| o.status.success())
        .and_then(|o| String::from_utf8(o.stdout).ok());
    for path in preferred.as_deref().into_iter().chain([
        "/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf",
        "/usr/share/fonts/dejavu-sans-fonts/DejaVuSans.ttf",
        "/usr/share/fonts/google-noto/NotoSans-Regular.ttf",
        "/usr/share/fonts/liberation-sans/LiberationSans-Regular.ttf",
    ]) {
        if let Ok(f) = File::open(path) {
            let mut b = Vec::new();
            if f.take(8_000_001).read_to_end(&mut b).is_ok() && b.len() <= 8_000_000 {
                if let Ok(f) = FontArc::try_from_vec(b) {
                    return Some(f);
                }
            }
        }
    }
    None
}
pub struct Canvas<'a> {
    pub scale: i32,
    pub buf: &'a mut [u8],
    pub w: i32,
    pub h: i32,
    pub font: Option<&'a FontArc>,
}
impl Canvas<'_> {
    pub fn fill(&mut self, color: u32) {
        for p in self.buf.chunks_exact_mut(4) {
            p.copy_from_slice(&(0xff000000 | color).to_ne_bytes());
        }
    }
    pub fn rect(&mut self, x: i32, y: i32, w: i32, h: i32, color: u32) {
        let (x, y, w, h) = (
            x * self.scale,
            y * self.scale,
            w * self.scale,
            h * self.scale,
        );
        for yy in y.max(0)..(y + h).min(self.h) {
            for xx in x.max(0)..(x + w).min(self.w) {
                self.dot(xx, yy, color, 1.);
            }
        }
    }
    pub fn tile(&mut self, x: i32, y: i32, w: i32, h: i32, color: u32) {
        let radius = 5.min(w / 2).min(h / 2);
        for i in 0..h {
            let edge = (radius - i).max(i + radius + 1 - h).max(0);
            let pad = radius - ((radius * radius - edge * edge) as f32).sqrt() as i32;
            self.rect(x + pad, y + i, w - 2 * pad, 1, color);
        }
    }
    fn dot(&mut self, x: i32, y: i32, col: u32, a: f32) {
        if x < 0 || y < 0 || x >= self.w || y >= self.h {
            return;
        }
        let at = ((y * self.w + x) * 4) as usize;
        let p = &mut self.buf[at..at + 4];
        let bg = u32::from_ne_bytes(p.try_into().unwrap());
        let mut v = 0xff000000;
        for shift in [0, 8, 16] {
            let s = ((col >> shift) & 255) as f32;
            let d = ((bg >> shift) & 255) as f32;
            v |= ((s * a + d * (1. - a)) as u32) << shift;
        }
        p.copy_from_slice(&v.to_ne_bytes());
    }

    /// Composite a bounded application icon onto the SHM canvas.
    pub fn pixbuf(&mut self, image: &Pixbuf, x: i32, y: i32, size: i32) {
        let (width, height, channels, stride) = (
            image.width(),
            image.height(),
            image.n_channels() as usize,
            image.rowstride() as usize,
        );
        if width <= 0 || height <= 0 || channels < 3 || size <= 0 {
            return;
        }
        let bytes = image.read_pixel_bytes();
        let target = size.saturating_mul(self.scale);
        if target <= 0 || target > 256 * self.scale {
            return;
        }
        for dy in 0..target {
            let sy = (dy * height / target).clamp(0, height - 1) as usize;
            let row = &bytes[sy * stride..];
            for dx in 0..target {
                let sx = (dx * width / target).clamp(0, width - 1) as usize;
                let at = sx * channels;
                if at + 2 >= row.len() {
                    continue;
                }
                let (r, g, b) = (row[at] as u32, row[at + 1] as u32, row[at + 2] as u32);
                let alpha = if channels >= 4 && at + 3 < row.len() {
                    row[at + 3] as f32 / 255.
                } else {
                    1.
                };
                self.dot(
                    x * self.scale + dx,
                    y * self.scale + dy,
                    (r << 16) | (g << 8) | b,
                    alpha,
                );
            }
        }
    }
    pub fn text(&mut self, x: i32, y: i32, size: f32, text: &str, color: u32) {
        let (x, y, size) = (x * self.scale, y * self.scale, size * self.scale as f32);
        let mut xx = x as f32;
        for c in text.chars().take(100) {
            if xx >= self.w as f32 {
                break;
            }
            if let Some(f) = self.font {
                let scale = PxScale::from(size);
                let scaled = f.as_scaled(scale);
                let id = f.glyph_id(c);
                let g = id.with_scale_and_position(scale, point(xx, y as f32 + scaled.ascent()));
                if let Some(out) = f.outline_glyph(g) {
                    let b = out.px_bounds().min;
                    out.draw(|x, y, a| {
                        self.dot(b.x as i32 + x as i32, b.y as i32 + y as i32, color, a)
                    });
                }
                xx += scaled.h_advance(id);
            } else {
                let glyph = font8x8::BASIC_FONTS.get(c).unwrap_or([0x7e; 8]);
                for (row, bits) in glyph.iter().enumerate() {
                    for bit in 0..8 {
                        if bits & (1 << bit) != 0 {
                            self.rect(
                                xx as i32 / self.scale + bit,
                                y / self.scale + row as i32 + 3,
                                1,
                                1,
                                color,
                            )
                        }
                    }
                }
                xx += 9. * self.scale as f32;
            }
        }
    }
}
