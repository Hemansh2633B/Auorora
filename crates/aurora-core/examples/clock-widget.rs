//! Standalone first-party widget configuration example. No compositor socket.
use aurora_core::panels::{Kind, Widget};
fn main() {
    let mut clock = Widget::new(Kind::Clock);
    clock.id = "office-time".into();
    clock.hour12 = true;
    println!(
        "{}",
        toml::to_string(&clock).expect("typed widget manifest")
    );
}
