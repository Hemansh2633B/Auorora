//! Per-user desktop storage. Resolve a directory, not a file database. Never
//! source user-dirs.dirs or follow links while opening/creating the directory.
use rustix::{
    fs::{accessat, fstat, mkdirat, open, openat, Access, AtFlags, Mode, OFlags},
    process::getuid,
};
use std::{
    env,
    fs::File,
    io::{self, Read},
    os::fd::{AsRawFd, OwnedFd},
    path::{Component, Path, PathBuf},
};
fn xdg(home: &Path) -> io::Result<Option<PathBuf>> {
    let base = env::var_os("XDG_CONFIG_HOME")
        .map(PathBuf::from)
        .filter(|p| p.is_absolute())
        .unwrap_or_else(|| home.join(".config"));
    use std::os::unix::fs::MetadataExt;
    let file = match open(
        base.join("user-dirs.dirs"),
        OFlags::RDONLY | OFlags::NOFOLLOW | OFlags::NONBLOCK | OFlags::CLOEXEC,
        Mode::empty(),
    )
    .map(File::from)
    .map_err(io::Error::from)
    {
        Ok(f) => f,
        Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(None),
        Err(e) => return Err(e),
    };
    let meta = file.metadata()?;
    if !meta.is_file() || meta.uid() != getuid().as_raw() || meta.mode() & 0o022 != 0 {
        return Err(io::Error::other("Unsafe XDG directory preference file"));
    }
    let mut text = String::new();
    file.take(65537).read_to_string(&mut text)?;
    if text.len() > 65536 {
        return Err(io::Error::other("XDG directory file exceeds limit"));
    }
    for line in text.lines() {
        if let Some(value) = line.trim().strip_prefix("XDG_DESKTOP_DIR=") {
            let v = value
                .trim()
                .strip_prefix('"')
                .and_then(|s| s.strip_suffix('"'))
                .ok_or(io::Error::other("Invalid XDG desktop directory"))?;
            return Ok(Some(if v == "$HOME" {
                home.to_owned()
            } else if let Some(rest) = v.strip_prefix("$HOME/") {
                home.join(rest)
            } else {
                PathBuf::from(v)
            }));
        }
    }
    Ok(None)
}
pub fn location(preference: &str) -> io::Result<PathBuf> {
    let home = env::var_os("HOME")
        .map(PathBuf::from)
        .filter(|p| p.is_absolute())
        .ok_or(io::Error::other("No absolute home directory"))?;
    let path = if !preference.is_empty() {
        PathBuf::from(preference)
    } else if let Some(p) = env::var_os("AURORA_DESKTOP_DIR").filter(|p| !p.is_empty()) {
        p.into()
    } else {
        xdg(&home)?.unwrap_or_else(|| home.join("destcop"))
    };
    if path == home || !path.is_absolute() || path.components().any(|p| p == Component::ParentDir) {
        return Err(io::Error::other(
            "Choose a desktop folder, not the entire home directory or a relative path",
        ));
    }
    Ok(path)
}
pub struct Directory {
    pub path: PathBuf,
    pub(crate) fd: OwnedFd,
}
impl Directory {
    pub fn open(preference: &str) -> io::Result<Self> {
        if getuid().is_root() {
            return Err(io::Error::other("Desktop manager must not run as root"));
        }
        let path = location(preference)?;
        let home = env::var_os("HOME")
            .map(PathBuf::from)
            .ok_or(io::Error::other("No home"))?;
        Self::at(path, &home)
    }
    pub(crate) fn at(path: PathBuf, home: &Path) -> io::Result<Self> {
        let flags = OFlags::DIRECTORY | OFlags::NOFOLLOW | OFlags::RDONLY | OFlags::CLOEXEC;
        let uid = getuid().as_raw();
        let mut fd = open("/", flags, Mode::empty())?;
        let mut pieces = path.components().peekable();
        while let Some(c) = pieces.next() {
            let Component::Normal(name) = c else {
                if c == Component::RootDir {
                    continue;
                }
                return Err(io::Error::other("Invalid path"));
            };
            let child = match openat(&fd, name, flags, Mode::empty()) {
                Ok(f) => f,
                Err(rustix::io::Errno::NOENT)
                    if pieces.peek().is_none() && path.starts_with(home) && uid != 0 =>
                {
                    let parent = fstat(&fd)?;
                    if parent.st_uid != uid || parent.st_mode & 0o022 != 0 {
                        return Err(io::Error::other("Unsafe parent for desktop folder"));
                    }
                    match mkdirat(&fd, name, Mode::from_raw_mode(0o700)) {
                        Ok(()) | Err(rustix::io::Errno::EXIST) => (),
                        Err(e) => return Err(e.into()),
                    }
                    openat(&fd, name, flags, Mode::empty())?
                }
                Err(e) => return Err(e.into()),
            };
            fd = child;
        }
        let st = fstat(&fd)?;
        if st.st_uid != uid || st.st_mode & 0o022 != 0 {
            return Err(io::Error::other(
                "Desktop folder must be owned by you and not writable by other users",
            ));
        }
        accessat(
            &fd,
            ".",
            Access::WRITE_OK | Access::EXEC_OK,
            AtFlags::empty(),
        )?;
        Ok(Self { fd, path })
    }
    pub fn pinned(&self) -> PathBuf {
        format!("/proc/self/fd/{}", self.fd.as_raw_fd()).into()
    }
    pub fn current(&self) -> bool {
        use std::os::unix::fs::MetadataExt;
        let Ok(st) = fstat(&self.fd) else {
            return false;
        };
        self.path.symlink_metadata().is_ok_and(|m| {
            m.is_dir()
                && m.dev() == st.st_dev
                && m.ino() == st.st_ino
                && m.mode() & 0o022 == 0
                && m.uid() == getuid().as_raw()
        })
    }
    pub fn new_folder(&self, name: &str) -> io::Result<()> {
        if !self.current()
            || name.is_empty()
            || name.len() > 255
            || name == "."
            || name == ".."
            || name.contains(['/', '\0'])
        {
            return Err(io::Error::other(
                "Invalid folder name or desktop folder changed",
            ));
        }
        Ok(mkdirat(&self.fd, name, Mode::from_raw_mode(0o700))?)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn no_follow_pinned_directory_and_nonreplacement() {
        use std::os::unix::fs::{symlink, PermissionsExt};
        let temp = std::env::temp_dir().join(format!("aurora-desktop-dir-{}", std::process::id()));
        std::fs::create_dir(&temp).unwrap();
        let data = temp.join("destcop");
        std::fs::create_dir(&data).unwrap();
        std::fs::set_permissions(&data, std::fs::Permissions::from_mode(0o700)).unwrap();
        let d = Directory::at(data.clone(), &temp).unwrap();
        assert!(d.current());
        let src = temp.join("document.txt");
        std::fs::write(&src, b"preserve").unwrap();
        let cancel = std::sync::atomic::AtomicBool::new(false);
        crate::transfer::desktop_copy(&src, &d, &cancel).unwrap();
        assert_eq!(
            std::fs::read(data.join("document.txt")).unwrap(),
            b"preserve"
        );
        assert!(crate::transfer::desktop_copy(&src, &d, &cancel).is_err());
        d.new_folder("Documents").unwrap();
        assert!(d.new_folder("Documents").is_err());
        assert!(d.new_folder("../bad").is_err());
        let moved = temp.join("moved");
        std::fs::rename(&data, &moved).unwrap();
        symlink(&moved, &data).unwrap();
        assert!(!d.current());
        assert!(crate::transfer::desktop_copy(&src, &d, &cancel).is_err());
        assert!(d.new_folder("stale").is_err());
        assert!(Directory::at(data.clone(), &temp).is_err());
        std::fs::set_permissions(&moved, std::fs::Permissions::from_mode(0o777)).unwrap();
        assert!(Directory::at(moved, &temp).is_err());
        std::fs::remove_dir_all(temp).unwrap();
    }
}
