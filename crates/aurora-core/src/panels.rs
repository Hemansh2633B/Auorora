//! Persisted intent in logical pixels. Surface and output handles never enter a profile.
use crate::config::{ConfigError, PanelEdge, ShellConfig};
use serde::{Deserialize, Serialize};
use std::collections::HashSet;

pub const API_VERSION: u8 = 1;
fn current_api() -> u8 {
    API_VERSION
}
/// Static first-party contract. The icon is a symbolic name, never a download.
pub struct Metadata {
    pub description: &'static str,
    pub icon: &'static str,
    pub minimum: u16,
    pub preferred: u16,
    pub update: &'static str,
}

#[derive(Clone, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(transparent)]
pub struct PanelId(pub String);
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Edge {
    #[default]
    Top,
    Bottom,
    Left,
    Right,
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Align {
    Start,
    #[default]
    Center,
    End,
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Visibility {
    #[default]
    Reserve,
    Overlay,
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Style {
    #[default]
    Chrome,
    Accent,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Kind {
    Launcher,
    Tasks,
    Pager,
    Clock,
    Volume,
    Network,
    Notifications,
    Tray,
    Desktop,
    Battery,
    Clipboard,
    Files,
    Terminal,
    Monitor,
    MinimizeAll,
    PeekDesktop,
    Trash,
}
impl Kind {
    pub const ALL: [Self; 17] = [
        Self::Launcher,
        Self::Tasks,
        Self::Pager,
        Self::Desktop,
        Self::Volume,
        Self::Network,
        Self::Notifications,
        Self::Tray,
        Self::Clock,
        Self::Battery,
        Self::Clipboard,
        Self::Files,
        Self::Terminal,
        Self::Monitor,
        Self::MinimizeAll,
        Self::PeekDesktop,
        Self::Trash,
    ];
    pub fn metadata(self) -> Metadata {
        let (description, icon, minimum, preferred, update) = match self {
            Self::Trash => (
                "Inspect the system trash in Files",
                "user-trash-symbolic",
                32,
                96,
                "on demand",
            ),
            Self::Battery => (
                "Battery level and Power settings",
                "battery-symbolic",
                32,
                96,
                "status stream",
            ),
            Self::Clipboard => (
                "Open the private clipboard manager",
                "edit-paste-symbolic",
                32,
                96,
                "on demand",
            ),
            Self::Files => (
                "Browse files and folders",
                "folder-symbolic",
                32,
                96,
                "on demand",
            ),
            Self::Terminal => (
                "Open a terminal",
                "utilities-terminal-symbolic",
                32,
                96,
                "on demand",
            ),
            Self::Monitor => (
                "Inspect running processes",
                "utilities-system-monitor-symbolic",
                32,
                96,
                "on demand",
            ),
            Self::PeekDesktop => (
                "Temporarily reveal the desktop without minimizing windows",
                "user-desktop-symbolic",
                32,
                96,
                "scene snapshot",
            ),
            Self::MinimizeAll => (
                "Toggle the windows on this workspace without closing them",
                "user-desktop-symbolic",
                32,
                96,
                "on demand",
            ),
            Self::Launcher => (
                "Search installed desktop entries",
                "view-app-grid-symbolic",
                32,
                112,
                "catalog change",
            ),
            Self::Tasks => (
                "Activate a compositor-owned window",
                "focus-windows-symbolic",
                32,
                160,
                "task snapshot",
            ),
            Self::Pager => (
                "Switch virtual workspace",
                "view-grid-symbolic",
                32,
                96,
                "workspace snapshot",
            ),
            Self::Clock => (
                "Display time and open calendar in GTK",
                "preferences-system-time-symbolic",
                48,
                80,
                "minute",
            ),
            Self::Desktop => (
                "Desktop actions and settings",
                "preferences-desktop-symbolic",
                32,
                84,
                "on demand",
            ),
            Self::Volume => (
                "Default output volume and Audio settings",
                "audio-volume-high-symbolic",
                32,
                96,
                "status stream",
            ),
            Self::Network => (
                "Network status and connection settings",
                "network-wireless-symbolic",
                32,
                96,
                "status stream",
            ),
            Self::Notifications => (
                "Open the notification center",
                "preferences-system-notifications-symbolic",
                32,
                100,
                "on demand",
            ),
            Self::Tray => (
                "Inspect registered application indicators",
                "view-more-symbolic",
                32,
                90,
                "on open",
            ),
        };
        Metadata {
            description,
            icon,
            minimum,
            preferred,
            update,
        }
    }
    pub fn label(self) -> &'static str {
        match self {
            Self::Trash => "Trash",
            Self::Battery => "Battery",
            Self::Clipboard => "Clipboard history",
            Self::Files => "Files",
            Self::Terminal => "Terminal",
            Self::Monitor => "System Monitor",
            Self::MinimizeAll => "Minimize or restore all",
            Self::PeekDesktop => "Peek at desktop",
            Self::Launcher => "Applications",
            Self::Tasks => "Task overview",
            Self::Pager => "Workspaces",
            Self::Clock => "Clock",
            Self::Volume => "Volume",
            Self::Network => "Network",
            Self::Notifications => "Notifications",
            Self::Desktop => "Desktop",
            Self::Tray => "System tray",
        }
    }
}
/// Presentation and wheel navigation belong to this pager instance only.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct PagerOptions {
    pub numbers_only: bool,
    pub wrap_scroll: bool,
}
impl PagerOptions {
    fn is_default(&self) -> bool {
        *self == Self::default()
    }
    pub fn scroll_target(self, ids: &[u8], active: u8, delta: i32) -> Option<u8> {
        let i = ids.iter().position(|&id| id == active)? as i64;
        let len = ids.len() as i64;
        let target = i + i64::from(delta);
        let target = if self.wrap_scroll {
            target.rem_euclid(len)
        } else {
            target.clamp(0, len - 1)
        };
        (target != i).then(|| ids[target as usize])
    }
}
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Widget {
    #[serde(default = "current_api")]
    pub api: u8,
    pub id: String,
    pub kind: Kind,
    #[serde(default)]
    pub hour12: bool,
    #[serde(default, skip_serializing_if = "PagerOptions::is_default")]
    pub pager: PagerOptions,
}
impl Widget {
    pub fn new(kind: Kind) -> Self {
        Self {
            api: API_VERSION,
            id: format!("{kind:?}").to_ascii_lowercase(),
            kind,
            hour12: false,
            pager: Default::default(),
        }
    }
}
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Panel {
    pub id: PanelId,
    pub output: String,
    pub edge: Edge,
    pub thickness: u16,
    /// Gap from each anchored output edge, in logical pixels.
    pub inset: u16,
    /// Zero stretches across the output.
    pub length: u16,
    pub align: Align,
    pub visibility: Visibility,
    pub style: Style,
    pub locked: bool,
    pub widgets: Vec<Widget>,
}
impl Default for Panel {
    fn default() -> Self {
        Self {
            id: PanelId("main".into()),
            output: "*".into(),
            edge: Edge::Top,
            thickness: 36,
            inset: 0,
            length: 0,
            align: Align::Center,
            visibility: Visibility::Reserve,
            style: Style::Chrome,
            locked: false,
            widgets: [
                Kind::Launcher,
                Kind::Pager,
                Kind::Tasks,
                Kind::Desktop,
                Kind::Network,
                Kind::Clock,
            ]
            .into_iter()
            .map(Widget::new)
            .collect(),
        }
    }
}
/// Built-in starting points expand to ordinary, independently editable data.
/// No template name, script or executable is persisted in the profile.
#[derive(Clone, Copy)]
pub enum PanelPreset {
    Standard,
    Empty,
    Dock,
    QuickAccess,
}
impl PanelPreset {
    pub fn instantiate(self, id: PanelId) -> Panel {
        let mut p = Panel {
            id,
            edge: Edge::Bottom,
            ..Panel::default()
        };
        match self {
            Self::Standard => (),
            Self::Empty => p.widgets.clear(),
            Self::QuickAccess => {
                p.widgets = [
                    Kind::Launcher,
                    Kind::Files,
                    Kind::Terminal,
                    Kind::Monitor,
                    Kind::Clipboard,
                    Kind::Trash,
                    Kind::Battery,
                    Kind::MinimizeAll,
                ]
                .map(Widget::new)
                .into();
            }
            Self::Dock => {
                p.length = 320;
                p.inset = 12;
                p.visibility = Visibility::Overlay;
                p.widgets = [Kind::Launcher, Kind::Tasks, Kind::Clock]
                    .map(Widget::new)
                    .into();
            }
        }
        p
    }
}
impl Panel {
    /// Replace a built-in in place. Keep identity/order; never carry settings
    /// belonging to the old implementation into its replacement.
    pub fn replace_widget(&mut self, id: &str, kind: Kind) -> Result<(), ConfigError> {
        let bad = ConfigError::InvalidValue;
        if self.locked {
            return Err(bad("unlock panel before replacing a widget"));
        }
        let i = self
            .widgets
            .iter()
            .position(|w| w.id == id)
            .ok_or(bad("widget no longer exists"))?;
        if self.widgets[i].kind == kind {
            return Ok(());
        }
        if self.widgets.iter().any(|w| w.kind == kind) {
            return Err(bad("widget kind is already on this panel"));
        }
        self.widgets[i] = Widget {
            id: id.to_owned(),
            ..Widget::new(kind)
        };
        Ok(())
    }
    /// layer-shell ordering: top, right, bottom, left. Never request a margin
    /// on an unanchored edge (in particular for GTK auto-exclusive zones).
    pub fn margins(&self) -> [i32; 4] {
        let anchors = self.geometry().0;
        [1, 8, 2, 4].map(|bit| {
            if anchors & bit != 0 {
                i32::from(self.inset)
            } else {
                0
            }
        })
    }
    pub fn vertical(&self) -> bool {
        matches!(self.edge, Edge::Left | Edge::Right)
    }
    /// zwlr_layer_surface_v1 anchor bits; a corner alone has no unique exclusive edge.
    pub fn geometry(&self) -> (u32, (u32, u32), i32) {
        let (side, start, end) = match self.edge {
            Edge::Top => (1, 4, 8),
            Edge::Bottom => (2, 4, 8),
            Edge::Left => (4, 1, 2),
            Edge::Right => (8, 1, 2),
        };
        let anchor = side
            | if self.length == 0 {
                start | end
            } else {
                match self.align {
                    Align::Center => 0,
                    Align::Start => start,
                    Align::End => end,
                }
            };
        let t = self.thickness.into();
        let l = self.length.into();
        (
            anchor,
            if self.vertical() { (t, l) } else { (l, t) },
            if self.visibility == Visibility::Reserve {
                self.thickness.into()
            } else {
                0
            },
        )
    }
}
impl ShellConfig {
    pub fn panel_layout(&self) -> Vec<Panel> {
        self.panels.clone().unwrap_or_else(|| {
            vec![Panel {
                edge: if self.panel_edge == PanelEdge::Top {
                    Edge::Top
                } else {
                    Edge::Bottom
                },
                thickness: self.panel_height,
                ..Default::default()
            }]
        })
    }
    pub fn panels_for(&self, output: &str) -> Vec<Panel> {
        self.panel_layout()
            .into_iter()
            .filter(|p| p.output == "*" || p.output == output)
            .collect()
    }
}
fn valid_id(s: &str) -> bool {
    (1..=48).contains(&s.len())
        && s.bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_'))
}
pub fn validate(panels: &[Panel]) -> Result<(), ConfigError> {
    let bad = ConfigError::InvalidValue;
    if panels.len() > 8 {
        return Err(bad("at most eight panel definitions"));
    }
    // Eight admitted outputs, four panels each, plus their backgrounds. Leave
    // room under the compositor’s 48-role ceiling for overlays and toasts.
    let all = panels.iter().filter(|p| p.output == "*").count();
    if all > 4
        || panels
            .iter()
            .filter(|p| p.output != "*")
            .any(|p| all + panels.iter().filter(|q| q.output == p.output).count() > 4)
    {
        return Err(bad("at most four panels per output"));
    }
    let mut ids = HashSet::new();
    for p in panels {
        if !valid_id(&p.id.0) || !ids.insert(&p.id) {
            return Err(bad("invalid or duplicate panel ID"));
        }
        if p.output != "*" && !valid_id(&p.output) {
            return Err(bad("invalid panel output selector"));
        }
        if p.inset > 64
            || !(24..=128).contains(&p.thickness)
            || p.length != 0 && !(64..=4096).contains(&p.length)
        {
            return Err(bad("invalid panel dimensions"));
        }
        if p.align != Align::Center && (p.length == 0 || p.visibility == Visibility::Reserve) {
            return Err(bad("start/end require fixed length and overlay visibility"));
        }
        if p.widgets.len() > 16 {
            return Err(bad("at most sixteen widgets per panel"));
        }
        let mut wids = HashSet::new();
        let mut kinds = Vec::new();
        for w in &p.widgets {
            if kinds.contains(&w.kind) {
                return Err(bad(
                    "repeat widget kinds on different panels, not within one panel",
                ));
            }
            kinds.push(w.kind);
            if w.api != API_VERSION
                || !valid_id(&w.id)
                || !wids.insert(&w.id)
                || w.hour12 && w.kind != Kind::Clock
                || !w.pager.is_default() && w.kind != Kind::Pager
            {
                return Err(bad("invalid widget ID or kind-specific option"));
            }
        }
    }
    Ok(())
}
/// Serialize just the layout fragment, so the transaction can retain unrelated TOML comments.
pub fn encode(panels: &[Panel]) -> Result<String, ConfigError> {
    validate(panels)?;
    #[derive(Serialize)]
    struct Layout<'a> {
        panels: &'a [Panel],
    }
    toml::to_string(&Layout { panels })
        .map_err(|_| ConfigError::InvalidValue("cannot encode panels"))
}
#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::Config;
    #[test]
    fn legacy_resolution_and_output_reconnect() {
        let c = Config::parse("[shell]\npanel_edge='bottom'\npanel_height=48").unwrap();
        assert_eq!(c.shell.panels_for("eDP-1")[0].geometry(), (14, (0, 48), 48));
        let text="schema_version=2\n[[shell.panels]]\nid='side'\noutput='DP-1'\nedge='left'\nthickness=44\n[[shell.panels]]\nid='bottom'\nedge='bottom'";
        let s = Config::parse(text).unwrap().shell;
        assert_eq!(s.panels_for("DP-1").len(), 2);
        assert_eq!(s.panels_for("eDP-1").len(), 1);
        assert_eq!(s.panels_for("DP-1")[0].geometry(), (7, (44, 0), 44));
        assert_eq!(Config::parse(text).unwrap().shell, s);
    }
    #[test]
    fn pager_scroll_respects_sparse_workspace_ids_and_edges() {
        let mut p = PagerOptions::default();
        let ids = [1, 4, 8];
        assert_eq!(p.scroll_target(&ids, 1, -1), None);
        assert_eq!(p.scroll_target(&ids, 1, 1), Some(4));
        p.wrap_scroll = true;
        assert_eq!(p.scroll_target(&ids, 1, -1), Some(8));
        assert_eq!(p.scroll_target(&ids, 8, 1), Some(1));
        assert_eq!(p.scroll_target(&[], 1, 1), None);
    }
    #[test]
    fn reject_bad_manifests() {
        for field in [
            "widgets=[{api=99,id='x',kind='clock'}]",
            "widgets=[{id='x',kind='clock',pager={wrap_scroll=true}}]",
            "edge='diagonal'",
            "thickness=1",
            "output='../../home'",
            "align='end'",
            "inset=65",
            "widgets=[{id='x',kind='run_command'}]",
            "widgets=[{id='x',kind='pager',hour12=true}]",
            "widgets=[{id='x',kind='clock'},{id='x',kind='clock'}]",
            "[[shell.panels]]",
        ] {
            assert!(
                Config::parse(&format!("schema_version=2\n[[shell.panels]]\n{field}")).is_err(),
                "{field}"
            )
        }
    }
    #[test]
    fn presets_expand_to_normal_validated_layouts() {
        for preset in [PanelPreset::Standard, PanelPreset::Empty, PanelPreset::Dock] {
            let p = preset.instantiate(PanelId("work".into()));
            let panels = vec![p];
            validate(&panels).unwrap();
            let fragment: toml::Table = toml::from_str(&encode(&panels).unwrap()).unwrap();
            let mut profile = toml::Table::new();
            profile.insert("schema_version".into(), 2.into());
            profile.insert("shell".into(), fragment.into());
            let doc = toml::to_string(&profile).unwrap();
            assert_eq!(Config::parse(&doc).unwrap().shell.panel_layout(), panels);
        }
        assert!(PanelPreset::Empty
            .instantiate(PanelId("empty".into()))
            .widgets
            .is_empty());
        let mut dock = PanelPreset::Dock.instantiate(PanelId("dock".into()));
        assert_eq!(dock.geometry(), (2, (320, 36), 0));
        assert_eq!(dock.margins(), [0, 0, 12, 0]);
        dock.edge = Edge::Left;
        dock.align = Align::End;
        assert_eq!(dock.margins(), [0, 0, 12, 12]);
        dock.length = 0;
        dock.align = Align::Center;
        assert_eq!(dock.margins(), [12, 0, 12, 12]);
    }
    #[test]
    fn alternative_preserves_position_and_discards_incompatible_settings() {
        let mut p = PanelPreset::Dock.instantiate(PanelId("work".into()));
        p.widgets[2].hour12 = true;
        let before = p.clone();
        assert!(p.replace_widget("clock", Kind::Tasks).is_err());
        assert!(p.replace_widget("missing", Kind::Network).is_err());
        assert_eq!(p, before);
        p.replace_widget("clock", Kind::Network).unwrap();
        assert_eq!(p.widgets[..2], before.widgets[..2]);
        assert_eq!(p.widgets[2].id, "clock");
        assert_eq!(p.widgets[2].kind, Kind::Network);
        assert!(!p.widgets[2].hour12);
        p.locked = true;
        assert!(p.replace_widget("clock", Kind::Clock).is_err());
        assert_eq!(p.widgets[2].kind, Kind::Network);
        validate(&[p]).unwrap();
    }
    #[test]
    fn right_overlay() {
        let p = Panel {
            edge: Edge::Right,
            length: 180,
            align: Align::End,
            visibility: Visibility::Overlay,
            ..Default::default()
        };
        assert_eq!(p.geometry(), (10, (36, 180), 0));
    }
}
