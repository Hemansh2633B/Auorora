//! Data-only panel extension: preview stdout, do not write the user's profile.
use aurora_core::panels::{encode, Align, Edge, Kind, Panel, PanelId, Visibility, Widget};
fn main() {
    let panel = Panel {
        id: PanelId("office-dock".into()),
        edge: Edge::Bottom,
        length: 240,
        align: Align::End,
        visibility: Visibility::Overlay,
        widgets: vec![Widget::new(Kind::Clock), Widget::new(Kind::Launcher)],
        ..Default::default()
    };
    println!(
        "schema_version = 2\n[shell]\n{}",
        encode(&[panel]).expect("valid panel")
    );
}
