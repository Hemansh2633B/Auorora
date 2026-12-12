//! 0.3.1 plaintext format: a bounded JSON array of `[mime,text]`. No implicit capture.
use aurora_core::config::Privacy;
use rustix::{fs::OFlags, process::getuid};
use std::{
    fs::{self, DirBuilder, OpenOptions},
    io::{self, Read, Write},
    os::unix::fs::{DirBuilderExt, MetadataExt, OpenOptionsExt},
    path::Path,
};
pub const TEXT: [&str; 2] = ["text/plain;charset=utf-8", "text/plain"];
pub type Entries = Vec<(String, String)>;
const MAX: usize = 4194304;
pub fn eligible<'a>(formats: impl IntoIterator<Item = &'a str>) -> bool {
    let mut plain = false;
    for m in formats {
        if [
            "x-kde-passwordmanagerhint",
            "application/x-kde-passwordmanagerhint",
            "x-kde-onlyreplaceempty",
            "application/x-keepassxc",
            "application/x-kde-passwordmanager",
        ]
        .iter()
        .any(|s| m.eq_ignore_ascii_case(s))
        {
            return false;
        }
        plain |= TEXT.contains(&m)
    }
    plain
}
pub fn trim(entries: &mut Entries, p: &Privacy) {
    let mut seen = std::collections::HashSet::new();
    entries.retain(|(m, s)| {
        TEXT.contains(&m.as_str())
            && !s.is_empty()
            && !s.contains('\0')
            && s.len() <= p.clipboard_max_bytes as usize
            && seen.insert(s.clone())
    });
    entries.truncate(p.clipboard_entries.into())
}
fn private_parent(path: &Path) -> io::Result<Option<&Path>> {
    let dir = path
        .parent()
        .ok_or_else(|| io::Error::other("No state directory"))?;
    match dir.symlink_metadata() {
        Ok(m) if m.is_dir() && m.uid() == getuid().as_raw() && m.mode() & 0o022 == 0 => {
            Ok(Some(dir))
        }
        Ok(_) => Err(io::Error::other("Unsafe state directory")),
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(None),
        Err(e) => Err(e),
    }
}
pub fn load(path: &Path, p: &Privacy) -> io::Result<Entries> {
    if private_parent(path)?.is_none() {
        return Ok(vec![]);
    }
    let f = match OpenOptions::new()
        .read(true)
        .custom_flags((OFlags::NOFOLLOW | OFlags::NONBLOCK).bits() as i32)
        .open(path)
    {
        Ok(f) => f,
        Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(vec![]),
        Err(e) => return Err(e),
    };
    let m = f.metadata()?;
    if !m.is_file()
        || m.uid() != getuid().as_raw()
        || m.mode() & 0o777 != 0o600
        || m.len() > MAX as u64
    {
        return Err(io::Error::other("Invalid history file"));
    }
    let mut data = vec![];
    f.take(MAX as u64 + 1).read_to_end(&mut data)?;
    if data.len() > MAX {
        return Err(io::Error::other("History too large"));
    }
    let mut rows: Entries = serde_json::from_slice(&data)?;
    trim(&mut rows, p);
    Ok(rows)
}
pub fn erase(path: &Path) -> io::Result<()> {
    if private_parent(path)?.is_none() {
        return Ok(());
    }
    match fs::remove_file(path) {
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(()),
        r => r,
    }
}
pub fn save(path: &Path, rows: Entries) -> io::Result<()> {
    if rows.is_empty() {
        return erase(path);
    }
    let dir = path
        .parent()
        .ok_or_else(|| io::Error::other("No state directory"))?;
    DirBuilder::new().recursive(true).mode(0o700).create(dir)?;
    private_parent(path)?.ok_or_else(|| io::Error::other("Missing state directory"))?;
    let mut file = tempfile::NamedTempFile::new_in(dir)?;
    file.write_all(b"[")?;
    let mut count = 2;
    for entry in rows {
        let bytes = serde_json::to_vec(&entry)?;
        let comma = count > 2;
        count += bytes.len() + usize::from(comma);
        if count > MAX {
            break;
        }
        if comma {
            file.write_all(b",")?
        }
        file.write_all(&bytes)?
    }
    file.write_all(b"]")?;
    file.persist(path)?;
    Ok(())
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn symlink_parent_cannot_redirect_clear() {
        let d = tempfile::tempdir().unwrap();
        let other = d.path().join("other");
        fs::create_dir(&other).unwrap();
        let sentinel = other.join("clipboard.json");
        fs::write(&sentinel, b"untouched").unwrap();
        let alias = d.path().join("aurora");
        std::os::unix::fs::symlink(other, &alias).unwrap();
        assert!(erase(&alias.join("clipboard.json")).is_err());
        assert_eq!(fs::read(sentinel).unwrap(), b"untouched");
    }
    #[test]
    fn filtering_and_private_format() {
        let d = tempfile::tempdir().unwrap();
        let path = d.path().join("history.json");
        assert!(!eligible([TEXT[0], "Application/X-KeepassXC"]));
        assert!(!eligible(["image/png"]));
        let p = Privacy::default();
        let rows = vec![(TEXT[0].into(), "λ".into())];
        save(&path, rows.clone()).unwrap();
        assert_eq!(load(&path, &p).unwrap(), rows);
        assert_eq!(path.metadata().unwrap().mode() & 0o777, 0o600);
        erase(&path).unwrap();
        assert!(!path.exists());
    }
}
