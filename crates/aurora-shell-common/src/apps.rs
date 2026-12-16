//! Bounded XDG desktop entry discovery. Only the main group is executable;
//! user entries (including Hidden tombstones) shadow lower-priority IDs.
use gdk_pixbuf::Pixbuf;
use std::{
    collections::{HashMap, HashSet},
    env, fs,
    io::Read,
    os::unix::fs::PermissionsExt,
    path::{Path, PathBuf},
    process::{Child, Command},
};
pub struct App {
    pub name: String,
    pub id: String,
    pub description: String,
    pub search: String,
    pub icon: Option<Pixbuf>,
    icon_name: String,
    argv: Vec<String>,
    entry: PathBuf,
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
    let program = Path::new(&argv[0]).file_name()?.to_str()?;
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
fn executable(s: &str) -> bool {
    let check = |p: &Path| {
        fs::metadata(p).is_ok_and(|m| m.is_file() && m.permissions().mode() & 0o111 != 0)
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

fn load_icon(name: &str) -> Option<Pixbuf> {
    if name.is_empty() {
        return None;
    }
    let direct = Path::new(name);
    if direct.is_absolute() {
        return Pixbuf::from_file_at_scale(direct, 64, 64, true).ok();
    }
    // Desktop-entry Icon values are theme names, never executable paths.
    if name.contains('/')
        || name.contains("..")
        || name.contains(char::from(92))
        || name.contains('%')
    {
        return None;
    }
    let mut roots = Vec::new();
    if let Some(home) = env::var_os("XDG_DATA_HOME").filter(|v| !v.is_empty()) {
        roots.push(PathBuf::from(home));
    }
    roots.extend(env::split_paths(
        &env::var_os("XDG_DATA_DIRS")
            .filter(|v| !v.is_empty())
            .unwrap_or_else(|| "/usr/local/share:/usr/share".into()),
    ));
    for root in roots.into_iter().filter(|p| p.is_absolute()).take(32) {
        let scalable = root
            .join("icons/hicolor/scalable/apps")
            .join(format!("{name}.svg"));
        if scalable.is_file() {
            if let Ok(icon) = Pixbuf::from_file_at_scale(&scalable, 64, 64, true) {
                return Some(icon);
            }
        }
        for size in ["256x256", "128x128", "64x64", "48x48", "32x32"] {
            for ext in ["png", "svg"] {
                let candidate = root
                    .join("icons/hicolor")
                    .join(size)
                    .join("apps")
                    .join(format!("{name}.{ext}"));
                if candidate.is_file() {
                    if let Ok(icon) = Pixbuf::from_file_at_scale(&candidate, 64, 64, true) {
                        return Some(icon);
                    }
                }
            }
        }
        let pixmap = root.join("pixmaps").join(format!("{name}.png"));
        if pixmap.is_file() {
            if let Ok(icon) = Pixbuf::from_file_at_scale(&pixmap, 64, 64, true) {
                return Some(icon);
            }
        }
    }
    None
}

fn parse(s: &str, path: &Path) -> Option<App> {
    let mut main = false;
    let mut fields = HashMap::new();
    for line in s.lines() {
        let line = line.trim();
        if line.starts_with('[') {
            main = line == "[Desktop Entry]";
        } else if main && !line.starts_with('#') {
            if let Some((k, v)) = line.split_once('=') {
                fields.insert(k.trim(), v.trim());
            }
        }
    }
    let get = |k: &str| fields.get(k).copied().unwrap_or("");
    let aurora = |name: &str| matches!(name, "Aurora" | "X-Aurora");
    if get("Type") != "Application"
        || ["Hidden", "NoDisplay", "Terminal"]
            .iter()
            .any(|k| get(k) == "true")
        || (!get("TryExec").is_empty() && !executable(get("TryExec")))
        || (!get("OnlyShowIn").is_empty() && !get("OnlyShowIn").split(';').any(aurora))
        || get("NotShowIn").split(';').any(aurora)
    {
        return None;
    }
    let locale = ["LC_ALL", "LC_MESSAGES", "LANG"]
        .iter()
        .find_map(|k| env::var(k).ok().filter(|v| !v.is_empty()))
        .unwrap_or_default();
    let locale = locale.split('.').next().unwrap_or("");
    let lang = locale.split(['_', '@']).next().unwrap_or("");
    let localized = |key: &str| {
        fields
            .get(format!("{key}[{locale}]").as_str())
            .or_else(|| fields.get(format!("{key}[{lang}]").as_str()))
            .copied()
            .unwrap_or_else(|| get(key))
    };
    let name = unescape(localized("Name"))?;
    if name.is_empty() {
        return None;
    }
    let icon_name = unescape(get("Icon"))?;
    let argv = args(get("Exec"), &name, &icon_name, path)?;
    let desc = unescape(localized("Comment"))?;
    let wd = unescape(get("Path"))?;
    Some(App {
        search: format!(
            "{name} {} {} {desc}",
            localized("GenericName"),
            localized("Keywords")
        )
        .to_lowercase(),
        name,
        id: String::new(),
        description: desc,
        icon: None,
        icon_name,
        argv,
        entry: path.to_owned(),
        cwd: (!wd.is_empty()).then(|| PathBuf::from(wd)),
    })
}
pub fn discover(favorites: &str) -> Vec<App> {
    let mut roots = vec![];
    if let Some(home) = env::var_os("XDG_DATA_HOME")
        .filter(|v| !v.is_empty())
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
    let mut apps = scan(roots);
    let pinned: Vec<_> = favorites.split_whitespace().take(32).collect();
    apps.sort_by_key(|a| {
        pinned
            .iter()
            .position(|id| *id == a.id)
            .unwrap_or(usize::MAX)
    });
    apps
}
/// The SCTK renderer needs pixel buffers; GTK resolves GIcons in its selected
/// theme instead and must not rasterize a second catalogue.
pub fn discover_with_icons(favorites: &str) -> Vec<App> {
    let mut apps = discover(favorites);
    for a in &mut apps {
        a.icon = load_icon(&a.icon_name);
    }
    apps
}
fn scan(roots: Vec<PathBuf>) -> Vec<App> {
    let mut seen = HashSet::new();
    let mut apps = Vec::new();
    let mut budget = 8192;
    for root in roots.into_iter().filter(|p| p.is_absolute()).take(32) {
        let base = root.join("applications");
        let mut todo = vec![(base.clone(), 0)];
        while let Some((dir, depth)) = todo.pop() {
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
                if !ty.is_file() || p.extension().map_or(true, |s| s != "desktop") {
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
                let mut text = String::new();
                if fs::File::open(&p)
                    .and_then(|f| f.take(65537).read_to_string(&mut text))
                    .is_ok()
                    && text.len() <= 65536
                {
                    if let Some(mut app) = parse(&text, &p) {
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
    pub fn path(&self) -> &Path {
        &self.entry
    }
    pub fn matches_entry(&self, name: &str) -> bool {
        self.entry.file_name().and_then(|s| s.to_str()) == Some(name)
    }
    pub fn launch(&self) -> std::io::Result<Child> {
        self.launch_with_uri(None)
    }
    /// Only the Files trash widget supplies a URI; never pass typed search input.
    pub fn open_trash(&self) -> std::io::Result<Child> {
        self.launch_with_uri(Some("trash:///"))
    }
    fn launch_with_uri(&self, uri: Option<&str>) -> std::io::Result<Child> {
        if !executable(&self.argv[0]) {
            return Err(std::io::Error::new(
                std::io::ErrorKind::NotFound,
                "Desktop entry program unavailable",
            ));
        }
        let mut cmd = Command::new("/usr/bin/gio");
        cmd.arg("launch").arg(&self.entry);
        if let Some(uri) = uri {
            cmd.arg(uri);
        }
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
        let apps = scan(vec![user, sys]);
        assert_eq!(apps.len(), 1);
        assert!(apps[0].search.contains("notes"));
        assert_eq!(apps[0].argv[1], "--label=Editor");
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
