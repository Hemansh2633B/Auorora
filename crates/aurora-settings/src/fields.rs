//! Presentation metadata, not profile validation. Apply is checked by Settings1.
use gtk::{gdk, prelude::*};
use toml_edit::{DocumentMut, Item, Value};
#[derive(Clone, Copy)]
enum Kind {
    Output,
    Text(&'static str),
    Choice(&'static [&'static str], &'static str),
    Int(i32, i32, i32),
    Float(f64, f64, f64),
    Bool(bool),
    Color(u32),
}
struct Field(&'static str, &'static str, &'static str, Kind);
use Kind::*;
const FIELDS: &[Field] = &[
    Field(
        "Appearance",
        "Desktop wallpaper",
        "shell.wallpaper",
        Text(""),
    ),
    Field(
        "Windows",
        "Workspace names (1 to 9, separated by semicolons)",
        "shell.workspace_names",
        Text(""),
    ),
    Field(
        "Appearance",
        "Favorite apps (space-separated desktop IDs)",
        "shell.favorites",
        Text(""),
    ),
    Field(
        "Privacy",
        "Remember GTK launcher choices until logout",
        "privacy.remember_launches",
        Bool(true),
    ),
    Field(
        "Appearance",
        "Desktop shell (next login)",
        "shell.client",
        Choice(&["sctk", "gtk"], "sctk"),
    ),
    Field(
        "Appearance",
        "Desktop folder (absolute path, empty for default)",
        "shell.desktop_directory",
        Text(""),
    ),
    Field(
        "Appearance",
        "Show desktop files (GTK shell)",
        "shell.show_desktop_files",
        Bool(true),
    ),
    Field(
        "Appearance",
        "Desktop file icon size (logical pixels, GTK shell)",
        "shell.desktop_icon_size",
        Int(40, 24, 96),
    ),
    Field(
        "Displays",
        "Primary output for new windows",
        "outputs.primary_output",
        Output,
    ),
    Field(
        "Privacy",
        "Clipboard entries",
        "privacy.clipboard_entries",
        Int(16, 1, 32),
    ),
    Field(
        "Privacy",
        "Maximum bytes per entry",
        "privacy.clipboard_max_bytes",
        Int(16384, 256, 65536),
    ),
    Field(
        "Privacy",
        "Keep saved text on disk",
        "privacy.clipboard_persist",
        Bool(false),
    ),
    Field(
        "Notifications",
        "Do not disturb",
        "notifications.do_not_disturb",
        Bool(false),
    ),
    Field(
        "Notifications",
        "History limit",
        "notifications.history_limit",
        Int(64, 1, 128),
    ),
    Field(
        "Notifications",
        "Normal timeout (ms)",
        "notifications.normal_expiry_ms",
        Int(6000, 500, 60000),
    ),
    Field(
        "Appearance",
        "Panel height",
        "shell.panel_height",
        Int(36, 24, 64),
    ),
    Field(
        "Appearance",
        "Scheme",
        "shell.theme",
        Choice(&["system", "light", "dark"], "dark"),
    ),
    Field(
        "Appearance",
        "Font family (empty uses default)",
        "shell.font_family",
        Text("monospace"),
    ),
    Field(
        "Appearance",
        "GTK theme name (empty uses system)",
        "shell.gtk_theme",
        Text(""),
    ),
    Field(
        "Appearance",
        "Icon theme name (empty uses system)",
        "shell.icon_theme",
        Text(""),
    ),
    Field("Appearance", "Accent", "shell.accent", Color(0x5147ce)),
    Field(
        "Appearance",
        "Background",
        "shell.background",
        Color(0x0b0d1f),
    ),
    Field(
        "Appearance",
        "Panel edge",
        "shell.panel_edge",
        Choice(&["top", "bottom"], "top"),
    ),
    Field(
        "Windows",
        "Default layout",
        "window_management.default_layout",
        Choice(&["floating", "master_stack", "monocle"], "floating"),
    ),
    Field(
        "Windows",
        "Workspace count",
        "window_management.default_workspace_count",
        Int(9, 1, 9),
    ),
    Field(
        "Windows",
        "Master windows",
        "window_management.master_count",
        Int(1, 1, 256),
    ),
    Field(
        "Windows",
        "Master ratio",
        "window_management.master_ratio",
        Float(0.55, 0.05, 0.95),
    ),
    Field(
        "Mouse",
        "Three-finger system swipes (native)",
        "native.input.gestures",
        Bool(true),
    ),
    Field(
        "Mouse",
        "Swipe distance threshold",
        "native.input.swipe_threshold",
        Int(80, 24, 400),
    ),
    Field(
        "Mouse",
        "Pointer speed",
        "native.input.pointer_speed",
        Int(0, -100, 100),
    ),
    Field(
        "Mouse",
        "Natural scrolling",
        "native.input.natural_scroll",
        Bool(false),
    ),
    Field(
        "Mouse",
        "Left-handed buttons",
        "native.input.left_handed",
        Bool(false),
    ),
    Field(
        "Mouse",
        "Tap to click",
        "native.input.tap_to_click",
        Bool(false),
    ),
    Field(
        "Keyboard",
        "Primary modifier",
        "keybindings.modifier",
        Text("super"),
    ),
    Field(
        "Keyboard",
        "XKB layout",
        "native.input.xkb_layout",
        Text(""),
    ),
    Field(
        "Keyboard",
        "XKB variant",
        "native.input.xkb_variant",
        Text(""),
    ),
    Field(
        "Keyboard",
        "XKB options",
        "native.input.xkb_options",
        Text(""),
    ),
    Field(
        "Keyboard",
        "Repeat rate",
        "native.input.repeat_rate",
        Int(25, 0, 100),
    ),
    Field(
        "Keyboard",
        "Repeat delay (ms)",
        "native.input.repeat_delay",
        Int(600, 100, 2000),
    ),
    Field(
        "Mouse",
        "Cursor theme",
        "native.input.cursor_theme",
        Text("default"),
    ),
    Field(
        "Mouse",
        "Cursor size",
        "native.input.cursor_size",
        Int(24, 8, 128),
    ),
    Field(
        "Windows",
        "Inner gap",
        "window_management.inner_gap",
        Int(8, 0, 128),
    ),
    Field(
        "Windows",
        "Outer gap",
        "window_management.outer_gap",
        Int(12, 0, 128),
    ),
    Field(
        "Keyboard",
        "Focus panel shortcut",
        "keybindings.bindings.focus_panel",
        Text("mod+f10"),
    ),
    Field(
        "Keyboard",
        "Close shortcut",
        "keybindings.bindings.close",
        Text("ctrl+q"),
    ),
    Field(
        "Keyboard",
        "Wifi toggle shortcut",
        "keybindings.bindings.wifi_toggle",
        Text(""),
    ),
    Field(
        "Keyboard",
        "Session lock shortcut",
        "keybindings.bindings.session_lock",
        Text(""),
    ),
    Field(
        "Keyboard",
        "Suspend shortcut",
        "keybindings.bindings.suspend",
        Text(""),
    ),
    Field(
        "Keyboard",
        "Brightness up shortcut",
        "keybindings.bindings.brightness_up",
        Text("XF86MonBrightnessUp"),
    ),
    Field(
        "Keyboard",
        "Brightness down shortcut",
        "keybindings.bindings.brightness_down",
        Text("XF86MonBrightnessDown"),
    ),
    Field(
        "Keyboard",
        "Brightness cycle shortcut",
        "keybindings.bindings.brightness_cycle",
        Text("XF86MonBrightnessCycle"),
    ),
    Field(
        "Keyboard",
        "Keyboard light toggle shortcut",
        "keybindings.bindings.keyboard_light_toggle",
        Text("XF86KbdLightOnOff"),
    ),
    Field(
        "Keyboard",
        "Keyboard light up shortcut",
        "keybindings.bindings.keyboard_light_up",
        Text("XF86KbdBrightnessUp"),
    ),
    Field(
        "Keyboard",
        "Keyboard light down shortcut",
        "keybindings.bindings.keyboard_light_down",
        Text("XF86KbdBrightnessDown"),
    ),
    Field(
        "Keyboard",
        "Volume up shortcut",
        "keybindings.bindings.volume_up",
        Text("XF86AudioRaiseVolume"),
    ),
    Field(
        "Keyboard",
        "Volume down shortcut",
        "keybindings.bindings.volume_down",
        Text("XF86AudioLowerVolume"),
    ),
    Field(
        "Keyboard",
        "Mute shortcut",
        "keybindings.bindings.mute",
        Text("XF86AudioMute"),
    ),
    Field(
        "Keyboard",
        "Mic mute shortcut",
        "keybindings.bindings.mic_mute",
        Text("XF86AudioMicMute"),
    ),
    Field(
        "Keyboard",
        "Media play shortcut",
        "keybindings.bindings.media_play",
        Text("XF86AudioPlay"),
    ),
    Field(
        "Keyboard",
        "Media pause shortcut",
        "keybindings.bindings.media_pause",
        Text("XF86AudioPause"),
    ),
    Field(
        "Keyboard",
        "Media stop shortcut",
        "keybindings.bindings.media_stop",
        Text("XF86AudioStop"),
    ),
    Field(
        "Keyboard",
        "Media next shortcut",
        "keybindings.bindings.media_next",
        Text("XF86AudioNext"),
    ),
    Field(
        "Keyboard",
        "Media previous shortcut",
        "keybindings.bindings.media_previous",
        Text("XF86AudioPrev"),
    ),
    Field(
        "Keyboard",
        "Touchpad toggle shortcut",
        "keybindings.bindings.touchpad_toggle",
        Text("XF86TouchpadToggle"),
    ),
    Field(
        "Keyboard",
        "Display switch shortcut",
        "keybindings.bindings.display_switch",
        Text("XF86Display"),
    ),
    Field(
        "Keyboard",
        "Open launcher",
        "keybindings.bindings.launcher",
        Text("mod+d"),
    ),
    Field(
        "Keyboard",
        "Display editor",
        "keybindings.bindings.display_settings",
        Text("mod+shift+d"),
    ),
    Field(
        "Keyboard",
        "Cycle layout",
        "keybindings.bindings.layout",
        Text("mod+space"),
    ),
    Field(
        "Keyboard",
        "Peek at desktop",
        "keybindings.bindings.peek_desktop",
        Text("mod+ctrl+d"),
    ),
    Field(
        "Keyboard",
        "Minimize or restore all on workspace",
        "keybindings.bindings.minimize_all",
        Text(""),
    ),
    Field(
        "Keyboard",
        "Minimize window",
        "keybindings.bindings.minimize",
        Text("mod+h"),
    ),
    Field(
        "Keyboard",
        "Fullscreen",
        "keybindings.bindings.fullscreen",
        Text("mod+f"),
    ),
    Field(
        "Keyboard",
        "Next window",
        "keybindings.bindings.next",
        Text("mod+j"),
    ),
    Field(
        "Keyboard",
        "Previous window",
        "keybindings.bindings.previous",
        Text("mod+k"),
    ),
];
enum Control {
    Text(gtk::Entry),
    Choice(gtk::ComboBoxText),
    Int(gtk::SpinButton),
    Float(gtk::SpinButton),
    Bool(gtk::Switch),
    Color(gtk::ColorButton),
}
pub struct Input {
    spec: &'static Field,
    control: Control,
}
impl Input {
    pub fn all(mut add: impl FnMut(&str, &gtk::Box)) -> Vec<Self> {
        FIELDS
            .iter()
            .map(|spec| {
                let control = match spec.3 {
                    Output => Control::Choice(gtk::ComboBoxText::new()),
                    Text(_) => {
                        let w = gtk::Entry::new();
                        w.set_max_length(if spec.2 == "shell.wallpaper" {
                            4096
                        } else {
                            128
                        });
                        Control::Text(w)
                    }
                    Choice(choices, _) => {
                        let w = gtk::ComboBoxText::new();
                        for c in choices {
                            w.append(Some(c), c)
                        }
                        Control::Choice(w)
                    }
                    Int(_, lo, hi) => {
                        Control::Int(gtk::SpinButton::with_range(lo.into(), hi.into(), 1.))
                    }
                    Float(_, lo, hi) => Control::Float(gtk::SpinButton::with_range(lo, hi, 0.01)),
                    Bool(_) => Control::Bool(gtk::Switch::new()),
                    Color(_) => Control::Color(gtk::ColorButton::new()),
                };
                let widget: &gtk::Widget = match &control {
                    Control::Text(w) => w.upcast_ref(),
                    Control::Choice(w) => w.upcast_ref(),
                    Control::Int(w) | Control::Float(w) => w.upcast_ref(),
                    Control::Bool(w) => w.upcast_ref(),
                    Control::Color(w) => w.upcast_ref(),
                };
                let row = gtk::Box::new(gtk::Orientation::Vertical, 4);
                let label = aurora_ui::label_for(spec.1, widget);
                label.set_wrap(true);
                row.append(&label);
                widget.set_halign(gtk::Align::Start);
                row.append(widget);
                if spec.2 == "shell.wallpaper" {
                    if let Control::Text(entry) = &control {
                        super::appearance::wallpaper(&row, entry);
                    }
                }
                if spec.2.starts_with("keybindings.bindings.") {
                    if let (Control::Text(entry), Text(default)) = (&control, spec.3) {
                        let buttons = gtk::Box::new(gtk::Orientation::Horizontal, 4);
                        let record = gtk::Button::with_label("Record shortcut…");
                        let field = entry.clone();
                        record.connect_clicked(move |_| super::recorder::open(&field));
                        buttons.append(&record);
                        let reset = gtk::Button::with_label("Reset shortcut");
                        let field = entry.clone();
                        reset.connect_clicked(move |_| field.set_text(default));
                        buttons.append(&reset);
                        row.append(&buttons);
                    }
                }
                add(spec.0, &row);
                Self { spec, control }
            })
            .collect()
    }
    fn fill_outputs(w: &gtk::ComboBoxText, saved: &str) {
        w.remove_all();
        w.append(Some(""), "Follow active output");
        let list = gtk::prelude::WidgetExt::display(w).monitors();
        for i in 0..list.n_items().min(32) {
            if let Some(name) = list
                .item(i)
                .and_downcast::<gdk::Monitor>()
                .and_then(|m| m.connector())
                .filter(|s| aurora_core::output::valid_name(s))
            {
                w.append(Some(&name), &name);
            }
        }
        if !w.set_active_id(Some(saved)) {
            w.append(Some(saved), &format!("{saved} (not connected)"));
            w.set_active_id(Some(saved));
        }
    }
    pub fn stage_palette(&self, theme: &str, accent: u32, background: u32) {
        match (&self.control, self.spec.2) {
            (Control::Choice(w), "shell.theme") => {
                w.set_active_id(Some(theme));
            }
            (Control::Color(w), key @ ("shell.accent" | "shell.background")) => {
                let c = if key == "shell.accent" {
                    accent
                } else {
                    background
                };
                let rgb = |shift: u32| ((c >> shift) & 255) as f32 / 255.;
                w.set_rgba(&gdk::RGBA::new(rgb(16), rgb(8), rgb(0), 1.));
            }
            _ => (),
        }
    }
    pub fn refresh_outputs(&self) {
        if let (Control::Choice(w), Output) = (&self.control, self.spec.3) {
            let selected = w.active_id().unwrap_or_default();
            Self::fill_outputs(w, &selected);
        }
    }
    pub fn put(&self, doc: &DocumentMut) {
        let legacy = doc.get("shell").and_then(|s| s.get("panels")).is_none();
        match (&self.control, self.spec.2) {
            (Control::Int(w), "shell.panel_height") => w.set_sensitive(legacy),
            (Control::Choice(w), "shell.panel_edge") => w.set_sensitive(legacy),
            _ => (),
        }

        let v = self
            .spec
            .2
            .split('.')
            .try_fold(doc.as_item(), |p, k| p.get(k));
        match (&self.control, self.spec.3) {
            (Control::Text(w), Text(default)) => {
                w.set_text(v.and_then(Item::as_str).unwrap_or(default))
            }
            (Control::Choice(w), Output) => {
                Self::fill_outputs(w, v.and_then(Item::as_str).unwrap_or(""));
            }
            (Control::Choice(w), Choice(_, default)) => {
                w.set_active_id(Some(v.and_then(Item::as_str).unwrap_or(default)));
            }
            (Control::Int(w), Int(default, ..)) => {
                w.set_value(v.and_then(Item::as_integer).unwrap_or(default.into()) as f64)
            }
            (Control::Float(w), Float(default, ..)) => w.set_value(
                v.and_then(Item::as_float)
                    .or_else(|| v.and_then(Item::as_integer).map(|i| i as f64))
                    .unwrap_or(default),
            ),
            (Control::Bool(w), Bool(default)) => {
                w.set_active(v.and_then(Item::as_bool).unwrap_or(default))
            }
            (Control::Color(w), Color(default)) => {
                let c = v.and_then(Item::as_integer).unwrap_or(default.into()) as u32;
                let rgb = |shift: u32| ((c >> shift) & 255) as f32 / 255.;
                w.set_rgba(&gdk::RGBA::new(rgb(16), rgb(8), rgb(0), 1.0))
            }
            _ => unreachable!(),
        }
    }
    pub fn value(&self) -> Value {
        match &self.control {
            Control::Text(w) => w.text().as_str().into(),
            Control::Choice(w) => w.active_id().unwrap_or_default().as_str().into(),
            Control::Int(w) => i64::from(w.value_as_int()).into(),
            Control::Float(w) => w.value().into(),
            Control::Bool(w) => w.is_active().into(),
            Control::Color(w) => {
                let c = w.rgba();
                let n = |v: f32| (v * 255.).round() as i64;
                ((n(c.red()) << 16) | (n(c.green()) << 8) | n(c.blue())).into()
            }
        }
    }
    pub fn apply(&self, doc: &mut DocumentMut, original: &str) {
        let v = self.value();
        if v.to_string() != original {
            patch(doc, self.spec.2, v)
        }
    }
}
fn patch(doc: &mut DocumentMut, path: &str, mut v: Value) {
    let mut dest = doc.as_item_mut();
    for key in path.split('.') {
        dest = &mut dest[key];
    }
    if let Some(old) = dest.as_value() {
        *v.decor_mut() = old.decor().clone()
    }
    *dest = Item::Value(v);
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn preserve_comments_and_unrelated_fields() {
        let s = "# profile\nmax_windows = 17\n[shell]\npanel_height = 28 # chosen\n";
        let mut d = s.parse::<DocumentMut>().unwrap();
        patch(&mut d, "shell.panel_height", 42.into());
        assert_eq!(d.to_string(), s.replace("28", "42"));
        patch(&mut d, "native.input.cursor_size", 32.into());
        assert!(aurora_core::config::Config::parse(&d.to_string()).is_ok());
    }
}
