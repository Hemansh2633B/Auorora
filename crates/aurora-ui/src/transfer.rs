//! Local copies are staged beside their destination, then published without
//! replacing a concurrent creator. Directory descent pins no-follow dirfds.
use rustix::fs::{open, renameat_with, Mode, OFlags, RenameFlags, CWD};
use std::{
    fs,
    io::{self, Read, Write},
    os::{
        fd::AsRawFd,
        unix::fs::{DirBuilderExt, MetadataExt, OpenOptionsExt},
    },
    path::{Path, PathBuf},
    sync::atomic::{AtomicBool, AtomicU64, Ordering},
};
pub fn leaf(s: &str) -> bool {
    !s.is_empty() && s.len() <= 255 && !matches!(s, "." | "..") && !s.contains(['/', '\0'])
}
fn check(c: &AtomicBool) -> io::Result<()> {
    if c.load(Ordering::Relaxed) {
        Err(io::Error::other("Cancelled"))
    } else {
        Ok(())
    }
}
fn copy(
    src: &Path,
    dst: &Path,
    c: &AtomicBool,
    bytes: &AtomicU64,
    depth: usize,
    n: &mut usize,
) -> io::Result<()> {
    check(c)?;
    *n += 1;
    if depth > 64 || *n > 250000 {
        return Err(io::Error::other("Tree exceeds transfer limit"));
    }
    let meta = fs::symlink_metadata(src)?;
    if meta.is_symlink() {
        return std::os::unix::fs::symlink(fs::read_link(src)?, dst);
    }
    if meta.is_dir() {
        let fd = open(
            src,
            OFlags::DIRECTORY | OFlags::NOFOLLOW | OFlags::CLOEXEC | OFlags::RDONLY,
            Mode::empty(),
        )?;
        let pinned = PathBuf::from(format!("/proc/self/fd/{}", fd.as_raw_fd()));
        fs::DirBuilder::new().mode(0o700).create(dst)?;
        for e in fs::read_dir(&pinned)? {
            let name = e?.file_name();
            copy(&pinned.join(&name), &dst.join(name), c, bytes, depth + 1, n)?
        }
        return Ok(());
    }
    if !meta.is_file() {
        return Err(io::Error::other("Special files cannot be copied"));
    }
    let mut input = fs::File::from(open(
        src,
        OFlags::RDONLY | OFlags::NONBLOCK | OFlags::NOFOLLOW | OFlags::CLOEXEC,
        Mode::empty(),
    )?);
    if !input.metadata()?.is_file() {
        return Err(io::Error::other("Source type changed"));
    }
    let mut out = fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .mode(0o600)
        .open(dst)?;
    let mut buf = vec![0; 128 * 1024];
    loop {
        check(c)?;
        let n = input.read(&mut buf)?;
        if n == 0 {
            break;
        }
        out.write_all(&buf[..n])?;
        bytes.fetch_add(n as u64, Ordering::Relaxed);
    }
    Ok(())
}
/// Before publishing, make sure the user's location still designates the
/// pinned directory (a volume may disappear while a copy is in flight).
fn same_directory(path: &Path, pinned: &Path) -> io::Result<()> {
    let now = fs::symlink_metadata(path)?;
    let original = fs::metadata(pinned)?;
    if !now.is_dir() || (now.dev(), now.ino()) != (original.dev(), original.ino()) {
        return Err(io::Error::other(
            "Folder was removed or replaced during transfer",
        ));
    }
    Ok(())
}
pub fn run(
    src: &Path,
    dir: &Path,
    cut: bool,
    keep_both: bool,
    c: &AtomicBool,
    bytes: &AtomicU64,
) -> io::Result<PathBuf> {
    transfer(src, dir, cut, keep_both, c, bytes, None)
}
/// A desktop copy must still resolve to the descriptor admitted by the desktop
/// manager, not simply the directory that happened to exist when work started.
pub fn desktop_copy(
    src: &Path,
    dir: &crate::desktop_dir::Directory,
    c: &AtomicBool,
) -> io::Result<PathBuf> {
    transfer(
        src,
        &dir.path,
        false,
        false,
        c,
        &AtomicU64::new(0),
        Some(dir),
    )
}
fn transfer(
    src: &Path,
    dir: &Path,
    cut: bool,
    keep_both: bool,
    c: &AtomicBool,
    bytes: &AtomicU64,
    expected: Option<&crate::desktop_dir::Directory>,
) -> io::Result<PathBuf> {
    check(c)?;
    let name = src
        .file_name()
        .ok_or_else(|| io::Error::other("Cannot transfer filesystem root"))?;
    let parent = src
        .parent()
        .ok_or_else(|| io::Error::other("Missing source parent"))?;
    let parent_fd = open(
        parent,
        OFlags::DIRECTORY | OFlags::NOFOLLOW | OFlags::RDONLY | OFlags::CLOEXEC,
        Mode::empty(),
    )?;
    let pinned_parent = PathBuf::from(format!("/proc/self/fd/{}", parent_fd.as_raw_fd()));
    let source = pinned_parent.join(name);
    let dest_dir = open(
        dir,
        OFlags::DIRECTORY | OFlags::NOFOLLOW | OFlags::RDONLY | OFlags::CLOEXEC,
        Mode::empty(),
    )?;
    let pinned = PathBuf::from(format!("/proc/self/fd/{}", dest_dir.as_raw_fd()));
    if let Some(expected) = expected {
        same_directory(&expected.pinned().join("."), &pinned)?;
        if !expected.current() {
            return Err(io::Error::other("Desktop folder changed"));
        }
    }
    let stage;
    if !cut
        && fs::symlink_metadata(&source)?.is_dir()
        && fs::canonicalize(&pinned)?.starts_with(fs::canonicalize(&source)?)
    {
        return Err(io::Error::other("Destination is inside source"));
    }
    let item = if cut {
        source
    } else {
        stage = tempfile::Builder::new()
            .prefix(".aurora-copy-")
            .tempdir_in(&pinned)?;
        let dest = stage.path().join("data");
        copy(&source, &dest, c, bytes, 0, &mut 0)?;
        dest
    };
    check(c)?;
    same_directory(parent, &pinned_parent)?;
    same_directory(dir, &pinned)?;
    if expected.is_some_and(|d| !d.current()) {
        return Err(io::Error::other("Desktop folder changed"));
    }
    for i in 0..=999 {
        let n = if i == 0 {
            name.to_owned()
        } else {
            let mut n = name.to_owned();
            n.push(format!(" (copy {i})"));
            n
        };
        match renameat_with(CWD, &item, &dest_dir, &n, RenameFlags::NOREPLACE) {
            Ok(()) => return Ok(dir.join(n)),
            Err(rustix::io::Errno::EXIST) if keep_both => continue,
            Err(e) => return Err(e.into()),
        }
    }
    Err(io::Error::other("No free destination name"))
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn names() {
        for n in ["", "..", "a/b", "."] {
            assert!(!leaf(n))
        }
        assert!(leaf("雨.txt"))
    }
    #[test]
    fn disappeared_or_replaced_volume_fails_closed() {
        let t = tempfile::tempdir().unwrap();
        let p = t.path().join("volume");
        fs::create_dir(&p).unwrap();
        let fd = open(&p, OFlags::DIRECTORY | OFlags::RDONLY, Mode::empty()).unwrap();
        let pinned = PathBuf::from(format!("/proc/self/fd/{}", fd.as_raw_fd()));
        same_directory(&p, &pinned).unwrap();
        fs::rename(&p, t.path().join("detached")).unwrap();
        assert!(same_directory(&p, &pinned).is_err());
        fs::create_dir(&p).unwrap();
        assert!(same_directory(&p, &pinned).is_err());
        assert!(fs::read_dir(p).unwrap().next().is_none());
    }
    #[test]
    fn partial_tree_leaves_no_published_or_staged_files() {
        use std::os::unix::net::UnixListener;
        let t = tempfile::tempdir().unwrap();
        let a = t.path().join("a");
        let b = t.path().join("b");
        fs::create_dir(&a).unwrap();
        fs::create_dir(&b).unwrap();
        fs::write(a.join("valid"), b"keep").unwrap();
        let _socket = UnixListener::bind(a.join("special")).unwrap();
        assert!(run(
            &a,
            &b,
            false,
            false,
            &AtomicBool::new(false),
            &AtomicU64::new(0)
        )
        .is_err());
        assert!(fs::read_dir(&b).unwrap().next().is_none());
        assert_eq!(fs::read(a.join("valid")).unwrap(), b"keep");
    }
    #[test]
    fn tree_and_conflicts() {
        let t = tempfile::tempdir().unwrap();
        let a = t.path().join("a");
        let b = t.path().join("b");
        fs::create_dir(&a).unwrap();
        fs::create_dir(&b).unwrap();
        fs::write(a.join(".雪"), b"x").unwrap();
        std::os::unix::fs::symlink("/missing", a.join("link")).unwrap();
        let c = AtomicBool::new(false);
        let bytes = AtomicU64::new(0);
        run(&a, &b, false, false, &c, &bytes).unwrap();
        assert_eq!(
            fs::read_link(b.join("a/link")).unwrap(),
            Path::new("/missing")
        );
        assert_eq!(bytes.load(Ordering::Relaxed), 1);
        assert!(run(&a, &a, false, false, &c, &bytes).is_err());
        assert!(run(&a, &b, false, false, &c, &bytes).is_err());
        assert!(run(&a, &b, true, true, &c, &bytes)
            .unwrap()
            .ends_with("a (copy 1)"));
        c.store(true, Ordering::Relaxed);
        assert!(run(&b, t.path(), false, false, &c, &bytes).is_err())
    }
}
