//! Login registry. The first directory to claim a filename wins, even on error.
//! Unlike the menu there is no recursion, AppStream lookup or NoDisplay filter.
use crate::{apps, launch};
use gio::{glib, prelude::*};
use rustix::fs::{self as rfs, Mode, OFlags, ResolveFlags};
use serde::Serialize;
use std::{
    collections::BTreeMap,
    env,
    fs::{self, File},
    io::{self, Read, Write},
    os::{fd::AsRawFd, unix::fs::MetadataExt},
    path::{Path, PathBuf},
};

pub mod session;
// Strip exactly the extension, not repeated components of the application ID.
fn stem(id: &str) -> &str {
    id.strip_suffix(".desktop").unwrap_or(id)
}
const GROUP: &str = "Desktop Entry";
const MASK: &str = "[Desktop Entry]\nHidden=true\nX-Aurora-Override=disabled\n";
const LIMIT: usize = 65536;
fn invalid() -> io::Error {
    io::Error::other("untrusted or invalid autostart configuration")
}
pub fn user_root() -> Option<PathBuf> {
    env::var_os("XDG_CONFIG_HOME")
        .map(PathBuf::from)
        .filter(|p| p.is_absolute())
        .or_else(|| {
            env::var_os("HOME")
                .map(PathBuf::from)
                .filter(|p| p.is_absolute())
                .map(|p| p.join(".config"))
        })
}
pub fn roots() -> Vec<PathBuf> {
    let dirs = env::var_os("XDG_CONFIG_DIRS")
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| "/etc/xdg".into());
    user_root()
        .into_iter()
        .chain(env::split_paths(&dirs).filter(|p| p.is_absolute()))
        .map(|p| p.join("autostart"))
        .collect()
}
fn trusted(f: &File) -> io::Result<()> {
    let m = f.metadata()?;
    if ![0, rustix::process::geteuid().as_raw()].contains(&m.uid()) || m.mode() & 0o022 != 0 {
        return Err(invalid());
    }
    // Positive list of local Linux filesystems; deny NFS, CIFS, FUSE and unknowns.
    if !matches!(
        rfs::fstatfs(f)?.f_type as u64,
        0xef53 | 0x58465342 | 0x9123683e | 0x01021994 | 0x794c7630 | 0x2fc12fc1
    ) {
        return Err(invalid());
    }
    Ok(())
}
fn opened(path: &Path, directory: bool) -> io::Result<File> {
    let flags = OFlags::CLOEXEC
        | if directory {
            OFlags::RDONLY | OFlags::DIRECTORY
        } else {
            OFlags::PATH
        };
    let f = File::from(rfs::openat2(
        rfs::CWD,
        path,
        flags,
        Mode::empty(),
        ResolveFlags::NO_SYMLINKS,
    )?);
    trusted(&f)?;
    Ok(f)
}
fn local_program(cmd: &str) -> bool {
    let p = Path::new(cmd);
    let resolved = if p.is_absolute() {
        p.to_owned()
    } else {
        let dirs = env::var_os("PATH").unwrap_or_default();
        let mut resolved = None;
        for dir in env::split_paths(&dirs) {
            if !dir.is_absolute() {
                return false;
            }
            let path = dir.join(cmd);
            if path.is_file() && rfs::access(&path, rfs::Access::EXEC_OK).is_ok() {
                resolved = Some(path);
                break;
            }
        }
        let Some(p) = resolved else { return false };
        p
    };
    rfs::open(resolved, OFlags::PATH | OFlags::CLOEXEC, Mode::empty()).is_ok_and(|fd| {
        let f = File::from(fd);
        trusted(&f).is_ok()
            && f.metadata()
                .is_ok_and(|m| m.is_file() && m.mode() & 0o6000 == 0)
    })
}
fn anchored(dir: &File) -> PathBuf {
    PathBuf::from(format!("/proc/self/fd/{}", dir.as_raw_fd()))
}
fn read_entry(dir: &File, id: &str) -> io::Result<String> {
    let f = File::from(rfs::openat(
        dir,
        id,
        OFlags::RDONLY | OFlags::NOFOLLOW | OFlags::NONBLOCK | OFlags::CLOEXEC,
        Mode::empty(),
    )?);
    trusted(&f)?;
    if !f.metadata()?.is_file() {
        return Err(invalid());
    }
    let mut s = String::new();
    f.take(LIMIT as u64 + 1).read_to_string(&mut s)?;
    if s.len() > LIMIT || s.contains('\0') {
        return Err(invalid());
    }
    Ok(s)
}
#[derive(Clone, Debug, Serialize)]
pub struct Entry {
    pub id: String,
    pub name: String,
    pub description: String,
    pub icon: String,
    pub user: bool,
    pub root_priority: usize,
    pub shadowed: usize,
    pub phase: u8,
    pub after: String,
    pub decision: &'static str,
    pub dbus: bool,
    #[serde(skip)]
    text: String,
    #[serde(skip)]
    exec: String,
    #[serde(skip)]
    path: PathBuf,
}
impl Entry {
    fn load(dir: &File, root: &Path, id: String, user: bool, root_priority: usize) -> Self {
        let path = root.join(&id);
        let mut e = Self {
            name: id.clone(),
            id,
            description: String::new(),
            icon: String::new(),
            user,
            root_priority,
            shadowed: 0,
            phase: 2,
            after: String::new(),
            decision: "unsafe-or-unreadable",
            dbus: false,
            text: String::new(),
            exec: String::new(),
            path,
        };
        let Ok(s) = read_entry(dir, &e.id) else {
            return e;
        };
        e.text = s;
        e.decision = e.evaluate().err().unwrap_or("eligible");
        e
    }
    fn evaluate(&mut self) -> Result<(), &'static str> {
        let k = glib::KeyFile::new();
        k.load_from_data(&self.text, glib::KeyFileFlags::KEEP_TRANSLATIONS)
            .map_err(|_| "invalid-entry")?;
        let get = |key| k.string(GROUP, key).ok();
        // Reject ambiguous syntax before passing the entry to two consumers.
        let mut keys = std::collections::HashSet::new();
        let mut main = false;
        let mut seen = false;
        for line in self.text.lines().map(str::trim) {
            if line.starts_with('[') {
                main = line == "[Desktop Entry]";
                if main && seen {
                    return Err("duplicate-group");
                }
                seen |= main;
            } else if main && !line.is_empty() && !line.starts_with('#') {
                let (key, _) = line.split_once('=').ok_or("invalid-entry")?;
                if !keys.insert(key.trim()) {
                    return Err("duplicate-key");
                }
            }
        }
        for key in [
            "Hidden",
            "DBusActivatable",
            "Terminal",
            "X-KDE-SubstituteUID",
        ] {
            if get(key).is_some_and(|s| !matches!(s.as_str(), "true" | "false")) {
                return Err("invalid-boolean");
            }
        }
        if let Ok(s) = k.locale_string(GROUP, "Name", None) {
            self.name = s.to_string()
        }
        // Keep this winner's presentation metadata even when it is disabled,
        // desktop-filtered or has a missing executable. Never consult a shadow.
        self.description = k
            .locale_string(GROUP, "Comment", None)
            .map(|s| s.to_string())
            .unwrap_or_default();
        self.icon = get("Icon").map(|s| s.to_string()).unwrap_or_default();
        self.dbus = get("DBusActivatable").as_deref() == Some("true");
        if get("Hidden").as_deref() == Some("true") {
            return Err("hidden");
        }
        self.phase = match get("X-KDE-autostart-phase").as_deref() {
            None | Some("2" | "Applications") => 2,
            Some("0" | "BaseDesktop") => 0,
            Some("1" | "DesktopServices") => 1,
            _ => return Err("unsupported-phase"),
        };
        self.after = get("X-KDE-autostart-after")
            .map(|s| s.to_string())
            .unwrap_or_default();
        let a = apps::parse_entry(&self.text, &self.path)?;
        if !a.dbus_activatable && !a.program().is_some_and(local_program) {
            return Err("untrusted-executable");
        }
        self.exec = a.login_exec();
        self.name = a.name;
        self.description = a.description;
        self.icon = a.icon_name;
        self.dbus = a.dbus_activatable;
        if self.dbus
            && !self
                .id
                .strip_suffix(".desktop")
                .is_some_and(|s| !s.starts_with(':') && gio::dbus_is_name(s))
        {
            return Err("invalid-bus-name");
        }
        if let Some(c) = get("X-KDE-autostart-condition").filter(|c| !c.is_empty()) {
            condition(c.as_str())?
        }
        if get("AutostartCondition").is_some() {
            return Err("unsupported-condition");
        }
        if keys.iter().any(|k| {
            k.starts_with("X-KDE-autostart-")
                && !matches!(
                    *k,
                    "X-KDE-autostart-condition" | "X-KDE-autostart-phase" | "X-KDE-autostart-after"
                )
        }) {
            return Err("unsupported-kde-key");
        }
        Ok(())
    }
    pub(crate) async fn submit(&self, children: &session::Children) -> Result<(), String> {
        if self.dbus {
            return launch::activate(stem(&self.id), None, None).await;
        }
        // Freeze the validated bytes; GIO must never reopen a subsequently replaced entry.
        let k = glib::KeyFile::new();
        k.load_from_data(&self.text, glib::KeyFileFlags::KEEP_TRANSLATIONS)
            .map_err(|_| "invalid-entry")?;
        k.set_string(GROUP, "Exec", &self.exec);
        let app = gio::DesktopAppInfo::from_keyfile(&k).ok_or("invalid-entry")?;
        launch::submit_child(&app, |pid| children.track(&self.id, pid))
    }
    fn bare_mask(&self) -> bool {
        self.text == MASK
            || self
                .text
                .lines()
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .eq(["[Desktop Entry]", "Hidden=true"])
    }
    pub fn can_toggle(&self) -> bool {
        matches!(
            self.decision,
            "eligible"
                | "desktop-filtered"
                | "missing-exec"
                | "missing-try-exec"
                | "condition-false"
        ) || self.user
            && self.decision == "hidden"
            && (self.bare_mask() || self.text.lines().any(|l| l.trim() == "Type=Application"))
    }
    pub fn removable(&self) -> bool {
        self.user && self.text.starts_with(ADDED)
    }
    pub fn remove(&self) -> io::Result<()> {
        if !self.removable() {
            return Err(invalid());
        }
        let dir = writable_dir()?;
        if read_entry(&dir, &self.id)? != self.text {
            return Err(invalid());
        }
        remove_exact(&dir, &self.id, &self.text)
    }
    pub fn toggle(&self) -> io::Result<()> {
        if !self.can_toggle() {
            return Err(invalid());
        }
        let dir = writable_dir()?;
        let path = anchored(&dir).join(&self.id);
        if !self.user {
            return create(&dir, &self.id, MASK);
        }
        let file = gio::File::for_path(&path);
        let info = file
            .query_info(
                "etag::value",
                gio::FileQueryInfoFlags::NOFOLLOW_SYMLINKS,
                gio::Cancellable::NONE,
            )
            .map_err(|_| invalid())?;
        let tag = info.attribute_string("etag::value").ok_or_else(invalid)?;
        if read_entry(&dir, &self.id)? != self.text {
            return Err(invalid());
        }
        if self.bare_mask() {
            return remove_exact(&dir, &self.id, &self.text);
        }
        let k = glib::KeyFile::new();
        k.load_from_data(
            &self.text,
            glib::KeyFileFlags::KEEP_TRANSLATIONS | glib::KeyFileFlags::KEEP_COMMENTS,
        )
        .map_err(|_| invalid())?;
        k.set_boolean(GROUP, "Hidden", self.decision != "hidden");
        file.replace_contents(
            k.to_data().as_bytes(),
            Some(tag.as_str()),
            false,
            gio::FileCreateFlags::PRIVATE | gio::FileCreateFlags::REPLACE_DESTINATION,
            gio::Cancellable::NONE,
        )
        .map_err(|_| invalid())?;
        Ok(())
    }
}
const ADDED: &str = "# Added via Aurora Startup Applications\n";
fn writable_dir() -> io::Result<File> {
    if rustix::process::geteuid().is_root() {
        return Err(invalid());
    }
    let root = user_root().ok_or_else(invalid)?;
    if root.starts_with("/etc") || root.starts_with("/usr") {
        return Err(invalid());
    }
    let parent = match opened(&root, true) {
        Ok(d) => d,
        Err(e) if e.kind() == io::ErrorKind::NotFound => {
            let d = opened(root.parent().ok_or_else(invalid)?, true)?;
            if d.metadata()?.uid() != rustix::process::geteuid().as_raw() {
                return Err(invalid());
            }
            rfs::mkdirat(
                &d,
                root.file_name().ok_or_else(invalid)?,
                Mode::from_bits_truncate(0o700),
            )?;
            opened(&root, true)?
        }
        Err(e) => return Err(e),
    };
    if parent.metadata()?.uid() != rustix::process::geteuid().as_raw() {
        return Err(invalid());
    }
    match rfs::mkdirat(&parent, "autostart", Mode::from_bits_truncate(0o700)) {
        Ok(()) | Err(rustix::io::Errno::EXIST) => (),
        Err(e) => return Err(e.into()),
    }
    let dir = opened(&root.join("autostart"), true)?;
    if dir.metadata()?.uid() != rustix::process::geteuid().as_raw() {
        return Err(invalid());
    }
    Ok(dir)
}
// Verify the file actually removed, not just a racy pre-unlink pathname. If
// another editor wins a race, restore without clobbering; retain both on conflict.
fn remove_exact(dir: &File, id: &str, expected: &str) -> io::Result<()> {
    let base = anchored(dir);
    let stash = tempfile::Builder::new()
        .prefix(".aurora-recover-")
        .tempdir_in(&base)?
        .keep();
    let held = File::open(&stash)?;
    if let Err(e) = rfs::renameat(dir, id, &held, "entry") {
        let _ = fs::remove_dir(&stash);
        return Err(e.into());
    }
    if read_entry(&held, "entry").is_ok_and(|s| s == expected) {
        fs::remove_file(stash.join("entry"))?;
        fs::remove_dir(stash)
    } else {
        if rfs::renameat_with(&held, "entry", dir, id, rfs::RenameFlags::NOREPLACE).is_ok() {
            let _ = fs::remove_dir(stash);
        }
        Err(invalid())
    }
}
fn create(dir: &File, id: &str, text: &str) -> io::Result<()> {
    if Path::new(id).file_name() != Some(id.as_ref()) {
        return Err(invalid());
    }
    let base = anchored(dir);
    let mut f = tempfile::NamedTempFile::new_in(&base)?;
    f.write_all(text.as_bytes())?;
    f.persist_noclobber(base.join(id))?;
    Ok(())
}
/// A single local program, not an arbitrary command line. Preparation has no
/// side effects. Confirm the canonical filename with the user before saving.
#[derive(PartialEq, Eq)]
pub struct ProgramChoice {
    path: PathBuf,
    device: u64,
    inode: u64,
    changed: (i64, i64),
}
impl ProgramChoice {
    pub fn prepare(path: &Path) -> io::Result<Self> {
        if !path.is_absolute() {
            return Err(invalid());
        }
        let path = path.canonicalize()?;
        let raw = path
            .to_str()
            .filter(|s| !s.chars().any(char::is_control))
            .ok_or_else(invalid)?;
        let file = opened(&path, false)?;
        let meta = file.metadata()?;
        if !meta.is_file() || meta.mode() & 0o6000 != 0 || !apps::executable(raw) {
            return Err(invalid());
        }
        let choice = Self {
            device: meta.dev(),
            inode: meta.ino(),
            changed: (meta.ctime(), meta.ctime_nsec()),
            path,
        };
        choice.entry()?;
        Ok(choice)
    }
    pub fn path(&self) -> &Path {
        &self.path
    }
    fn entry(&self) -> io::Result<(String, String)> {
        let raw = self.path.to_str().ok_or_else(invalid)?;
        let name = self
            .path
            .file_name()
            .and_then(|s| s.to_str())
            .ok_or_else(invalid)?;
        let id = format!("aurora-user-{name}.desktop");
        if id.len() > 255 {
            return Err(invalid());
        }
        let mut literal = String::from("\"");
        for c in raw.chars() {
            if matches!(c, '"' | '\\' | '`' | '$') {
                literal.push('\\')
            }
            literal.push(c)
        }
        literal.push('"');
        let k = glib::KeyFile::new();
        k.set_string(GROUP, "Type", "Application");
        k.set_string(GROUP, "Name", name);
        k.set_string(GROUP, "Exec", &literal);
        let text = format!("{ADDED}{}", k.to_data());
        // Use the same Exec restrictions and round-trip the exact program path.
        let app = apps::parse_entry(&text, Path::new(&id)).map_err(|_| invalid())?;
        if app.program() != Some(raw) {
            return Err(invalid());
        }
        Ok((id, text))
    }
    pub fn save_confirmed(&self) -> io::Result<()> {
        if *self != Self::prepare(&self.path)? {
            return Err(io::Error::other("Selected executable changed"));
        }
        let (id, text) = self.entry()?;
        if discover()?.iter().any(|e| e.id == id) {
            return Err(io::Error::new(
                io::ErrorKind::AlreadyExists,
                "Startup entry already exists",
            ));
        }
        create(&writable_dir()?, &id, &text)
    }
}
pub fn add_installed(id: &str) -> io::Result<()> {
    let a = apps::lookup(id).ok_or_else(invalid)?;
    let parent = opened(a.path().parent().ok_or_else(invalid)?, true)?;
    let s = read_entry(
        &parent,
        a.path()
            .file_name()
            .and_then(|v| v.to_str())
            .ok_or_else(invalid)?,
    )?;
    apps::parse_entry(&s, a.path()).map_err(|_| invalid())?;
    if discover()?.iter().any(|e| e.id == id) {
        return Err(invalid());
    }
    create(&writable_dir()?, id, &format!("{ADDED}{s}"))
}
// KConfig NoGlobals subset: simple rc basename, group and boolean key. Never
// interpret paths, localized/immutable keys, expansion or executable predicates.
fn condition(c: &str) -> Result<(), &'static str> {
    let parts: Vec<_> = c.split(':').collect();
    let [file, group, key, default] = parts.as_slice() else {
        return Err("unsupported-condition");
    };
    let simple = |s: &str| {
        !s.is_empty()
            && s.len() <= 128
            && s.bytes()
                .all(|b| b.is_ascii_alphanumeric() || b"._- ".contains(&b))
    };
    if !simple(file) || file.starts_with('.') || !simple(group) || !simple(key) {
        return Err("unsupported-condition");
    }
    let boolean = |s: &str| match s.to_ascii_lowercase().as_str() {
        "true" => Ok(()),
        "false" => Err("condition-false"),
        _ => Err("unsupported-condition"),
    };
    if !matches!(default.to_ascii_lowercase().as_str(), "true" | "false") {
        return Err("unsupported-condition");
    }
    let mut first = None;
    for root in roots() {
        let d = match opened(root.parent().ok_or("unsupported-condition")?, true) {
            Ok(f) => f,
            Err(e) if e.kind() == io::ErrorKind::NotFound => continue,
            _ => return Err("unsupported-condition"),
        };
        let s = match read_entry(&d, file) {
            Ok(s) => s,
            Err(e) if e.kind() == io::ErrorKind::NotFound => continue,
            _ => return Err("unsupported-condition"),
        };
        if s.contains("[$") || s.contains("][") {
            return Err("unsupported-condition");
        }
        let k = glib::KeyFile::new();
        k.load_from_data(&s, glib::KeyFileFlags::NONE)
            .map_err(|_| "unsupported-condition")?;
        if let Ok(v) = k.string(group, key) {
            first.get_or_insert(v);
        }
    }
    boolean(first.as_deref().unwrap_or(default))
}
pub fn discover() -> io::Result<Vec<Entry>> {
    let mut entries = BTreeMap::<String, Entry>::new();
    let mut budget = 4096;
    let roots = roots();
    if roots.len() > 32 {
        return Err(invalid());
    }
    for (priority, root) in roots.into_iter().enumerate() {
        let dir = match opened(&root, true) {
            Ok(d) => d,
            Err(e) if e.kind() == io::ErrorKind::NotFound => continue,
            Err(e) => return Err(e),
        };
        for item in fs::read_dir(anchored(&dir))? {
            if budget == 0 {
                return Err(invalid());
            }
            budget -= 1;
            let item = item?;
            let Ok(id) = item.file_name().into_string() else {
                continue;
            };
            if !id.ends_with(".desktop") {
                continue;
            }
            if let Some(e) = entries.get_mut(&id) {
                e.shadowed += 1;
                continue;
            }
            if entries.len() >= 512 {
                return Err(invalid());
            }
            let e = Entry::load(
                &dir,
                &root,
                id.clone(),
                user_root().as_deref() == root.parent(),
                priority,
            );
            entries.insert(id, e);
        }
    }
    Ok(entries.into_values().collect())
}
