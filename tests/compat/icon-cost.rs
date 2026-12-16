//! Standalone path-resolution workload (no GUI, no rasterization). Run optimized.
#[path = "../../crates/aurora-shell-common/src/icons.rs"]
mod icons;
use std::{fs, time::Instant};
fn main() {
    let root = std::env::temp_dir().join(format!("aurora-icon-cost-{}", std::process::id()));
    fs::create_dir(&root).unwrap();
    let p = root.join("icons/test");
    fs::create_dir_all(p.join("64/apps")).unwrap();
    fs::write(
        p.join("index.theme"),
        "[Icon Theme]\nDirectories=64/apps\n[64/apps]\nType=Fixed\nSize=64",
    )
    .unwrap();
    for i in 0..500 {
        fs::write(p.join(format!("64/apps/app-{i}.png")), []).unwrap();
    }
    let start = Instant::now();
    let t = icons::Theme::new(std::slice::from_ref(&root), None, "test", 64, |_| {});
    let init = start.elapsed();
    let mut times = vec![];
    for i in 0..500 {
        let key = format!("app-{i}");
        let start = Instant::now();
        assert!(t.find(&key).is_some());
        times.push(start.elapsed());
    }
    times.sort();
    println!(
        "Index build {init:?}; 500 warm filesystem name lookups, p50 {:?}, p95 {:?}",
        times[249], times[474]
    );
    fs::remove_dir_all(root).unwrap();
}
