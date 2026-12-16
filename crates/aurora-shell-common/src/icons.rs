//! Freedesktop theme lookup for the pixel-buffer painter. GTK uses GtkIconTheme.
use std::{
    collections::{HashMap, HashSet},
    fs,
    io::Read,
    path::{Component, Path, PathBuf},
};
fn relative(name: &str) -> bool {
    !name.is_empty()
        && Path::new(name)
            .components()
            .all(|c| matches!(c, Component::Normal(_)))
}
fn component(name: &str) -> bool {
    relative(name) && !name.contains('/')
}
fn file(path: &Path) -> bool {
    path.metadata()
        .is_ok_and(|m| m.is_file() && m.len() <= 16 * 1024 * 1024)
}
pub struct Theme {
    dirs: Vec<PathBuf>,
    fallback: Vec<PathBuf>,
}
impl Theme {
    pub fn new(
        roots: &[PathBuf],
        legacy: Option<PathBuf>,
        selected: &str,
        logical: u32,
        mut observe: impl FnMut(&Path),
    ) -> Self {
        let roots: Vec<_> = roots.iter().filter(|p| p.is_absolute()).take(32).collect();
        let bases: Vec<_> = legacy
            .filter(|p| p.is_absolute())
            .into_iter()
            .chain(roots.iter().map(|p| p.join("icons")))
            .collect();
        let mut dirs = vec![];
        let mut pending = vec!["hicolor".to_owned(), selected.to_owned()];
        let mut seen = HashSet::new();
        while let Some(name) = pending.pop() {
            if !component(&name) || !seen.insert(name.clone()) || seen.len() > 32 {
                continue;
            }
            let mut index = String::new();
            for base in &bases {
                let parent = base.join(&name);
                observe(&parent);
                let p = parent.join("index.theme");
                if file(&p) {
                    let mut text = String::new();
                    if fs::File::open(&p)
                        .and_then(|f| f.take(262145).read_to_string(&mut text))
                        .is_ok()
                        && text.len() <= 262144
                    {
                        index = text;
                        break;
                    }
                }
            }
            let mut groups = HashMap::<&str, HashMap<&str, &str>>::new();
            let mut key = "";
            for line in index.lines().map(str::trim) {
                if let Some(group) = line.strip_prefix('[').and_then(|l| l.strip_suffix(']')) {
                    key = group;
                } else if let Some((k, v)) = line.split_once('=') {
                    groups.entry(key).or_default().insert(k.trim(), v.trim());
                }
            }
            let Some(header) = groups.get("Icon Theme") else {
                continue;
            };
            if let Some(inherits) = header.get("Inherits") {
                pending.extend(
                    inherits
                        .split(',')
                        .take(32)
                        .collect::<Vec<_>>()
                        .into_iter()
                        .rev()
                        .map(|s| s.trim().to_owned()),
                );
            }
            let mut ranked = Vec::new();
            for dir in ["Directories", "ScaledDirectories"]
                .iter()
                .filter_map(|k| header.get(k))
                .flat_map(|s| s.split(','))
                .map(str::trim)
                .filter(|s| relative(s))
                .take(1024)
            {
                let Some(section) = groups.get(dir) else {
                    continue;
                };
                let num = |key: &str, default: u32| {
                    section
                        .get(key)
                        .and_then(|s| s.parse::<u32>().ok())
                        .unwrap_or(default)
                        .min(16384)
                };
                let size = num("Size", 0);
                if size == 0 {
                    continue;
                }
                let scale = num("Scale", 1).max(1);
                let (lo, hi) = match section.get("Type").copied().unwrap_or("Threshold") {
                    "Fixed" => (size, size),
                    "Scalable" => (num("MinSize", size), num("MaxSize", size)),
                    "Threshold" => {
                        let t = num("Threshold", 2);
                        (size.saturating_sub(t), size + t)
                    }
                    _ => continue,
                };
                if lo > hi {
                    continue;
                }
                let dist = logical.abs_diff(logical.clamp(lo * scale, hi * scale));
                ranked.push((dist, dir));
            }
            ranked.sort_by_key(|(d, _)| *d);
            for (_, dir) in ranked {
                for base in &bases {
                    let p = base.join(&name).join(dir);
                    if p.is_dir() {
                        observe(&p);
                        dirs.push(p);
                    }
                }
            }
        }
        let fallback = roots.iter().map(|p| p.join("pixmaps")).collect::<Vec<_>>();
        for p in &fallback {
            observe(p);
        }
        Self { dirs, fallback }
    }
    pub fn find(&self, name: &str) -> Option<PathBuf> {
        let p = Path::new(name);
        if p.is_absolute() {
            return file(p).then(|| p.to_owned());
        }
        if !component(name) {
            return None;
        }
        for dir in self.dirs.iter().chain(&self.fallback) {
            for ext in ["png", "svg", "xpm"] {
                let p = dir.join(format!("{name}.{ext}"));
                if file(&p) {
                    return Some(p);
                }
            }
        }
        None
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn inheritance_size_and_cycle() {
        let root = std::env::temp_dir().join(format!("aurora-icon-{}", std::process::id()));
        for (name, parent) in [("one", "two"), ("two", "one")] {
            let p = root.join("icons").join(name);
            fs::create_dir_all(p.join("tiny/apps")).unwrap();
            fs::create_dir_all(p.join("svg/apps")).unwrap();
            fs::write(p.join("index.theme"),format!("[Icon Theme]\nInherits={parent}\nDirectories=tiny/apps,svg/apps\n[tiny/apps]\nType=Fixed\nSize=16\n[svg/apps]\nType=Scalable\nSize=48\nMinSize=24\nMaxSize=128")).unwrap();
        }
        let p = root.join("icons/two");
        fs::write(p.join("tiny/apps/foo.png"), []).unwrap();
        fs::write(p.join("svg/apps/foo.svg"), []).unwrap();
        let t = Theme::new(std::slice::from_ref(&root), None, "one", 64, |_| {});
        assert_eq!(t.find("foo"), Some(p.join("svg/apps/foo.svg")));
        assert_eq!(t.find("../foo"), None);
        fs::remove_dir_all(root).unwrap();
    }
}
