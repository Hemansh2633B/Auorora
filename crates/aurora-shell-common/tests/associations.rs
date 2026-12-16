//! A separate test binary: GLib caches XDG roots for the lifetime of a process.
//! Exercise real GIO defaults without ever changing login-user associations.
use aurora_shell_common::{apps, launch};
use gio::prelude::*;
use std::{env, fs, path::PathBuf};

struct Fixture(PathBuf);
impl Drop for Fixture {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

#[test]
fn defaults_and_menu_visibility_are_independent() {
    let root = env::temp_dir().join(format!("aurora-mime-test-{}", std::process::id()));
    fs::create_dir(&root).unwrap();
    let tmp = Fixture(root);
    let root = &tmp.0;
    for (key, dir) in [
        ("HOME", "home"),
        ("XDG_DATA_HOME", "data"),
        ("XDG_DATA_DIRS", "system"),
        ("XDG_CONFIG_HOME", "config"),
        ("XDG_CONFIG_DIRS", "config-system"),
        ("XDG_CACHE_HOME", "cache"),
    ] {
        let p = root.join(dir);
        fs::create_dir(&p).unwrap();
        env::set_var(key, p);
    }
    let dir = root.join("data/applications");
    fs::create_dir(&dir).unwrap();
    let mime = "application/x-aurora-fixture";
    let scheme = "x-scheme-handler/aurora-fixture";
    for (id, flags) in [
        ("reader", ""),
        ("helper", "NoDisplay=true"),
        ("deleted", "Hidden=true"),
    ] {
        fs::write(dir.join(format!("{id}.desktop")), format!("[Desktop Entry]\nType=Application\nName={id}\nExec=/bin/true %U\nMimeType={mime};{scheme};\n{flags}\n")).unwrap();
    }
    // The format produced by update-desktop-database. Include a tombstone to
    // ensure a stale cache record cannot resurrect it in Aurora Open With.
    fs::write(dir.join("mimeinfo.cache"), format!("[MIME Cache]\n{mime}=reader.desktop;helper.desktop;deleted.desktop;\n{scheme}=helper.desktop;\n")).unwrap();
    let menu = apps::discover("");
    assert_eq!(menu.len(), 1);
    assert_eq!(menu[0].id, "reader.desktop");
    let mut ids: Vec<_> = launch::handlers(mime)
        .iter()
        .filter_map(|a| a.id())
        .collect();
    ids.sort();
    assert_eq!(
        ids.iter().map(|s| s.as_str()).collect::<Vec<_>>(),
        ["helper.desktop", "reader.desktop"]
    );
    let defaults = root.join("config/mimeapps.list");
    assert!(!defaults.exists());
    let helper = launch::registered("helper.desktop").unwrap();
    helper.set_as_default_for_type(mime).unwrap();
    helper.set_as_default_for_type(scheme).unwrap();
    let bytes = fs::read(&defaults).unwrap();
    let default = gio::AppInfo::default_for_type(mime, false).unwrap();
    assert_eq!(default.id().unwrap().as_str(), "helper.desktop");
    assert_eq!(
        gio::AppInfo::default_for_uri_scheme("aurora-fixture")
            .unwrap()
            .id()
            .unwrap()
            .as_str(),
        "helper.desktop"
    );
    assert!(!launch::handlers(mime).is_empty());
    assert_eq!(fs::read(defaults).unwrap(), bytes);
    fs::remove_file(dir.join("helper.desktop")).unwrap();
    assert!(launch::registered("helper.desktop").is_none());
}
