//! A compact per-folder, per-connector order. Only opaque file names, never file
//! contents or client handles. Missing/deleted names do not reserve a cell.
use crate::desktop_dir::Directory;
use rustix::fs::{openat, Mode, OFlags};
use std::{
    collections::HashSet,
    ffi::OsString,
    fs::File,
    io::{self, Read, Write},
    os::unix::{
        ffi::{OsStrExt, OsStringExt},
        fs::MetadataExt,
    },
    path::PathBuf,
};
const MAGIC: &[u8] = b"Aurora grid 1\0";
const MAX: usize = 8192 * 256 + 32;
fn invalid() -> io::Error {
    io::Error::other("Invalid desktop icon arrangement")
}
fn decode(data: &[u8]) -> io::Result<Vec<PathBuf>> {
    let body = data.strip_prefix(MAGIC).ok_or_else(invalid)?;
    if data.len() > MAX || (!body.is_empty() && !body.ends_with(&[0])) {
        return Err(invalid());
    }
    let mut names = Vec::new();
    let mut seen = HashSet::new();
    if body.is_empty() {
        return Ok(names);
    }
    for b in body[..body.len() - 1].split(|c| *c == 0) {
        if b.is_empty()
            || b.len() > 255
            || b == b"."
            || b == b".."
            || b.contains(&b'/')
            || names.len() >= 8192
            || !seen.insert(b)
        {
            return Err(invalid());
        }
        names.push(OsString::from_vec(b.to_vec()).into());
    }
    Ok(names)
}
struct Store {
    dir: Directory,
    key: String,
}
impl Store {
    fn open(folder: &Directory, connector: &str) -> io::Result<Self> {
        if !folder.current() || connector.is_empty() || connector.len() > 64 {
            return Err(invalid());
        }
        let home = std::env::var_os("HOME")
            .map(PathBuf::from)
            .filter(|p| p.is_absolute())
            .ok_or_else(invalid)?;
        let base = std::env::var_os("XDG_STATE_HOME")
            .map(PathBuf::from)
            .filter(|p| p.is_absolute())
            .unwrap_or_else(|| home.join(".local/state"));
        let path = base.join("aurora");
        if path.starts_with(&home) {
            let mut dir = home.clone();
            for part in path.strip_prefix(&home).unwrap().components() {
                if !matches!(part, std::path::Component::Normal(_)) {
                    return Err(invalid());
                }
                dir.push(part);
                Directory::at(dir.clone(), &home)?;
            }
        }
        let dir = Directory::at(path, &base)?;
        let st = std::fs::metadata(folder.pinned())?;
        let id = connector
            .as_bytes()
            .iter()
            .map(|b| format!("{b:02x}"))
            .collect::<String>();
        Ok(Self {
            dir,
            key: format!("grid-{:x}-{:x}-{id}", st.dev(), st.ino()),
        })
    }
    fn read(&self) -> io::Result<Vec<PathBuf>> {
        let f = match openat(
            &self.dir.fd,
            self.key.as_str(),
            OFlags::RDONLY | OFlags::NOFOLLOW | OFlags::CLOEXEC | OFlags::NONBLOCK,
            Mode::empty(),
        ) {
            Ok(f) => File::from(f),
            Err(rustix::io::Errno::NOENT) => return Ok(vec![]),
            Err(e) => return Err(e.into()),
        };
        let m = f.metadata()?;
        if !m.is_file()
            || m.uid() != rustix::process::getuid().as_raw()
            || m.mode() & 0o022 != 0
            || m.len() > MAX as u64
        {
            return Err(invalid());
        }
        let mut bytes = vec![];
        f.take(MAX as u64 + 1).read_to_end(&mut bytes)?;
        decode(&bytes)
    }
}
pub fn load(folder: &Directory, connector: &str) -> io::Result<Vec<PathBuf>> {
    Store::open(folder, connector)?.read()
}
pub fn save(folder: &Directory, connector: &str, names: &[PathBuf]) -> io::Result<()> {
    let store = Store::open(folder, connector)?;
    store.read()?;
    let mut data = MAGIC.to_vec();
    for n in names {
        data.extend_from_slice(n.as_os_str().as_bytes());
        data.push(0);
    }
    decode(&data)?;
    let base = store.dir.pinned();
    let mut f = tempfile::NamedTempFile::new_in(&base)?;
    f.write_all(&data)?;
    if !folder.current() || !store.dir.current() {
        return Err(invalid());
    }
    f.persist(base.join(&store.key))?;
    Ok(())
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn reject_collisions_and_traversal() {
        for b in [&b"a\0a\0"[..], b"../x\0", b"core", b".\0"] {
            assert!(decode(&[MAGIC, b].concat()).is_err());
        }
        let a = decode(&[MAGIC, b"\xff\0b\0"].concat()).unwrap();
        assert_eq!(a.len(), 2);
        assert_eq!(a[0].as_os_str().as_bytes(), b"\xff");
    }
}
