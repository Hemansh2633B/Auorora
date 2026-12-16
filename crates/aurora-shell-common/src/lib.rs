//! Read-only resources; no compositor or GTK window state.
pub mod apps;
pub mod autostart;
pub mod calculator;
mod icons;
pub mod launch;
mod metainfo;
pub mod status;
use gdk_pixbuf::Pixbuf;
use std::{env, path::PathBuf};

pub fn wallpaper() -> Option<Pixbuf> {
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
