//! Small, validated configuration foundation used by the compositor.

use std::{fs, path::Path};

use serde::Deserialize;
use thiserror::Error;

/// First-boot-safe compositor configuration.
#[derive(Clone, Debug, Deserialize, PartialEq)]
#[serde(default, deny_unknown_fields)]
pub struct Config {
    /// Missing in beta profiles; version one is backwards compatible.
    pub schema_version: u16,
    pub privacy: Privacy,
    pub notifications: Notifications,
    pub native: crate::native::Native,
    pub xwayland: bool,
    pub outputs: OutputConfig,
    pub shell: ShellConfig,
    pub keybindings: crate::bindings::Keybindings,
    pub window_management: crate::layout::Settings,
    /// Suggested initial client toplevel width in logical pixels.
    pub window_width: u32,
    /// Suggested initial client toplevel height in logical pixels.
    pub window_height: u32,
    /// Maximum number of client toplevels the first prototype will track.
    pub max_windows: usize,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            schema_version: 1,
            privacy: Default::default(),
            notifications: Default::default(),
            xwayland: false,
            native: Default::default(),
            outputs: Default::default(),
            shell: Default::default(),
            keybindings: Default::default(),
            window_management: Default::default(),
            window_width: 960,
            window_height: 640,
            max_windows: 32,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Privacy {
    pub remember_launches: bool,
    pub clipboard_entries: u8,
    pub clipboard_max_bytes: u32,
    pub clipboard_persist: bool,
}
impl Default for Privacy {
    fn default() -> Self {
        Self {
            remember_launches: true,
            clipboard_entries: 16,
            clipboard_max_bytes: 16384,
            clipboard_persist: false,
        }
    }
}
#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Notifications {
    pub history_limit: u8,
    pub normal_expiry_ms: u32,
    pub do_not_disturb: bool,
    pub muted_apps: Vec<String>,
}
impl Default for Notifications {
    fn default() -> Self {
        Self {
            history_limit: 64,
            normal_expiry_ms: 6000,
            do_not_disturb: false,
            muted_apps: Vec::new(),
        }
    }
}
#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct OutputConfig {
    pub layout: crate::output::Axis,
    pub primary_percent: u8,
    pub secondary_scale: Option<u8>,
    pub orientation: crate::output::Orientation,
    /// Preferred output for new independent windows; empty follows the seat.
    pub primary_output: String,
    pub primary_name: String,
    pub secondary_name: String,
    pub virtual_pair: bool,
    pub scale: u8,
}
impl Default for OutputConfig {
    fn default() -> Self {
        Self {
            layout: Default::default(),
            primary_percent: 50,
            secondary_scale: None,
            orientation: Default::default(),
            primary_output: String::new(),
            primary_name: "aurora-0".into(),
            secondary_name: "aurora-1".into(),
            virtual_pair: false,
            scale: 1,
        }
    }
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ShellClient {
    #[default]
    Sctk,
    Gtk,
}
#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct ShellConfig {
    pub favorites: String,
    pub workspace_names: String,
    pub client: ShellClient,
    pub desktop_directory: String,
    pub desktop_icon_size: u16,
    pub show_desktop_files: bool,
    /// Empty: session image. `solid`: background color. Landscape key or absolute local image path otherwise.
    pub wallpaper: String,
    pub theme: Theme,
    pub gtk_theme: String,
    pub icon_theme: String,
    pub font_family: String,
    pub panels: Option<Vec<crate::panels::Panel>>,
    pub panel_edge: PanelEdge,
    pub panel_height: u16,
    pub background: u32,
    pub accent: u32,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PanelEdge {
    Top,
    Bottom,
}
#[derive(Clone, Copy, Debug, Default, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum Theme {
    #[default]
    Dark,
    Light,
    System,
}
impl ShellConfig {
    pub fn chrome_palette(&self) -> [u32; 4] {
        #[derive(Deserialize)]
        struct Tokens {
            dark: [u32; 4],
            light: [u32; 4],
        }
        let t: Tokens = toml::from_str(include_str!("../../../services/settings/design.toml"))
            .expect("checked-in design tokens");
        if self.theme == Theme::Light {
            t.light
        } else {
            t.dark
        }
    }
}
impl Default for ShellConfig {
    fn default() -> Self {
        Self {
            favorites: String::new(),
            workspace_names: String::new(),
            client: Default::default(),
            desktop_directory: String::new(),
            desktop_icon_size: 40,
            show_desktop_files: true,
            wallpaper: String::new(),
            theme: Theme::Dark,
            gtk_theme: String::new(),
            icon_theme: String::new(),
            font_family: "monospace".into(),
            panels: None,
            panel_edge: PanelEdge::Top,
            panel_height: 36,
            background: 0x0b0d1f,
            accent: 0x5147ce,
        }
    }
}
impl Config {
    /// Resolve the same configuration for both session processes. Only an absent
    /// implicit file falls back to defaults; unreadable/malformed files are errors.
    pub fn load(explicit: Option<&Path>) -> Result<Self, ConfigError> {
        use std::path::PathBuf;
        if let Some(p) = explicit {
            return Self::read(p);
        }
        let dir = std::env::var_os("XDG_CONFIG_HOME")
            .filter(|v| !v.is_empty())
            .map(PathBuf::from)
            .or_else(|| std::env::var_os("HOME").map(|v| PathBuf::from(v).join(".config")));
        if let Some(base) = dir {
            match Self::read(&base.join("aurora/config.toml")) {
                Err(ConfigError::Read { source, .. })
                    if source.kind() == std::io::ErrorKind::NotFound => {}
                result => return result,
            }
        }
        Ok(Self::default())
    }
    /// Parse and validate TOML configuration text.
    pub fn parse(text: &str) -> Result<Self, ConfigError> {
        let config: Self = toml::from_str(text)?;
        config.validate()?;
        Ok(config)
    }

