//! Login registry. The first directory to claim a filename wins, even on error.
//! Unlike the menu there is no recursion, AppStream lookup or NoDisplay filter.
use crate::{apps, launch};
use gio::glib;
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
    let flags = OFlags::RDONLY
        | OFlags::CLOEXEC
        | OFlags::NONBLOCK
        | if directory {
            OFlags::DIRECTORY
        } else {
            OFlags::empty()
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
    pub shadowed: usize,
    pub phase: u8,
    pub after: String,
    pub decision: &'static str,
    pub dbus: bool,
    #[serde(skip)]
    text: String,
    #[serde(skip)]
    path: PathBuf,
}
impl Entry {
    fn load(dir: &File, root: &Path, id: String, user: bool) -> Self {
        let path = root.join(&id);
        let mut e = Self {
            name: id.clone(),
            id,
            description: String::new(),
            icon: String::new(),
            user,
            shadowed: 0,
            phase: 2,
            after: String::new(),
            decision: "unsafe-or-unreadable",
            dbus: false,
            text: String::new(),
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
        if get("X-KDE-autostart-condition").is_some_and(|s| !s.is_empty())
            || get("AutostartCondition").is_some()
        {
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
    pub(crate) async fn submit(&self) -> Result<(), String> {
        if self.dbus {
            return launch::activate(self.id.trim_end_matches(".desktop"), None, None).await;
        }
        // Freeze the validated bytes; GIO must never reopen a subsequently replaced entry.
        let k = glib::KeyFile::new();
        k.load_from_data(&self.text, glib::KeyFileFlags::KEEP_TRANSLATIONS)
            .map_err(|_| "invalid-entry")?;
        let app = gio::DesktopAppInfo::from_keyfile(&k).ok_or("invalid-entry")?;
        launch::submit(&app, &[], None).await
    }
    pub fn can_toggle(&self) -> bool {
        !self.user && self.decision != "hidden" || self.text == MASK
    }
    pub fn toggle(&self) -> io::Result<()> {
        if !self.can_toggle() || rustix::process::geteuid().is_root() {
            return Err(invalid());
        }
        let root = user_root().ok_or_else(invalid)?.join("autostart");
        fs::create_dir_all(&root)?;
        let dir = opened(&root, true)?;
        let path = anchored(&dir).join(&self.id);
        if self.user {
            if read_entry(&dir, &self.id)? != MASK {
                return Err(invalid());
            }
            fs::remove_file(path)
        } else {
            let mut file = tempfile::NamedTempFile::new_in(anchored(&dir))?;
            file.write_all(MASK.as_bytes())?;
            file.persist_noclobber(path)?;
            Ok(())
        }
    }
}
pub fn discover() -> io::Result<Vec<Entry>> {
    let mut entries = BTreeMap::<String, Entry>::new();
    let mut budget = 4096;
    let roots = roots();
    if roots.len() > 32 {
        return Err(invalid());
    }
    for root in roots {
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
            );
            entries.insert(id, e);
        }
    }
    Ok(entries.into_values().collect())
}
