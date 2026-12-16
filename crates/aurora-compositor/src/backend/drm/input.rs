use crate::state::AppState;
use aurora_core::native::{Devices, Press};
use smithay::backend::{
    input::{
        ButtonState, Event, GestureBeginEvent, GestureEndEvent, GestureSwipeUpdateEvent,
        InputEvent, KeyState, KeyboardKeyEvent, PointerButtonEvent,
    },
    libinput::LibinputInputBackend,
};
pub(super) fn dispatch(event: InputEvent<LibinputInputBackend>, s: &mut AppState, d: &mut Devices) {
    match event {
        InputEvent::DeviceAdded { mut device } => {
            let id = device.sysname();
            if d.register(id) {
                use smithay::reexports::input::DeviceCapability;
                let fingers = device.config_tap_finger_count();
                let mut caps = [
                    (
                        "keyboard",
                        device.has_capability(DeviceCapability::Keyboard),
                    ),
                    ("pointer", device.has_capability(DeviceCapability::Pointer)),
                    ("touch", device.has_capability(DeviceCapability::Touch)),
                    ("swipe", device.has_capability(DeviceCapability::Gesture)),
                    ("tap", fingers > 0),
                    ("pointer-speed", device.config_accel_is_available()),
                    ("left-handed", device.config_left_handed_is_available()),
                    ("natural-scroll", device.config_scroll_has_natural_scroll()),
                ]
                .into_iter()
                .filter(|(_, v)| *v)
                .map(|(n, _)| n)
                .collect::<Vec<_>>()
                .join(", ");
                if device.has_capability(DeviceCapability::Keyboard) {
                    use aurora_core::function_row::{function_code, SPECIAL};
                    for n in 1..=24 {
                        if device.keyboard_has_key(function_code(n).unwrap()) == Ok(true) {
                            caps.push_str(&format!(" F{n}({})", function_code(n).unwrap()));
                        }
                    }
                    for k in SPECIAL {
                        if device.keyboard_has_key(k.evdev) == Ok(true) {
                            let mapping = match s.bindings.get(&(0, k.symbol)) {
                                Some(action) => format!("{action:?}"),
                                None => "unassigned/forward".into(),
                            };
                            caps.push_str(&format!(" {}({}; {})", k.name, k.evdev, mapping));
                        }
                    }
                }
                use smithay::reexports::input::SendEventsMode as Mode;
                if fingers > 0 && device.config_send_events_modes().contains(Mode::DISABLED) {
                    if let Some(on) = s.pad_enabled.or(s.config.native.input.touchpad_enabled) {
                        let _ = device.config_send_events_set_mode(if on {
                            Mode::ENABLED
                        } else {
                            Mode::DISABLED
                        });
                    }
                    s.pads.insert(id.to_string(), device.clone());
                }
                s.input_caps.insert(id.to_string(), caps);
                tracing::info!(
                    id,
                    keyboard = device.has_capability(DeviceCapability::Keyboard),
                    pointer = device.has_capability(DeviceCapability::Pointer),
                    touch = device.has_capability(DeviceCapability::Touch),
                    tap_fingers = fingers,
                    "input device added"
                );
                let prefs = &s.config.native.input;
                if let Some(speed) = prefs
                    .pointer_speed
                    .filter(|_| device.config_accel_is_available())
                {
                    if let Err(e) = device.config_accel_set_speed(f64::from(speed) / 100.) {
                        tracing::warn!(?e, "pointer speed unavailable");
                    }
                }
                if let Some(on) = prefs
                    .left_handed
                    .filter(|_| device.config_left_handed_is_available())
                {
                    if let Err(e) = device.config_left_handed_set(on) {
                        tracing::warn!(?e, "primary button unavailable");
                    }
                }
                if let Some(on) = prefs
                    .natural_scroll
                    .filter(|_| device.config_scroll_has_natural_scroll())
                {
                    if let Err(e) = device.config_scroll_set_natural_scroll_enabled(on) {
                        tracing::warn!(?e, "natural scroll unavailable");
                    }
                }
                if fingers > 0 {
                    if let Some(enable) = s.config.native.input.tap_to_click {
                        if let Err(e) = device.config_tap_set_enabled(enable) {
                            tracing::warn!(?e, "touchpad rejected tap-to-click setting");
                        }
                    }
                }
            } else {
                tracing::warn!(id, "input admission limit");
            }
        }
        InputEvent::DeviceRemoved { device } => {
            let id = device.sysname();
            s.pads.remove(id);
            s.input_caps.remove(id);
            for press in d.remove(id) {
                match press {
                    Press::Key(k) => s.seat_key(k.into(), KeyState::Released, 0),
                    Press::Button(b) => s.lost_pointer_button(b),
                }
            }
            tracing::info!(id, "input device removed");
        }
        InputEvent::Keyboard { event } => {
            let key = event.key_code();
            if d.transition(
                event.device().sysname(),
                Press::Key(key.raw()),
                event.state() == KeyState::Pressed,
            ) {
                s.seat_key(key, event.state(), event.time_msec());
            }
        }
        InputEvent::PointerButton { event } => {
            let b = event.button_code();
            if d.transition(
                event.device().sysname(),
                Press::Button(b),
                event.state() == ButtonState::Pressed,
            ) {
                s.seat_button(b, event.state(), event.time_msec());
            }
        }
        InputEvent::GestureSwipeBegin { event } => {
            d.swipe_begin(
                event.device().sysname(),
                if s.accepts_system_swipe() {
                    event.fingers()
                } else {
                    0
                },
            );
        }
        InputEvent::GestureSwipeUpdate { event } => {
            let device = event.device();
            if s.accepts_system_swipe() {
                d.swipe_delta(device.sysname(), event.delta_x(), event.delta_y());
            } else {
                let _ = d.swipe_end(device.sysname(), true, 1);
            }
        }
        InputEvent::GestureSwipeEnd { event } => {
            if let Some(action) = d.swipe_end(
                event.device().sysname(),
                event.cancelled() || !s.accepts_system_swipe(),
                s.config.native.input.swipe_threshold,
            ) {
                s.finish_system_swipe(action);
            }
        }
        other => {
            let allowed = match &other {
                InputEvent::PointerAxis { event } => d.contains(event.device().sysname()),
                InputEvent::PointerMotion { event } => d.contains(event.device().sysname()),
                InputEvent::PointerMotionAbsolute { event } => d.contains(event.device().sysname()),
                _ => false,
            };
            if allowed {
                s.handle_input(other, s.output_size());
            }
        }
    }
}
