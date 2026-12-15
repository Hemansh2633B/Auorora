//! Paint the session's chosen image onto a background layer, not into the compositor.
use super::paint::Canvas;
use gdk_pixbuf::{Colorspace, InterpType, Pixbuf};
use std::{env, path::PathBuf};

pub(super) fn load() -> Option<Pixbuf> {
    let path = PathBuf::from(env::var_os("AURORA_WALLPAPER")?);
    if path.as_os_str().is_empty() {
        return None;
    }
    let (_, width, height) = Pixbuf::file_info(&path)?;
    if width <= 0 || height <= 0 || i64::from(width) * i64::from(height) > 100_000_000 {
        return None;
    }
    match Pixbuf::from_file_at_scale(path, width.min(3840), height.min(3840), true) {
        Ok(image) => Some(image.apply_embedded_orientation().unwrap_or(image)),
        Err(e) => {
            eprintln!("aurora-shell: wallpaper unavailable, using background color: {e}");
            None
        }
    }
}

pub(super) fn draw(image: &Pixbuf, canvas: &mut Canvas<'_>, background: u32) -> bool {
    let (w, h) = (canvas.w, canvas.h);
    let Some(rgb) = Pixbuf::new(Colorspace::Rgb, false, 8, w, h) else {
        return false;
    };
    let scale =
        (f64::from(w) / f64::from(image.width())).max(f64::from(h) / f64::from(image.height()));
    rgb.fill((background << 8) | 0xff);
    image.composite(
        &rgb,
        0,
        0,
        w,
        h,
        (f64::from(w) - f64::from(image.width()) * scale) / 2.,
        (f64::from(h) - f64::from(image.height()) * scale) / 2.,
        scale,
        scale,
        InterpType::Bilinear,
        255,
    );
    let bytes = rgb.read_pixel_bytes();
    for (row, out) in bytes
        .chunks(rgb.rowstride() as usize)
        .zip(canvas.buf.chunks_exact_mut(w as usize * 4))
    {
        for (src, dst) in row.chunks_exact(3).zip(out.chunks_exact_mut(4)) {
            dst.copy_from_slice(&u32::from_be_bytes([255, src[0], src[1], src[2]]).to_ne_bytes());
        }
    }
    true
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn wide_image_is_center_cropped_and_transparency_uses_background() {
        // Scale 1: crop the outer columns, leaving red and transparent.
        let row = [0, 0, 255, 255, 255, 0, 0, 255, 0, 0, 0, 0, 0, 255, 0, 255];
        let image = Pixbuf::from_bytes(
            &gdk_pixbuf::glib::Bytes::from_owned(row.repeat(2)),
            Colorspace::Rgb,
            true,
            8,
            4,
            2,
            16,
        );
        let mut bytes = [0u8; 16];
        let mut canvas = Canvas {
            scale: 1,
            buf: &mut bytes,
            w: 2,
            h: 2,
            font: None,
        };
        assert!(draw(&image, &mut canvas, 0x123456));
        for row in bytes.chunks_exact(8) {
            assert_eq!(row[..4], 0xffff0000_u32.to_ne_bytes());
            assert_eq!(row[4..], 0xff123456_u32.to_ne_bytes());
        }
    }
}
