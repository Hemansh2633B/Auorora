//! Hardware policy without file descriptors or Smithay objects.
use crate::{
    config::ConfigError,
    output::{valid_name, Orientation},
};
use serde::Deserialize;

#[derive(Clone, Debug, Deserialize, PartialEq)]
#[serde(default, deny_unknown_fields)]
pub struct Native {
    pub drm_device: String,
    pub rendering: Rendering,
    pub direct_scanout: bool,
    pub input: Input,
    pub outputs: Vec<Connector>,
}
impl Default for Native {
    fn default() -> Self {
        Self {
            drm_device: "auto".into(),
            rendering: Rendering::Gles,
            direct_scanout: false,
            input: Input::default(),
            outputs: vec![],
        }
    }
}
#[derive(Clone, Copy, Debug, Deserialize, PartialEq)]
#[serde(rename_all = "lowercase")]
pub enum Rendering {
    Gles,
}
#[derive(Clone, Debug, Deserialize, PartialEq)]
#[serde(default, deny_unknown_fields)]
pub struct Input {
    pub xkb_layout: String,
    pub xkb_variant: String,
    pub xkb_options: String,
    pub repeat_rate: i32,
    pub repeat_delay: i32,
    pub cursor_size: u32,
    pub cursor_theme: String,
    pub gestures: bool,
    pub swipe_threshold: u16,
    pub touchpad_enabled: Option<bool>,
    pub tap_to_click: Option<bool>,
    pub pointer_speed: Option<i16>,
    pub natural_scroll: Option<bool>,
    pub left_handed: Option<bool>,
}
impl Default for Input {
    fn default() -> Self {
        Self {
            xkb_layout: String::new(),
            xkb_variant: String::new(),
            xkb_options: String::new(),
            repeat_rate: 25,
            repeat_delay: 600,
            cursor_size: 24,
            cursor_theme: "default".into(),
            gestures: true,
            swipe_threshold: 80,
            touchpad_enabled: None,
            tap_to_click: None,
            pointer_speed: None,
            natural_scroll: None,
            left_handed: None,
        }
    }
}
#[derive(Clone, Debug, Deserialize, PartialEq)]
#[serde(default, deny_unknown_fields)]
pub struct Connector {
    pub name: String,
    pub mode: String,
    pub refresh_mhz: Option<i32>,
    pub enabled: bool,
    pub x: Option<i32>,
    pub y: Option<i32>,
    pub scale: u8,
    pub transform: Orientation,
}
impl Default for Connector {
    fn default() -> Self {
        Self {
            name: String::new(),
            mode: "preferred".into(),
            refresh_mhz: None,
            enabled: true,
            x: None,
            y: None,
            scale: 1,
            transform: Orientation::Normal,
        }
    }
}
fn dimensions(s: &str) -> Option<(i32, i32)> {
    let (w, h) = s.split_once('x')?;
    let (w, h) = (w.parse().ok()?, h.parse().ok()?);
    ((1..=16384).contains(&w) && (1..=16384).contains(&h)).then_some((w, h))
}
impl Native {
    pub fn validate(&self) -> Result<(), ConfigError> {
        let bad = ConfigError::InvalidValue;
        if self.drm_device != "auto"
            && !self
                .drm_device
                .strip_prefix("/dev/dri/card")
                .is_some_and(|s| {
                    !s.is_empty() && s.len() <= 4 && s.bytes().all(|b| b.is_ascii_digit())
                })
        {
            return Err(bad(
                "native.drm_device: use auto or an absolute /dev/dri/cardN path",
            ));
        }
        if self.direct_scanout {
            return Err(bad(
                "direct scanout is not implemented; use composited GLES",
            ));
        }
        let i = &self.input;
        if !(24..=400).contains(&i.swipe_threshold)
            || i.pointer_speed.is_some_and(|v| !(-100..=100).contains(&v))
            || !(0..=100).contains(&i.repeat_rate)
            || !(100..=5000).contains(&i.repeat_delay)
            || !(8..=128).contains(&i.cursor_size)
            || !valid_name(&i.cursor_theme)
            || [&i.xkb_layout, &i.xkb_variant, &i.xkb_options]
                .iter()
                .any(|s| {
                    s.len() > 256
                        || !s
                            .bytes()
                            .all(|b| b.is_ascii_alphanumeric() || b"_:,+-".contains(&b))
                })
        {
            return Err(bad("invalid XKB, repeat, or cursor configuration"));
        }
        if self.outputs.len() > 8 {
            return Err(bad("at most eight native outputs"));
        }
        for (n, o) in self.outputs.iter().enumerate() {
            if !valid_name(&o.name)
                || self.outputs[..n].iter().any(|p| {
                    p.name == o.name
                        || (p.enabled && o.enabled && p.x.is_some() && p.x == o.x && p.y == o.y)
                })
                || !(1..=4).contains(&o.scale)
                || o.x.is_some() != o.y.is_some()
                || [o.x, o.y]
                    .into_iter()
                    .flatten()
                    .any(|p| !(0..=32768).contains(&p))
                || o.refresh_mhz
                    .is_some_and(|r| !(1000..=1_000_000).contains(&r))
                || (o.mode != "preferred" && dimensions(&o.mode).is_none())
            {
                return Err(bad(
                    "invalid or duplicate native connector, position, scale, mode or refresh_mhz",
                ));
            }
        }
        Ok(())
    }
}
/// Index into one connector's current kernel mode snapshot, never an output ID.
pub fn select_mode(policy: &Connector, modes: &[(i32, i32, i32, bool)]) -> Option<usize> {
    let wanted = dimensions(&policy.mode);
    modes
        .iter()
        .enumerate()
        .filter(|(_, m)| {
            m.0 > 0
                && m.1 > 0
                && m.2 > 0
                && wanted.map_or(true, |v| v == (m.0, m.1))
                && policy.refresh_mhz.map_or(true, |v| v == m.2)
        })
        .max_by_key(|(_, m)| (m.3, i64::from(m.0) * i64::from(m.1), m.2))
        .map(|(i, _)| i)
}
/// One dirty bit and at most one flip in flight per CRTC. Damage arriving
/// during scanout remains pending until its completion event.
#[derive(Default, Debug)]
pub struct FrameGate {
    dirty: bool,
    pending: Option<std::time::Instant>,
}
impl FrameGate {
    pub fn invalidate(&mut self) {
        self.dirty = true
    }
    pub fn start(&mut self) -> bool {
        if self.pending.is_some() || !self.dirty {
            return false;
        }
        self.dirty = false;
        true
    }
    pub fn queued(&mut self, at: std::time::Instant) {
        self.pending = Some(at)
    }
    /// The event-loop wake and failure check use exactly the same deadline.
    pub fn wait(&self, now: std::time::Instant) -> Option<std::time::Duration> {
        self.pending.map(|at| {
            std::time::Duration::from_secs(3).saturating_sub(now.saturating_duration_since(at))
        })
    }
    pub fn complete(&mut self) {
        self.pending = None
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn native_example_and_coordinate_conversion() {
        let c =
            crate::config::Config::parse(include_str!("../../../examples/native.toml")).unwrap();
        assert_eq!(c.native.input.repeat_rate, 25);
        assert!(
            crate::config::Config::parse("xwayland=true")
                .unwrap()
                .xwayland
        );
        let r = crate::desktop::Rect {
            x: 0,
            y: 0,
            width: 640,
            height: 480,
        };
        let mut t = crate::output::Topology::default();
        t.register("A".into(), r, 1).unwrap();
        t.register("B".into(), crate::desktop::Rect { x: 740, ..r }, 2)
            .unwrap();
        assert_eq!(t.nearest(720., 20.), Some((740., 20.)));
        assert_eq!(t.nearest(-50., -1.), Some((0., 0.)));
        assert_eq!(t.nearest(750., 50.), Some((750., 50.)));
    }
    #[test]
    fn constraints() {
        let mut p = Connector::default();
        let m = [(3840, 2160, 60000, false), (1920, 1080, 59940, true)];
        assert_eq!(select_mode(&p, &m), Some(1));
        p.mode = "3840x2160".into();
        assert_eq!(select_mode(&p, &m), Some(0));
        p.refresh_mhz = Some(120000);
        assert_eq!(select_mode(&p, &m), None)
    }
    #[test]
    fn flip_backpressure() {
        let mut g = FrameGate::default();
        g.invalidate();
        assert!(g.start());
        let start = std::time::Instant::now();
        g.queued(start);
        assert_eq!(g.wait(start), Some(std::time::Duration::from_secs(3)));
        assert_eq!(
            g.wait(start + std::time::Duration::from_secs(3)),
            Some(std::time::Duration::ZERO)
        );
        g.invalidate();
        assert!(!g.start());
        g.complete();
        assert!(g.wait(start).is_none());
        assert!(g.start());
        assert!(!g.start())
    }
    #[test]
    fn invalid_config() {
        for s in [
            "[native]\ndrm_device='/dev/input/event0'",
            "[native.input]\nrepeat_rate=-2",
            "[[native.outputs]]\nname='DP-1'\ny=7",
            "[[native.outputs]]\nname='DP-1'\n[[native.outputs]]\nname='DP-1'",
            "[native]\nrendering='vulkan'",
        ] {
            assert!(crate::config::Config::parse(s).is_err())
        }
    }
}

/// Seat aggregation (multiple keyboards/mice may hold the same code). Never
/// synthesize a release for another device's still-held modifier or button.
#[derive(Copy, Clone, Debug, Eq, PartialEq, Ord, PartialOrd)]
pub enum Press {
    Key(u32),
    Button(u32),
}
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Swipe {
    Next,
    Previous,
    Tasks,
}
#[derive(Default)]
pub struct Devices {
    swipe: Option<(String, f64, f64)>,
    held: std::collections::BTreeMap<String, std::collections::BTreeSet<Press>>,
}
impl Devices {
    /// Graphics-only reacquisition does not re-enumerate libinput devices.
    /// The seat has balanced delivered presses; discard pre-blur aggregates.
    pub fn clear_held(&mut self) {
        self.swipe = None;
        for set in self.held.values_mut() {
            set.clear();
        }
    }
    pub fn swipe_begin(&mut self, id: &str, fingers: u32) {
        if !self.contains(id) || self.swipe.as_ref().is_some_and(|(owner, _, _)| owner != id) {
            return;
        }
        self.swipe = (fingers == 3).then(|| (id.into(), 0., 0.));
    }
    pub fn swipe_delta(&mut self, id: &str, dx: f64, dy: f64) {
        if let Some((owner, x, y)) = &mut self.swipe {
            if owner == id {
                *x += dx;
                *y += dy;
            }
        }
    }
    pub fn swipe_end(&mut self, id: &str, cancel: bool, threshold: u16) -> Option<Swipe> {
        if !self.swipe.as_ref().is_some_and(|(owner, _, _)| owner == id) {
            return None;
        }
        let (_, x, y) = self.swipe.take()?;
        if cancel || !x.is_finite() || !y.is_finite() {
            return None;
        }
        let t = f64::from(threshold);
        if x.abs() >= t && x.abs() > 1.5 * y.abs() {
            Some(if x < 0. { Swipe::Next } else { Swipe::Previous })
        } else if -y >= t && -y > 1.5 * x.abs() {
            Some(Swipe::Tasks)
        } else {
            None
        }
    }
    pub fn register(&mut self, id: &str) -> bool {
        if self.held.len() >= 64 || id.len() > 128 {
            return false;
        }
        self.held.entry(id.into()).or_default();
        true
    }
    pub fn transition(&mut self, id: &str, p: Press, down: bool) -> bool {
        let was = self.held.values().any(|set| set.contains(&p));
        let Some(set) = self.held.get_mut(id) else {
            return false;
        };
        if down {
            if set.len() >= 800 || !set.insert(p) {
                return false;
            }
            self.swipe = None;
        } else {
            set.remove(&p);
        }
        was != self.held.values().any(|set| set.contains(&p))
    }
    pub fn remove(&mut self, id: &str) -> Vec<Press> {
        let _ = self.swipe_end(id, true, 1);
        self.held
            .remove(id)
            .into_iter()
            .flatten()
            .filter(|p| !self.held.values().any(|s| s.contains(p)))
            .collect()
    }
    pub fn contains(&self, id: &str) -> bool {
        self.held.contains_key(id)
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SeatPhase {
    Waiting,
    Acquiring,
    Active,
    Paused,
    Stopping,
}
impl SeatPhase {
    pub fn activation(&mut self) {
        if *self != Self::Stopping {
            *self = Self::Acquiring;
        }
    }
    pub fn ready(&mut self) {
        if *self == Self::Acquiring {
            *self = Self::Active;
        }
    }
    pub fn pause(&mut self) {
        if *self != Self::Stopping {
            *self = Self::Paused;
        }
    }
    pub fn can_present(self) -> bool {
        self == Self::Active
    }
}
#[cfg(test)]
mod lifecycle_tests {
    use super::*;
    #[test]
    fn graphics_reopen_preserves_inventory_not_held_state() {
        let mut devices = Devices::default();
        devices.register("kbd");
        for _ in 0..4 {
            assert!(devices.transition("kbd", Press::Key(29), true));
            devices.clear_held();
            assert!(!devices.transition("kbd", Press::Key(29), false));
            assert!(devices.contains("kbd"));
        }
    }
    #[test]
    fn modifiers_across_unplug() {
        let mut d = Devices::default();
        d.register("a");
        d.register("b");
        let key = Press::Key(50);
        assert!(d.transition("a", key, true));
        assert!(!d.transition("b", key, true));
        assert!(d.remove("a").is_empty());
        assert_eq!(d.remove("b"), vec![key]);
    }
    #[test]
    fn repeated_device_and_seat_lifetimes() {
        let mut d = Devices::default();
        let mut phase = SeatPhase::Waiting;
        for _ in 0..128 {
            phase.activation();
            assert!(!phase.can_present());
            phase.ready();
            assert!(phase.can_present());
            for name in ["kbd", "mouse"] {
                assert!(d.register(name));
            }
            let k = Press::Key(37);
            let b = Press::Button(272);
            assert!(d.transition("kbd", k, true));
            assert!(d.transition("mouse", b, true));
            assert_eq!(d.remove("mouse"), vec![b]);
            assert!(d.contains("kbd"));
            assert_eq!(d.remove("kbd"), vec![k]);
            phase.pause();
            phase.ready();
            assert!(!phase.can_present());
        }
    }
    #[test]
    fn revoke_and_reacquire() {
        let mut s = SeatPhase::Waiting;
        s.activation();
        assert!(!s.can_present());
        s.ready();
        assert!(s.can_present());
        s.pause();
        s.ready();
        assert!(!s.can_present());
        s.activation();
        s.ready();
        assert!(s.can_present());
        s = SeatPhase::Stopping;
        s.activation();
        assert!(!s.can_present())
    }
}

#[cfg(test)]
mod swipe_tests {
    use super::*;
    #[test]
    fn removed_device_and_duplicate_events_do_not_cancel_another_pads_swipe() {
        let mut d = Devices::default();
        for id in ["pad", "usb", "kbd"] {
            d.register(id);
        }
        let key = Press::Key(42);
        assert!(d.transition("kbd", key, true));
        d.remove("usb");
        d.swipe_begin("pad", 3);
        d.swipe_delta("pad", -45., 0.);
        assert!(!d.transition("usb", key, true));
        assert!(!d.transition("kbd", key, true));
        d.swipe_begin("usb", 3);
        d.swipe_delta("pad", -45., 0.);
        assert_eq!(d.swipe_end("pad", false, 80), Some(Swipe::Next));
        assert_eq!(d.remove("kbd"), vec![key]);
    }
    #[test]
    fn only_completed_three_finger_axis_dominant_swipes() {
        let mut d = Devices::default();
        d.register("pad");
        for (f, dx, dy, c, result) in [
            (2, -100., 0., false, None),
            (3, -79., 0., false, None),
            (3, -90., 80., false, None),
            (3, 100., 0., true, None),
            (3, -80., 2., false, Some(Swipe::Next)),
            (3, 0., -81., false, Some(Swipe::Tasks)),
        ] {
            d.swipe_begin("pad", f);
            d.swipe_delta("pad", dx, dy);
            assert_eq!(d.swipe_end("other", false, 80), None);
            assert_eq!(d.swipe_end("pad", c, 80), result);
            assert_eq!(d.swipe_end("pad", false, 80), None);
        }
    }
}
