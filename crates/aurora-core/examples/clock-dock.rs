//! Data-only panel extension: preview stdout, do not write the user's profile.
use aurora_core::panels::{validate, Align, Edge, Kind, Panel, PanelId, Visibility, Widget};
use serde::Serialize;
#[derive(Serialize)]
struct Profile {
    schema_version: u32,
    shell: Shell,
}
#[derive(Serialize)]
struct Shell {
    panels: Vec<Panel>,
}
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
    let panels = vec![panel];
    validate(&panels).expect("valid panel");
    let text = toml::to_string(&Profile {
        schema_version: 2,
        shell: Shell { panels },
    })
    .unwrap();
    aurora_core::config::Config::parse(&text).expect("valid profile");
    print!("{text}");
}
