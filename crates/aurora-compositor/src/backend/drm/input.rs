use crate::state::AppState;
use aurora_core::native::{Devices, Press};
use smithay::backend::{
    input::{ButtonState, Event, InputEvent, KeyState, KeyboardKeyEvent, PointerButtonEvent},
    libinput::LibinputInputBackend,
};
pub(super) fn dispatch(event: InputEvent<LibinputInputBackend>, s: &mut AppState, d: &mut Devices) {
    match event {
        InputEvent::DeviceAdded { mut device } => {
            let id = device.sysname();
            if d.register(id) {
                use smithay::reexports::input::DeviceCapability;
                let fingers = device.config_tap_finger_count();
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
            for press in d.remove(id) {
                match press {
                    Press::Key(k) => s.seat_key(k.into(), KeyState::Released, 0),
                    Press::Button(b) => s.seat_button(b, ButtonState::Released, 0),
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
