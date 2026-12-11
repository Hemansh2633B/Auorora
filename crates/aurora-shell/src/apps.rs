//! Bounded XDG desktop entry discovery. Only the main group is executable;
//! user entries (including Hidden tombstones) shadow lower-priority IDs.
use std::{
    collections::{HashMap, HashSet},
    env, fs,
    io::Read,
    os::unix::fs::PermissionsExt,
    path::{Path, PathBuf},
    process::{Child, Command},
};
#[derive(Debug)]
pub struct App {
    pub name: String,
    pub description: String,
    pub search: String,
    argv: Vec<String>,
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
    for w in words {
        match w.as_str() {
            "%f" | "%F" | "%u" | "%U" => (),
            "%c" => argv.push(name.to_owned()),
            "%k" => argv.push(path.to_str()?.into()),
            "%i" => {
                if !icon.is_empty() {
                    argv.extend(["--icon".into(), icon.into()]);
                }
            }
            _ => {
                let mut arg = String::new();
                let mut it = w.chars();
                while let Some(c) = it.next() {
                    if c == '%' && it.next() != Some('%') {
                        return None;
                    }
                    arg.push(c);
                }
                argv.push(arg)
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
    if get("Type") != "Application"
        || ["Hidden", "NoDisplay", "Terminal"]
            .iter()
            .any(|k| get(k) == "true")
        || (!get("TryExec").is_empty() && !executable(get("TryExec")))
        || (!get("OnlyShowIn").is_empty() && !get("OnlyShowIn").split(';').any(|d| d == "Aurora"))
        || get("NotShowIn").split(';').any(|d| d == "Aurora")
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
    let argv = args(get("Exec"), &name, get("Icon"), path)?;
    let desc = unescape(localized("Comment"))?;
    Some(App {
        search: format!(
            "{name} {} {} {desc}",
            localized("GenericName"),
            localized("Keywords")
        )
        .to_lowercase(),
        name,
        description: desc,
        argv,
        cwd: (!get("Path").is_empty()).then(|| PathBuf::from(get("Path"))),
    })
}
pub fn discover() -> Vec<App> {
    let mut roots = vec![];
    if let Some(home) = env::var_os("XDG_DATA_HOME")
        .map(PathBuf::from)
        .or_else(|| env::var_os("HOME").map(|p| PathBuf::from(p).join(".local/share")))
    {
        roots.push(home)
    }
    roots.extend(env::split_paths(
        &env::var_os("XDG_DATA_DIRS").unwrap_or_else(|| "/usr/local/share:/usr/share".into()),
    ));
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
                if !seen.insert(id) {
                    continue;
                }
                let mut text = String::new();
                if fs::File::open(&p)
                    .and_then(|f| f.take(65537).read_to_string(&mut text))
                    .is_ok()
                    && text.len() <= 65536
                {
                    if let Some(app) = parse(&text, &p) {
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
    pub fn launch(&self) -> std::io::Result<Child> {
        let mut cmd = Command::new(&self.argv[0]);
        cmd.args(&self.argv[1..]);
        if let Some(dir) = &self.cwd {
            cmd.current_dir(dir);
        }
        cmd.spawn()
    }
}
#[cfg(test)]
mod tests {
    use super::*;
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
