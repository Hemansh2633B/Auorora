//! Local synthetic workload. Never print installed application names or paths.
use aurora_shell_common::apps::discover;
use std::{fs, time::Instant};
fn main() {
    let root = std::env::temp_dir().join(format!("aurora-registry-cost-{}", std::process::id()));
    fs::create_dir(&root).unwrap();
    let dir = root.join("applications");
    fs::create_dir(&dir).unwrap();
    std::env::set_var("XDG_DATA_HOME", &root);
    std::env::set_var("XDG_DATA_DIRS", root.join("empty"));
    for i in 0..500 {
        fs::write(dir.join(format!("test{i}.desktop")),format!("[Desktop Entry]\nType=Application\nName=Probe {i}\nKeywords=editor;\nExec=/bin/true\n")).unwrap();
    }
    let start = Instant::now();
    let cold = discover("");
    let initial = start.elapsed();
    assert_eq!(cold.len(), 500);
    let start = Instant::now();
    let hot = discover("");
    let cached = start.elapsed();
    let start = Instant::now();
    for _ in 0..100 {
        std::hint::black_box(
            hot.iter()
                .filter(|a| a.search.contains(std::hint::black_box("editor")))
                .count(),
        );
    }
    let search = start.elapsed() / 100;
    fs::remove_file(dir.join("test12.desktop")).unwrap();
    let start = Instant::now();
    assert_eq!(discover("").len(), 499);
    println!(
        "500 entries: cold={initial:?}, cached={cached:?}, search={search:?}, remove→refresh={:?}",
        start.elapsed()
    );
    fs::remove_dir_all(root).unwrap();
}
