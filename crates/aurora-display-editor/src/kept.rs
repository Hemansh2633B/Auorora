//! An explicitly confirmed virtual layout is a preference, not authority to modeset.
use gtk::{gio, glib, prelude::*};
use std::{
    fs,
    io::{self, Read},
    os::unix::fs::DirBuilderExt,
    path::PathBuf,
};
fn path() -> PathBuf {
    std::env::var_os("XDG_STATE_HOME")
        .map(PathBuf::from)
        .filter(|p| p.is_absolute())
        .unwrap_or_else(|| glib::home_dir().join(".local/state"))
        .join("aurora/display/winit-layout-v1")
}
pub fn save(text: &str) -> Result<(), Box<dyn std::error::Error>> {
    let path = path();
    let dir = path.parent().unwrap();
    fs::DirBuilder::new()
        .mode(0o700)
        .recursive(true)
        .create(dir)?;
    gio::File::for_path(path).replace_contents(
        text.as_bytes(),
        None,
        false,
        gio::FileCreateFlags::PRIVATE | gio::FileCreateFlags::REPLACE_DESTINATION,
        None::<&gio::Cancellable>,
    )?;
    Ok(())
}
pub fn read() -> io::Result<String> {
    let path = path();
    if !fs::symlink_metadata(&path)?.is_file() {
        return Err(io::Error::other("not a regular layout file"));
    }
    let mut text = String::new();
    fs::File::open(path)?.take(4097).read_to_string(&mut text)?;
    if text.len() > 4096 {
        return Err(io::Error::other("saved layout exceeds size limit"));
    }
    Ok(text)
}
