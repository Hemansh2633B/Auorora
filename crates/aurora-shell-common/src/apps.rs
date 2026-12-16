//! Bounded XDG desktop entry discovery. Only the main group is executable;
//! user entries (including Hidden tombstones) shadow lower-priority IDs.
use gdk_pixbuf::Pixbuf;
use std::{
    collections::{HashMap, HashSet},
    env, fs,
    io::Read,
    os::unix::fs::OpenOptionsExt,
    path::{Path, PathBuf},
    process::{Child, Command},
};
#[derive(Clone)]
pub struct App {
    pub name: String,
    pub id: String,
    pub description: String,
    pub generic_name: String,
    pub keywords: Vec<String>,
    pub no_display: bool,
    pub search: String,
    pub icon: Option<Pixbuf>,
    pub icon_name: String,
    pub categories: Vec<String>,
    pub mime_types: Vec<String>,
    pub actions: Vec<String>,
    pub startup_wm_class: String,
    pub startup_notify: bool,
    pub dbus_activatable: bool,
    pub terminal: bool,
    pub extensions: std::collections::BTreeMap<String, String>,
    argv: Vec<String>,
    entry: PathBuf,
    desktop_info: std::rc::Rc<std::cell::OnceCell<Option<gio::DesktopAppInfo>>>,
    cwd: Option<PathBuf>,
}
fn unescape(s: &str) -> Option<String> {
    let mut out = String::new();
    let mut it = s.chars();
    while let Some(c) = it.next() {
        out.push(if c == '\\' {
            match it.next()? {
                's' => ' ',
                'n' => '\n',
                't' => '\t',
                'r' => '\r',
                '\\' => '\\',
                _ => return None,
            }
        } else {
            c
        });
    }
    Some(out)
}
// A semicolon can be part of a list element; splitting the raw value loses it.
fn list_values(raw: &str) -> Option<Vec<String>> {
    let mut list = Vec::new();
    let mut token = String::new();
    let mut chars = raw.chars();
    while let Some(c) = chars.next() {
        match c {
            ';' if !token.is_empty() => list.push(std::mem::take(&mut token)),
            ';' => (),
            '\\' => token.push(match chars.next()? {
                ';' => ';',
                's' => ' ',
                'n' => '\n',
                't' => '\t',
                'r' => '\r',
                '\\' => '\\',
                _ => return None,
            }),
            c => token.push(c),
        }
    }
    if !token.is_empty() {
        list.push(token);
    }
    Some(list)
}
fn args(raw: &str, name: &str, icon: &str, path: &Path) -> Option<Vec<String>> {
    let text = unescape(raw)?;
    let mut words = Vec::new();
    let mut word = String::new();
    let mut quoted = false;
    let mut started = false;
    let mut it = text.chars();
    while let Some(c) = it.next() {
        match c {
            '"' => {
                quoted = !quoted;
                started = true
            }
            '\\' if quoted => {
                let c = it.next()?;
                if !"\"`$\\".contains(c) {
                    return None;
                }
                word.push(c);
                started = true
            }
            c if !quoted && c.is_whitespace() => {
                if started {
                    words.push(std::mem::take(&mut word));
                    started = false
                }
            }
            c if !quoted && "'\\><~|&;$*?#()`".contains(c) => return None,
            c => {
                word.push(c);
                started = true
            }
        }
    }
    if quoted {
        return None;
    }
    if started {
        words.push(word)
    }
    if words.is_empty() || words[0].is_empty() || words[0].contains(['%', '=']) {
        return None;
    }
    let mut argv = Vec::new();
    let mut document_code = false;
    for w in words {
        match w.as_str() {
            "%i" => {
                if !icon.is_empty() {
                    argv.extend(["--icon".into(), icon.into()]);
                }
            }
            _ => {
                let mut arg = String::new();
                let mut it = w.chars();
                let mut omitted = false;
                while let Some(c) = it.next() {
                    if c != '%' {
                        arg.push(c);
                        continue;
                    }
                    match it.next()? {
                        '%' => arg.push('%'),
                        'c' => arg.push_str(name),
                        'k' => arg.push_str(path.to_str()?),
                        code @ ('f' | 'F' | 'u' | 'U') => {
                            if document_code || (matches!(code, 'F' | 'U') && w.len() != 2) {
                                return None;
                            }
                            document_code = true;
                            omitted = true;
                        }
                        'd' | 'D' | 'n' | 'N' | 'v' | 'm' => omitted = true,
                        _ => return None,
                    }
                }
                if !omitted || !arg.is_empty() {
                    argv.push(arg)
                }
            }
        }
    }
    let program = Path::new(argv.first()?).file_name()?.to_str()?;
    // This launcher deliberately supports direct programs, not command-string
    // interpreters or env's split-string mode. Entries are not a sandbox.
    if matches!(
        program,
        "sh" | "bash" | "dash" | "zsh" | "ksh" | "fish" | "env"
    ) {
        return None;
    }
    Some(argv)
}
pub(crate) fn executable(s: &str) -> bool {
    let check = |p: &Path| {
        fs::metadata(p).is_ok_and(|m| {
            m.is_file() && rustix::fs::access(p, rustix::fs::Access::EXEC_OK).is_ok()
        })
    };
    let p = Path::new(s);
    if p.is_absolute() {
        check(p)
    } else {
        !s.contains('/')
            && env::split_paths(&env::var_os("PATH").unwrap_or_default())
                .filter(|p| p.is_absolute())
                .any(|p| check(&p.join(s)))
    }
}