    /// Read configuration from a file and validate it.
    pub fn read(path: &Path) -> Result<Self, ConfigError> {
        use std::io::Read;
        let read_error = |source| ConfigError::Read {
            path: path.to_owned(),
            source,
        };
        if !fs::metadata(path).map_err(read_error)?.is_file() {
            return Err(ConfigError::InvalidValue(
                "configuration must be a regular file",
            ));
        }
        let mut text = String::new();
        fs::File::open(path)
            .map_err(read_error)?
            .take(65537)
            .read_to_string(&mut text)
            .map_err(read_error)?;
        if text.len() > 65536 {
            return Err(ConfigError::InvalidValue("configuration exceeds 64 KiB"));
        }
        Self::parse(&text)
    }

    /// Reject values that would create unusable or unbounded prototype state.
    pub fn validate(&self) -> Result<(), ConfigError> {
        if self.shell.workspace_names.split(';').count() > 9
            || self.shell.workspace_names.split(';').any(|s| {
                s.chars().count() > 24
                    || s.chars().any(|c| {
                        c.is_control()
                            || matches!(c,'\u{202a}'..='\u{202e}'|'\u{2066}'..='\u{2069}')
                    })
            })
        {
            return Err(ConfigError::InvalidValue(
                "Use up to nine workspace names of at most 24 characters",
            ));
        }
        let fav = &self.shell.favorites;
        if fav.len() > 4096
            || fav.split_whitespace().count() > 32
            || fav.split_whitespace().any(|s| {
                !s.ends_with(".desktop")
                    || s.len() > 255
                    || !s
                        .bytes()
                        .all(|c| c.is_ascii_alphanumeric() || b"-_.".contains(&c))
            })
        {
            return Err(ConfigError::InvalidValue(
                "Use up to 32 space-separated desktop IDs for favorites",
            ));
        }
        let dir = &self.shell.desktop_directory;
        if !dir.is_empty()
            && (!Path::new(dir).is_absolute()
                || dir.len() > 4096
                || dir.chars().any(char::is_control)
                || Path::new(dir)
                    .components()
                    .any(|c| c == std::path::Component::ParentDir))
        {
            return Err(ConfigError::InvalidValue(
                "desktop directory must be an absolute local path without parent traversal",
            ));
        }
        if !matches!(self.schema_version, 1 | 2)
            || (self.schema_version == 1 && self.shell.panels.is_some())
        {
            return Err(ConfigError::InvalidValue(
                "unsupported configuration schema",
            ));
        }
        if !(1..=32).contains(&self.privacy.clipboard_entries)
            || !(256..=65536).contains(&self.privacy.clipboard_max_bytes)
            || !(1..=128).contains(&self.notifications.history_limit)
            || !(500..=60000).contains(&self.notifications.normal_expiry_ms)
            || self.notifications.muted_apps.len() > 128
            || self
                .notifications
                .muted_apps
                .iter()
                .any(|s| s.is_empty() || s.len() > 96 || s.chars().any(char::is_control))
        {
            return Err(ConfigError::InvalidValue(
                "invalid clipboard or notification bounds",
            ));
        }
        if !(24..=96).contains(&self.shell.desktop_icon_size) {
            return Err(ConfigError::InvalidValue(
                "desktop icon size must be 24..96 logical pixels",
            ));
        }
        let art = &self.shell.wallpaper;
        if !art.is_empty()
            && art != "solid"
            && crate::appearance::Landscape::named(art).is_none()
            && (!Path::new(art).is_absolute()
                || art.len() > 4096
                || art.chars().any(char::is_control))
        {
            return Err(ConfigError::InvalidValue(
                "select session artwork, a built-in landscape, solid, or an absolute local image path",
            ));
        }
        for name in [&self.shell.gtk_theme, &self.shell.icon_theme] {
            if name.len() > 80
                || !name
                    .chars()
                    .all(|c| c.is_alphanumeric() || " -_".contains(c))
            {
                return Err(ConfigError::InvalidValue("invalid GTK or icon theme name"));
            }
        }
        if self.shell.font_family.len() > 80
            || !self
                .shell
                .font_family
                .chars()
                .all(|c| c.is_alphanumeric() || " -_".contains(c))
        {
            return Err(ConfigError::InvalidValue("invalid font family"));
        }
        if let Some(p) = &self.shell.panels {
            crate::panels::validate(p)?;
        }
        self.native.validate()?;
        if !(1..=4).contains(&self.outputs.scale)
            || !(24..=64).contains(&self.shell.panel_height)
            || self.shell.background > 0xffffff
            || self.shell.accent > 0xffffff
        {
            return Err(ConfigError::InvalidValue(
                "scale 1..4, panel_height 24..64, colors 0..0xffffff",
            ));
        }
        if !(10..=90).contains(&self.outputs.primary_percent)
            || self
                .outputs
                .secondary_scale
                .is_some_and(|v| !(1..=4).contains(&v))
        {
            return Err(ConfigError::InvalidValue(
                "primary_percent 10..90, secondary_scale 1..4",
            ));
        }
        if !self.outputs.primary_output.is_empty()
            && !crate::output::valid_name(&self.outputs.primary_output)
        {
            return Err(ConfigError::InvalidValue("invalid preferred output name"));
        }
        if [&self.outputs.primary_name, &self.outputs.secondary_name]
            .iter()
            .any(|n| !crate::output::valid_name(n))
            || self.outputs.primary_name == self.outputs.secondary_name
        {
            return Err(ConfigError::InvalidValue(
                "output names must be distinct, 1..32 ASCII letters, digits or hyphens",
            ));
        }
        self.keybindings.compile().map_err(ConfigError::Binding)?;
        if !self.window_management.valid() {
            return Err(ConfigError::InvalidValue(
                "master_ratio must be 0.05..0.95, master_count 1..256, workspace count 1..9",
            ));
        }
        if !(160..=16_384).contains(&self.window_width) {
            return Err(ConfigError::InvalidValue(
                "window_width must be between 160 and 16384",
            ));
        }
        if !(120..=16_384).contains(&self.window_height) {
            return Err(ConfigError::InvalidValue(
                "window_height must be between 120 and 16384",
            ));
        }
        if !(1..=256).contains(&self.max_windows) {
            return Err(ConfigError::InvalidValue(
                "max_windows must be between 1 and 256",
            ));
        }
        Ok(())
    }
}

