//! Decode away from the UI thread. At most one image is decoding, one is
//! pending and one result awaits the shell. Never send GObjects between threads.
use async_channel::{Receiver, Sender};
use aurora_core::appearance::Landscape;
use gdk_pixbuf::{glib, Colorspace, Pixbuf};
use std::{
    fs::OpenOptions,
    io::{self, Read, Seek},
    os::{fd::AsRawFd, unix::fs::OpenOptionsExt},
    path::{Path, PathBuf},
};
const MAX_BYTES: u64 = 32 * 1024 * 1024;

pub struct Image {
    pixels: glib::Bytes,
    width: i32,
    height: i32,
    stride: i32,
    alpha: bool,
}
impl Image {
    pub fn pixbuf(self) -> Pixbuf {
        Pixbuf::from_bytes(
            &self.pixels,
            Colorspace::Rgb,
            self.alpha,
            8,
            self.width,
            self.height,
            self.stride,
        )
    }
}
pub fn landscape(scene: Landscape, limit: i32) -> Option<Pixbuf> {
    let data: &[u8] = match scene {
        Landscape::Polar => include_bytes!("../../../wallpapers/aurora-polar.png"),
        Landscape::Alpine => include_bytes!("../../../wallpapers/aurora-alpine.png"),
        Landscape::Ember => include_bytes!("../../../wallpapers/aurora-ember.png"),
    };
    let stream = gio::MemoryInputStream::from_bytes(&glib::Bytes::from_static(data));
    Pixbuf::from_stream_at_scale(
        &stream,
        limit.min(480),
        limit.min(270),
        true,
        None::<&gio::Cancellable>,
    )
    .ok()
}
pub fn preview(path: &Path) -> Option<Image> {
    decode(path, 384)
}
fn decode(path: &Path, limit: i32) -> Option<Image> {
    if !path.symlink_metadata().ok()?.is_file() {
        return None;
    }
    let file = OpenOptions::new()
        .read(true)
        .custom_flags((rustix::fs::OFlags::NONBLOCK | rustix::fs::OFlags::NOFOLLOW).bits() as i32)
        .open(path)
        .ok()?;
    let meta = file.metadata().ok()?;
    if !meta.is_file() || meta.len() > MAX_BYTES {
        return None;
    }
    // Header inspection and decode use the same bounded, private snapshot,
    // even when the selected photo is concurrently replaced or truncated.
    let mut snapshot = tempfile::tempfile().ok()?;
    if io::copy(&mut file.take(MAX_BYTES + 1), &mut snapshot).ok()? > MAX_BYTES {
        return None;
    }
    snapshot.rewind().ok()?;
    let mut magic = [0; 8];
    snapshot.read_exact(&mut magic).ok()?;
    if magic != *b"\x89PNG\r\n\x1a\n" && !magic.starts_with(&[0xff, 0xd8, 0xff]) {
        return None;
    }
    let pinned = format!("/proc/self/fd/{}", snapshot.as_raw_fd());
    let (format, w, h) = Pixbuf::file_info(&pinned)?;
    if !matches!(format.name().as_deref(), Some("jpeg" | "png"))
        || w <= 0
        || h <= 0
        || i64::from(w) * i64::from(h) > 40_000_000
    {
        return None;
    }
    let image = Pixbuf::from_file_at_scale(pinned, w.min(limit), h.min(limit), true).ok()?;
    let image = image.apply_embedded_orientation().unwrap_or(image);
    Some(freeze(image))
}
fn freeze(image: Pixbuf) -> Image {
    Image {
        pixels: image.read_pixel_bytes(),
        width: image.width(),
        height: image.height(),
        stride: image.rowstride(),
        alpha: image.has_alpha(),
    }
}
pub struct Loader(Sender<String>);
pub type Updates = Receiver<(String, Option<Image>)>;
impl Loader {
    pub fn start(notify: impl Fn() + Send + 'static) -> io::Result<(Self, Updates)> {
        let (send, requests) = async_channel::bounded::<String>(1);
        let (done, updates) = async_channel::bounded(1);
        let session = std::env::var_os("AURORA_WALLPAPER").map(PathBuf::from);
        std::thread::Builder::new()
            .name("aurora-wallpaper".into())
            .spawn(move || {
                while let Ok(key) = requests.recv_blocking() {
                    let path = match key.as_str() {
                        "solid" => None,
                        "" => session.as_deref(),
                        p => Some(Path::new(p)),
                    };
                    let image = if let Some(scene) = Landscape::named(&key) {
                        landscape(scene, 480).map(freeze)
                    } else {
                        path.and_then(|p| decode(p, 3840))
                    };
                    if done.force_send((key, image)).is_err() {
                        break;
                    }
                    notify();
                }
            })?;
        Ok((Self(send), updates))
    }
    pub fn select(&self, key: &str) {
        let _ = self.0.force_send(key.to_owned());
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn builtins_and_local_photos_obey_preview_bounds() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("my lake.png");
        std::fs::write(
            &file,
            include_bytes!("../../../wallpapers/aurora-alpine.png"),
        )
        .unwrap();
        let p = preview(&file).unwrap().pixbuf();
        assert!(p.width() <= 384 && p.height() <= 384);
        for scene in Landscape::ALL {
            assert!(landscape(scene, 128).unwrap().width() <= 128);
        }
        let link = dir.path().join("alias.png");
        std::os::unix::fs::symlink(&file, &link).unwrap();
        assert!(preview(&link).is_none());
        std::fs::write(&file, b"not a PNG").unwrap();
        assert!(preview(&file).is_none());
        assert!(preview(dir.path()).is_none());
    }
}