fn parse(s: &str, path: &Path) -> Option<App> {
    parse_entry(s, path).ok()
}
pub(crate) fn parse_entry(s: &str, path: &Path) -> Result<App, &'static str> {
    let mut main = false;
    let mut action_group = None;
    let mut action_exec = HashMap::new();
    let mut fields = HashMap::new();
    for line in s.lines() {
        let line = line.trim();
        if line.starts_with('[') {
            main = line == "[Desktop Entry]";
            action_group = line
                .strip_prefix("[Desktop Action ")
                .and_then(|s| s.strip_suffix(']'));
            if let Some(key) = action_group {
                action_exec.entry(key).or_insert("");
            }
        } else if main && !line.starts_with('#') {
            if let Some((k, v)) = line.split_once('=') {
                fields.insert(k.trim(), v.trim());
            }
        } else if let (Some(key), Some(exec)) = (action_group, line.strip_prefix("Exec=")) {
            action_exec.insert(key, exec.trim());
        }
    }
    let get = |k: &str| fields.get(k).copied().unwrap_or("");
    let current = env::var("XDG_CURRENT_DESKTOP").unwrap_or_else(|_| "Aurora:X-Aurora".into());
    let aurora = |name: &str| !name.is_empty() && current.split(':').any(|s| s == name);
    if get("Hidden") == "true" {
        return Err("hidden");
    }
    if get("X-KDE-SubstituteUID") == "true" || get("Type") != "Application" {
        return Err("invalid-type-or-elevation");
    }
    if fields.contains_key("OnlyShowIn") && fields.contains_key("NotShowIn") {
        return Err("conflicting-desktop-filters");
    }
    if fields.contains_key("OnlyShowIn") && !get("OnlyShowIn").split(';').any(aurora)
        || get("NotShowIn").split(';').any(aurora)
    {
        return Err("desktop-filtered");
    }
    if !get("TryExec").is_empty() && !unescape(get("TryExec")).is_some_and(|v| executable(&v)) {
        return Err("missing-try-exec");
    }
    let locale = ["LC_ALL", "LC_MESSAGES", "LANG"]
        .iter()
        .find_map(|k| env::var(k).ok().filter(|v| !v.is_empty()))
        .unwrap_or_default();
    let variants = locale_candidates(&locale);
    let localized = |key: &str| {
        variants
            .iter()
            .find_map(|tag| fields.get(format!("{key}[{tag}]").as_str()).copied())
            .unwrap_or_else(|| get(key))
    };
    let name = unescape(localized("Name")).ok_or("invalid-entry")?;
    if name.is_empty() {
        return Err("invalid-entry");
    }
    let icon_name = unescape(get("Icon")).ok_or("invalid-entry")?;
    let dbus_activatable = get("DBusActivatable") == "true";
    let argv = if get("Exec").is_empty() && dbus_activatable {
        vec![]
    } else {
        args(get("Exec"), &name, &icon_name, path).ok_or("invalid-exec")?
    };
    if !dbus_activatable && !argv.first().is_some_and(|arg| executable(arg)) {
        return Err("missing-exec");
    }
    let generic_name = unescape(localized("GenericName")).ok_or("invalid-entry")?;
    let keywords = list_values(localized("Keywords")).ok_or("invalid-entry")?;
    let desc = unescape(localized("Comment")).ok_or("invalid-entry")?;
    let wd = unescape(get("Path")).ok_or("invalid-entry")?;
    let actions = list_values(get("Actions"))
        .ok_or("invalid-entry")?
        .into_iter()
        .filter(|key| {
            action_exec.get(key.as_str()).is_some_and(|exec| {
                (dbus_activatable && exec.is_empty())
                    || args(exec, &name, &icon_name, path).is_some()
            })
        })
        .collect();
    Ok(App {
        search: format!(
            "{name} {} {} {desc} {} {} {}",
            generic_name,
            keywords.join(" "),
            get("Categories"),
            get("StartupWMClass"),
            format_args!("{} {}", localized("X-KDE-Keywords"), get("X-KDE-AliasFor"))
        )
        .to_lowercase(),
        name,
        id: String::new(),
        description: desc,
        generic_name,
        keywords,
        no_display: get("NoDisplay") == "true",
        icon: None,
        categories: list_values(get("Categories")).ok_or("invalid-entry")?,
        mime_types: list_values(get("MimeType")).ok_or("invalid-entry")?,
        actions,
        startup_wm_class: get("StartupWMClass").into(),
        startup_notify: get("StartupNotify") == "true",
        terminal: get("Terminal") == "true",
        dbus_activatable,
        extensions: fields
            .iter()
            .filter(|(k, _)| k.starts_with("X-KDE-"))
            .map(|(k, v)| ((*k).to_owned(), (*v).to_owned()))
            .collect(),
        icon_name,
        argv,
        entry: path.to_owned(),
        desktop_info: Default::default(),
        cwd: (!wd.is_empty()).then(|| PathBuf::from(wd)),
    })
}
fn locale_candidates(locale: &str) -> Vec<String> {
    let (base, modifier) = locale
        .split_once('@')
        .map_or((locale, None), |(a, b)| (a, Some(b)));
    let base = base.split('.').next().unwrap_or("");
    let lang = base.split('_').next().unwrap_or(base);
    let mut names = vec![];
    if let Some(m) = modifier {
        names.push(format!("{base}@{m}"));
    }
    names.push(base.into());
    if base != lang {
        if let Some(m) = modifier {
            names.push(format!("{lang}@{m}"));
        }
        names.push(lang.into());
    }
    names
}
fn roots() -> Vec<PathBuf> {
    let mut roots = vec![];
    if let Some(home) = env::var_os("XDG_DATA_HOME")
        .filter(|v| Path::new(v).is_absolute())
        .map(PathBuf::from)
        .or_else(|| env::var_os("HOME").map(|p| PathBuf::from(p).join(".local/share")))
    {
        roots.push(home)
    }
    roots.extend(env::split_paths(
        &env::var_os("XDG_DATA_DIRS")
            .filter(|v| !v.is_empty())
            .unwrap_or_else(|| "/usr/local/share:/usr/share".into()),
    ));
    roots
}
/// Snapshot cache per UI thread. A dirty watch is discarded along with all
/// derived data. No worker thread or permanent service is needed to stay idle.
struct Snapshot {
    generation: u64,
    apps: Vec<App>,
    watch: Option<rustix::fd::OwnedFd>,
    theme: Option<String>,
}
impl Snapshot {
    fn fresh(&self) -> bool {
        let Some(fd) = self.watch.as_ref() else {
            return false;
        };
        let mut buf = [std::mem::MaybeUninit::uninit(); 4096];
        matches!(
            rustix::fs::inotify::Reader::new(fd, &mut buf).next(),
            Err(rustix::io::Errno::AGAIN)
        )
    }
}
thread_local! {static CACHE:std::cell::RefCell<Option<Snapshot>>=const {std::cell::RefCell::new(None)};}
fn observe(watch: &mut Option<rustix::fd::OwnedFd>, p: &Path) {
    use rustix::fs::inotify::{self, WatchFlags};
    if let Some(fd) = watch.as_ref() {
        let target = p.ancestors().find(|q| q.exists());
        let flags = WatchFlags::CREATE
            | WatchFlags::DELETE
            | WatchFlags::CLOSE_WRITE
            | WatchFlags::MOVED_FROM
            | WatchFlags::MOVED_TO
            | WatchFlags::ATTRIB
            | WatchFlags::MOVE_SELF
            | WatchFlags::DELETE_SELF;
        if !target.is_some_and(|q| inotify::add_watch(fd, q, flags).is_ok()) {
            *watch = None;
        }
    }
}
fn with_snapshot<T>(f: impl FnOnce(&mut Snapshot) -> T) -> T {
    CACHE.with_borrow_mut(|cache| {
        if !cache.as_ref().is_some_and(Snapshot::fresh) {
            use rustix::fs::inotify::{self, CreateFlags};
            let mut watch = inotify::init(CreateFlags::CLOEXEC | CreateFlags::NONBLOCK).ok();
            let apps = scan(roots(), |p| observe(&mut watch, p));
            let generation = cache.as_ref().map_or(1, |s| s.generation.wrapping_add(1));
            *cache = Some(Snapshot {
                generation,
                apps,
                watch,
                theme: None,
            });
        }
        f(cache.as_mut().unwrap())
    })
}
/// NoDisplay suppresses a menu entry, not an explicit MIME association.
/// Hidden tombstones and failed visibility/launch policy checks never enter this snapshot.
pub(crate) fn lookup(id: &str) -> Option<App> {
    with_snapshot(|s| s.apps.iter().find(|a| a.id == id).cloned())
}
pub(crate) fn registered_ids() -> HashSet<String> {
    with_snapshot(|s| s.apps.iter().map(|a| a.id.clone()).collect())
}
fn catalog(favorites: &str, theme: Option<&str>) -> Vec<App> {
    let mut apps = with_snapshot(|snapshot| {
        if let Some(name) = theme.filter(|t| Some(*t) != snapshot.theme.as_deref()) {
            let theme = crate::icons::Theme::new(
                &roots(),
                env::var_os("HOME").map(|h| PathBuf::from(h).join(".icons")),
                name,
                64,
                |p| observe(&mut snapshot.watch, p),
            );
            let mut memo = HashMap::new();
            for a in snapshot.apps.iter_mut().filter(|a| !a.no_display) {
                a.icon = memo
                    .entry(&a.icon_name)
                    .or_insert_with(|| {
                        theme.find(&a.icon_name).and_then(|p| {
                            observe(&mut snapshot.watch, &p);
                            Pixbuf::from_file_at_scale(p, 64, 64, true).ok()
                        })
                    })
                    .clone();
            }
            snapshot.theme = Some(name.into());
        }
        snapshot
            .apps
            .iter()
            .filter(|a| !a.no_display)
            .cloned()
            .collect::<Vec<_>>()
    });
    let pinned: Vec<_> = favorites.split_whitespace().take(32).collect();
    apps.sort_by_key(|a| {
        pinned
            .iter()
            .position(|id| *id == a.id)
            .unwrap_or(usize::MAX)
    });
    apps
}
/// A duplicated descriptor for readiness only. The cache owns/drains events.
/// Re-arm after every generation change (the old watch set has been retired).
pub fn changes_since(previous: u64) -> Option<(u64, Option<rustix::fd::OwnedFd>)> {
    CACHE.with_borrow(|c| {
        let s = c.as_ref()?;
        if s.generation == previous {
            return None;
        }
        Some((
            s.generation,
            s.watch.as_ref().and_then(|fd| fd.try_clone().ok()),
        ))
    })
}
pub fn discover(favorites: &str) -> Vec<App> {
    catalog(favorites, None)
}
pub fn discover_with_icons(favorites: &str, theme: &str) -> Vec<App> {
    catalog(
        favorites,
        Some(if theme.is_empty() { "hicolor" } else { theme }),
    )
}
/// Match exact desktop identity before trying a *unique* StartupWMClass.
/// A class or app_id is presentation metadata, never authority to control a window.
pub fn identify<'a>(apps: &'a [App], raw: &str) -> Option<&'a App> {
    if raw.is_empty() {
        return None;
    }
    let stem = raw.strip_suffix(".desktop").unwrap_or(raw);
    apps.iter()
        .find(|a| a.id.strip_suffix(".desktop") == Some(stem))
        .or_else(|| {
            let mut m = apps
                .iter()
                .filter(|a| a.startup_wm_class.eq_ignore_ascii_case(raw));
            let first = m.next()?;
            m.next().is_none().then_some(first)
        })
}
fn scan(roots: Vec<PathBuf>, mut observe: impl FnMut(&Path)) -> Vec<App> {
    let mut seen = HashSet::new();
    let mut apps = Vec::new();
    let mut budget = 8192;
    let mut xml_budget = 8 * 1024 * 1024;
    for root in roots.into_iter().filter(|p| p.is_absolute()).take(32) {
        let metainfo = root.join("metainfo");
        observe(&metainfo);
        let base = root.join("applications");
        let mut todo = vec![(base.clone(), 0)];
        while let Some((dir, depth)) = todo.pop() {
            observe(&dir);
            let Ok(rd) = dir.read_dir() else { continue };
            for e in rd.flatten() {
                if apps.len() >= 2048 {
                    break;
                }
                if budget == 0 {
                    break;
                }
                budget -= 1;
                let Ok(ty) = e.file_type() else { continue };
                let p = e.path();
                if ty.is_dir() && depth < 6 {
                    todo.push((p, depth + 1));
                    continue;
                }
                if !(ty.is_file() || (ty.is_symlink() && p.is_file()))
                    || p.extension().map_or(true, |s| s != "desktop")
                {
                    continue;
                }
                let id = p
                    .strip_prefix(&base)
                    .unwrap()
                    .to_string_lossy()
                    .replace('/', "-");
                if !seen.insert(id.clone()) {
                    continue;
                }
                if ty.is_symlink() {
                    observe(&p);
                }
                let mut text = String::new();
                if fs::OpenOptions::new()
                    .read(true)
                    .custom_flags(rustix::fs::OFlags::NONBLOCK.bits() as i32)
                    .open(&p)
                    .and_then(|f| {
                        if f.metadata()?.is_file() {
                            Ok(f)
                        } else {
                            Err(std::io::Error::other("not a desktop file"))
                        }
                    })
                    .and_then(|f| f.take(65537).read_to_string(&mut text))
                    .is_ok()
                    && text.len() <= 65536
                {
                    if let Some(mut app) = parse(&text, &p) {
                        app.search.push(' ');
                        app.search.push_str(&id.to_lowercase());
                        if xml_budget > 0 {
                            let meta = metainfo
                                .join(format!("{}.metainfo.xml", id.trim_end_matches(".desktop")));
                            if let Some(terms) = crate::metainfo::terms(&meta, &id, &mut xml_budget)
                            {
                                app.search.push_str(&terms);
                            }
                        }
                        app.id = id;
                        apps.push(app);
                    }
                }
            }
        }
    }
    apps.sort_by_cached_key(|a| a.name.to_lowercase());
    apps
}
impl App {
    /// Serialize already expanded zero-document argv for GIO's keyfile loader.
    /// g_shell_quote is quoting only, never execution. GIO performs its own
    /// percent expansion before g_shell_parse_argv, so protect literal percents.
    pub(crate) fn login_exec(&self) -> String {
        self.argv
            .iter()
            .map(|s| {
                gio::glib::shell_quote(s.replace('%', "%%"))
                    .to_string_lossy()
                    .into_owned()
            })
            .collect::<Vec<_>>()
            .join(" ")
    }
    pub(crate) fn program(&self) -> Option<&str> {
        self.argv.first().map(String::as_str)
    }
    pub fn desktop_info(&self) -> Option<gio::DesktopAppInfo> {
        self.desktop_info
            .get_or_init(|| gio::DesktopAppInfo::from_filename(&self.entry))
            .clone()
    }
    pub fn path(&self) -> &Path {
        &self.entry
    }
    pub fn matches_entry(&self, name: &str) -> bool {
        self.id == name
    }
    pub fn launch(&self) -> std::io::Result<Child> {
        self.launch_files(&[])
    }
    /// Open the real GIO trash provider.
    pub fn open_trash(&self) -> std::io::Result<Child> {
        self.launch_files(&["trash:///"])
    }
    pub fn launch_files(&self, targets: &[&str]) -> std::io::Result<Child> {
        self.launch_with_token(targets, None)
    }
    pub fn launch_with_token(
        &self,
        targets: &[&str],
        token: Option<&str>,
    ) -> std::io::Result<Child> {
        if !self.entry.is_file()
            || (!self.dbus_activatable && !self.argv.first().is_some_and(|a| executable(a)))
        {
            return Err(std::io::Error::new(
                std::io::ErrorKind::NotFound,
                "Desktop entry program unavailable",
            ));
        }
        if targets.len() > 256
            || targets
                .iter()
                .any(|s| s.is_empty() || s.len() > 8192 || s.contains('\0'))
        {
            return Err(std::io::Error::new(
                std::io::ErrorKind::InvalidInput,
                "invalid desktop launch target",
            ));
        }
        let mut cmd = Command::new(env::current_exe()?);
        cmd.env_remove("XDG_ACTIVATION_TOKEN")
            .env_remove("DESKTOP_STARTUP_ID");
        if let Some(token) = token {
            cmd.env("XDG_ACTIVATION_TOKEN", token);
        }
        cmd.arg("--launch-id").arg(&self.id).args(targets);
        // Never accidentally launch an X11 client on Winit's *host* display.
        cmd.env_remove("DISPLAY").env_remove("XAUTHORITY");
        if let (Some(runtime), Ok(socket)) =
            (env::var_os("XDG_RUNTIME_DIR"), env::var("WAYLAND_DISPLAY"))
        {
            if !socket.contains('/') {
                let dir = PathBuf::from(runtime).join(format!("aurora-x11-{socket}"));
                if let Ok(f) = fs::File::open(dir.join("display")) {
                    let mut n = String::new();
                    if f.take(6).read_to_string(&mut n).is_ok()
                        && n.parse::<u16>().is_ok_and(|v| (200..4000).contains(&v))
                    {
                        cmd.env("DISPLAY", format!(":{n}"))
                            .env("XAUTHORITY", dir.join("authority"));
                    }
                }
            }
        }

        if let Some(dir) = self.cwd.clone().or_else(|| {
            env::var_os("HOME")
                .map(PathBuf::from)
                .filter(|p| p.is_absolute())
        }) {
            cmd.current_dir(dir);
        }
        cmd.spawn()
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn registered_and_legacy_desktop_filters() {
        for (key, visible) in [
            ("OnlyShowIn=X-Aurora;", true),
            ("OnlyShowIn=Aurora;", true),
            ("OnlyShowIn=GNOME;", false),
            ("NotShowIn=X-Aurora;", false),
        ] {
            let entry =
                format!("[Desktop Entry]\nType=Application\nName=Example\nExec=/bin/true\n{key}\n");
            assert_eq!(
                parse(&entry, Path::new("example.desktop")).is_some(),
                visible,
                "{key}"
            );
        }
    }
    #[test]
    fn precedence_and_metadata() {
        let root = env::temp_dir().join(format!("aurora-entries-{}", std::process::id()));
        fs::create_dir(&root).unwrap();
        let user = root.join("user");
        let sys = root.join("global");
        for d in [&user, &sys] {
            fs::create_dir_all(d.join("applications/nested")).unwrap();
        }
        let entry="[Desktop Entry]\nType=Application\nName=Editor\nGenericName=Text Tool\nKeywords=notes;\nExec=/bin/echo --label=%c %k %f %%";
        fs::write(sys.join("applications/nested/editor.desktop"), entry).unwrap();
        fs::write(
            user.join("applications/nested-editor.desktop"),
            format!("{entry}\nHidden=true"),
        )
        .unwrap();
        for (key, value) in [
            ("NoDisplay", "true"),
            ("TryExec", "/no/such/aurora/app"),
            ("Type", "Link"),
            ("Exec", "/bin/sh -c true"),
        ] {
            fs::write(
                user.join(format!("applications/{key}.desktop")),
                format!("{entry}\n{key}={value}"),
            )
            .unwrap();
        }
        fs::write(sys.join("applications/valid.desktop"), entry).unwrap();
        let apps = scan(vec![user, sys], |_| {});
        assert_eq!(apps.iter().filter(|a| !a.no_display).count(), 1);
        assert_eq!(apps.iter().filter(|a| a.no_display).count(), 1);
        assert_eq!(list_values(r"C;A\;B;D\sE;").unwrap(), ["C", "A;B", "D E"]);
        assert!(apps[0].search.contains("notes"));
        assert_eq!(apps[0].argv[1], "--label=Editor");
        fs::remove_dir_all(root).unwrap();
    }
    #[test]
    fn exported_metadata_and_identity() {
        assert_eq!(
            locale_candidates("sr_RS.UTF-8@latin"),
            ["sr_RS@latin", "sr_RS", "sr@latin", "sr"]
        );
        let root = env::temp_dir().join(format!("aurora-export-{}", std::process::id()));
        let dir = root.join("exports/share/applications");
        fs::create_dir_all(&dir).unwrap();
        let registered = root.join("entry");
        fs::write(&registered,"[Desktop Entry]\nType=Application\nName=Editor\nGenericName=Text Tool\nTerminal=true\nDBusActivatable=true\nStartupNotify=true\nStartupWMClass=External\nCategories=Office;\nMimeType=text/plain;x-scheme-handler/example;\nActions=Compose;\nIcon=/tmp/icon.svg\nX-KDE-AliasFor=legacy-editor.desktop\n[Desktop Action Compose]\nName=Compose").unwrap();
        std::os::unix::fs::symlink(&registered, dir.join("org.example.Editor.desktop")).unwrap();
        let mut list = scan(vec![root.join("exports/share")], |_| {});
        assert_eq!(list.len(), 1);
        let a = &list[0];
        assert!(a.terminal && a.startup_notify && a.dbus_activatable);
        assert!(a.search.contains("legacy-editor"));
        assert_eq!(a.actions, ["Compose"]);
        assert_eq!(a.mime_types.len(), 2);
        assert_eq!(identify(&list, "external").unwrap().id, a.id);
        let mut other = a.clone();
        other.id = "different.desktop".into();
        list.push(other);
        assert!(identify(&list, "External").is_none());
        assert!(identify(&list, "org.example.Editor").is_some());
        fs::remove_dir_all(root).unwrap();
    }
    #[test]
    fn no_shell_or_unexpanded_codes() {
        let p = Path::new("/a.desktop");
        assert_eq!(
            args("app \"a b\" %c %i %U %%", "two words", "icon", p).unwrap(),
            ["app", "a b", "two words", "--icon", "icon", "%"]
        );
        for bad in ["%u app", "app %x", "app a;echo", "app \"unterminated"] {
            assert!(args(bad, "", "", p).is_none())
        }
        assert!(parse(
            "[Desktop Entry]\nType=Application\nName=A\nExec=true\nHidden=true",
            p
        )
        .is_none());
    }
}
