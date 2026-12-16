//! Compile human-readable chords once, before accepting input. Match level-zero
//! symbols so Shift+1 and Shift+j do not depend on punctuation/capitalization.
use crate::workspace::WorkspaceId;
use serde::Deserialize;
use std::collections::BTreeMap;
#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Keybindings {
    pub modifier: String,
    pub bindings: BTreeMap<String, String>,
}
impl Default for Keybindings {
    fn default() -> Self {
        Self {
            modifier: "super".into(),
            bindings: Default::default(),
        }
    }
}
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Action {
    System(&'static str),
    Launcher,
    Panel,
    Displays,
    MoveOutput,
    ToggleOutput,
    Switch(WorkspaceId),
    Move(WorkspaceId, bool),
    Layout,
    Focus(bool),
    Task(bool, Option<crate::output::OutputId>),
    Activate(crate::desktop::WindowId),
    Reorder(bool),
    Float,
    Fullscreen,
    Maximize,
    Minimize,
    MinimizeAll,
    PeekDesktop,
    Snap(crate::snap::Snap),
    Close,
    Cancel,
    Previous,
    Populated,
}
pub type Table = BTreeMap<(u8, u32), Action>;
fn mask(s: &str) -> Option<u8> {
    Some(match s {
        "super" => 1,
        "shift" => 2,
        "alt" => 4,
        "ctrl" => 8,
        _ => return None,
    })
}
fn chord(s: &str, primary: u8) -> Result<(u8, u32), String> {
    let lower = s.to_ascii_lowercase();
    let mut parts = lower.split('+').collect::<Vec<_>>();
    let last = parts.pop().unwrap();
    let key = match last {
        "home" => 0xff50,
        "end" => 0xff57,
        "insert" => 0xff63,
        "delete" => 0xffff,
        "pageup" | "page_up" | "prior" => 0xff55,
        "pagedown" | "page_down" | "next" => 0xff56,
        f if f.starts_with('f') && f.len() > 1 => f[1..]
            .parse::<u32>()
            .ok()
            .filter(|n| f == format!("f{n}"))
            .and_then(crate::function_row::function)
            .ok_or_else(|| format!("unknown key symbol in {s}"))?,
        k if k.starts_with("xf86") => crate::function_row::SPECIAL
            .iter()
            .find(|v| v.name.eq_ignore_ascii_case(k))
            .map(|v| v.symbol)
            .ok_or_else(|| format!("unknown key symbol in {s}"))?,
        "tab" => 0xff09,
        "escape" => 0xff1b,
        "space" => 32,
        "return" => 0xff0d,
        "left" => 0xff51,
        "up" => 0xff52,
        "right" => 0xff53,
        "down" => 0xff54,
        s if s.len() == 1 && s.as_bytes()[0].is_ascii_alphanumeric() => s.as_bytes()[0] as u32,
        _ => return Err(format!("unknown key symbol in {s}")),
    };
    let mut mods = 0;
    for part in parts {
        let m = if part == "mod" {
            primary
        } else {
            mask(part).ok_or_else(|| format!("unknown modifier {part}"))?
        };
        if mods & m != 0 {
            return Err(format!("duplicate modifier in {s}"));
        }
        mods |= m;
    }
    Ok((mods, key))
}
impl Keybindings {
    pub fn compile(&self) -> Result<Table, String> {
        let primary =
            mask(&self.modifier.to_ascii_lowercase()).ok_or("invalid primary modifier")?;
        let mut table = Table::new();
        let mut overrides = self.bindings.clone();
        let mut bind = |name: &str, default: &str, action| {
            let spec = overrides.remove(name).unwrap_or_else(|| default.into());
            if spec.is_empty() {
                return Ok(());
            }
            if table.insert(chord(&spec, primary)?, action).is_some() {
                return Err(format!("conflicting binding {name}: {spec}"));
            }
            Ok(())
        };
        for n in 1..=9 {
            let id = WorkspaceId(n);
            for (name, prefix, act) in [
                ("switch", "mod", Action::Switch(id)),
                ("move", "mod+shift", Action::Move(id, false)),
                ("follow", "mod+alt", Action::Move(id, true)),
            ] {
                bind(&format!("{name}_{n}"), &format!("{prefix}+{n}"), act)?;
            }
        }
        for (name, key, act) in [
            ("display_settings", "mod+shift+d", Action::Displays),
            ("focus_panel", "mod+f10", Action::Panel),
            ("launcher", "mod+d", Action::Launcher),
            ("move_output", "mod+o", Action::MoveOutput),
            ("virtual_hotplug", "mod+shift+o", Action::ToggleOutput),
            ("layout", "mod+space", Action::Layout),
            ("next", "mod+j", Action::Focus(true)),
            ("task_next", "alt+tab", Action::Task(true, None)),
            ("task_previous", "alt+shift+tab", Action::Task(false, None)),
            ("cycle", "mod+tab", Action::Focus(true)),
            ("previous", "mod+k", Action::Focus(false)),
            ("down", "mod+shift+j", Action::Reorder(true)),
            ("up", "mod+shift+k", Action::Reorder(false)),
            ("float", "mod+shift+space", Action::Float),
            ("fullscreen", "mod+f", Action::Fullscreen),
            (
                "snap_left",
                "mod+left",
                Action::Snap(crate::snap::Snap::Left),
            ),
            (
                "snap_right",
                "mod+right",
                Action::Snap(crate::snap::Snap::Right),
            ),
            (
                "snap_top_left",
                "",
                Action::Snap(crate::snap::Snap::TopLeft),
            ),
            (
                "snap_top_right",
                "",
                Action::Snap(crate::snap::Snap::TopRight),
            ),
            (
                "snap_bottom_left",
                "",
                Action::Snap(crate::snap::Snap::BottomLeft),
            ),
            (
                "snap_bottom_right",
                "",
                Action::Snap(crate::snap::Snap::BottomRight),
            ),
            ("peek_desktop", "mod+ctrl+d", Action::PeekDesktop),
            ("minimize_all", "", Action::MinimizeAll),
            ("minimize", "mod+h", Action::Minimize),
            ("maximize", "mod+m", Action::Maximize),
            ("close", "ctrl+q", Action::Close),
            ("cancel", "escape", Action::Cancel),
            ("back", "", Action::Previous),
            ("populated", "", Action::Populated),
        ] {
            bind(name, key, act)?;
        }
        for k in crate::function_row::SPECIAL {
            if let Some(name) = k.binding {
                bind(name, k.name, Action::System(name))?;
            }
        }
        for name in ["wifi_toggle", "session_lock", "suspend"] {
            bind(name, "", Action::System(name))?;
        }
        if let Some(key) = overrides.keys().next() {
            return Err(format!("unknown binding action {key}"));
        }
        Ok(table)
    }
}
/// Desktop-scoped launcher commands. This is deliberately not a generic way
/// for a shell client to synthesize key presses or invoke privileged hotkeys.
pub const DESKTOP_ACTIONS: &[(&str, &str, Action)] = &[
    ("layout", "Cycle workspace layout", Action::Layout),
    (
        "peek_desktop",
        "Peek at desktop or restore windows",
        Action::PeekDesktop,
    ),
    ("back", "Return to previous workspace", Action::Previous),
    (
        "populated",
        "Next workspace with windows",
        Action::Populated,
    ),
    (
        "minimize_all",
        "Minimize or restore workspace windows",
        Action::MinimizeAll,
    ),
];

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn bindings_are_compiled_before_startup() {
        let mut k = Keybindings::default();
        let tbl = k.compile().unwrap();
        assert_eq!(tbl[&(3, b'1' as u32)], Action::Move(WorkspaceId(1), false));
        k.bindings.insert("next".into(), "mod+k".into());
        assert!(k.compile().unwrap_err().contains("conflicting"));
        k.bindings.insert("next".into(), "mod+boat".into());
        assert!(k.compile().unwrap_err().contains("unknown key"));
    }
}

#[cfg(test)]
mod function_tests {
    use super::*;
    #[test]
    fn function_chords() {
        let mut k = Keybindings::default();
        let d = k.compile().unwrap();
        for n in 1..=24 {
            let sym = crate::function_row::function(n).unwrap();
            assert_eq!(chord(&format!("F{n}"), 1), Ok((0, sym)));
            assert!(!d.contains_key(&(0, sym)));
        }
        assert_eq!(d[&(1, 0xffc7)], Action::Panel);
        for s in ["f0", "f01", "f25", "f-1", "ctrl+ctrl+f5", "xf86bogus"] {
            assert!(chord(s, 1).is_err());
        }
        for s in [
            "ctrl+F5",
            "shift+f10",
            "alt+f4",
            "super+f12",
            "Home",
            "End",
            "Insert",
            "Delete",
            "Page_Up",
            "PageDown",
        ] {
            assert!(chord(s, 1).is_ok());
        }
        k.bindings.insert("next".into(), "xf86audiomute".into());
        assert!(k.compile().is_err());
        k.bindings.insert("mute".into(), String::new());
        assert_eq!(k.compile().unwrap()[&(0, 0x1008ff12)], Action::Focus(true));
    }
}