/// Configuration parsing, validation, and I/O errors.
#[derive(Debug, Error)]
pub enum ConfigError {
    #[error("invalid keybindings: {0}")]
    Binding(String),
    /// The file could not be read.
    #[error("could not read configuration {path}: {source}")]
    Read {
        /// Configuration file path.
        path: std::path::PathBuf,
        /// Underlying file error.
        #[source]
        source: std::io::Error,
    },
    /// TOML syntax or deserialization failed.
    #[error("invalid TOML configuration: {0}")]
    Parse(#[from] toml::de::Error),
    /// A parsed field falls outside its accepted range.
    #[error("invalid configuration: {0}")]
    InvalidValue(&'static str),
}

#[cfg(test)]
mod tests {
    use super::{Config, ConfigError};

    #[test]
    fn defaults_are_valid_and_missing_keys_are_filled() {
        let config = Config::parse("window_width = 1200\n").unwrap();
        assert_eq!(config.window_width, 1200);
        assert_eq!(config.window_height, 640);
        assert_eq!(config.max_windows, 32);
    }

    #[test]
    fn invalid_ranges_and_unknown_keys_are_rejected() {
        assert!(matches!(
            Config::parse("window_width = 20"),
            Err(ConfigError::InvalidValue(_))
        ));
        assert!(matches!(
            Config::parse("mystery = true"),
            Err(ConfigError::Parse(_))
        ));
    }

    #[test]
    fn documented_example_and_layout_limits() {
        let config = Config::parse(include_str!("../../../examples/tiling.toml")).unwrap();
        assert_eq!(
            config.window_management.default_layout,
            crate::layout::Layout::MasterStack
        );
        for setting in [
            "master_count=0",
            "master_ratio=1.5",
            "default_workspace_count=10",
            "inner_gap=-1",
        ] {
            assert!(Config::parse(&format!("[window_management]\n{setting}")).is_err());
        }
    }

    #[test]
    fn desktop_example_and_invalid_shell_settings() {
        Config::parse(include_str!("../../../examples/desktop.toml")).unwrap();
        for invalid in [
            "[outputs]\nscale=0",
            "[shell]\nwallpaper='https://example.org/photo.jpg'",
            "[shell]\ndesktop_icon_size=97",
            "[outputs]\nprimary_output='/tmp/no'",
            "[shell]\ngtk_theme='../themes'",
            "[shell]\nicon_theme='/etc'",
            "[outputs]\nprimary_name='aurora-1'",
            "[outputs]\norientation='other'",
            "[shell]\npanel_height=65535",
            "[shell]\nbackground=0x1000000",
            "[shell]\npanel_edge='middle'",
            "[shell]\nfont_family='/etc/passwd'",
            "[privacy]\nclipboard_entries=0",
            "[privacy]\nclipboard_max_bytes=1048576",
            "[notifications]\nhistory_limit=129",
            "[native.input]\npointer_speed=-101",
            "[keybindings.bindings]\nlauncher='mod+o'",
        ] {
            assert!(Config::parse(invalid).is_err(), "{invalid}");
        }
    }
    #[test]
    fn malformed_toml_returns_a_typed_error() {
        assert!(matches!(
            Config::parse("window_width = ["),
            Err(ConfigError::Parse(_))
        ));
    }
}
