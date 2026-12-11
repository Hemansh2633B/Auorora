use crate::state::AppState;
use aurora_core::native::{Devices, Press};
use smithay::backend::{
    input::{ButtonState, Event, InputEvent, KeyState, KeyboardKeyEvent, PointerButtonEvent},
    libinput::LibinputInputBackend,
};
pub(super) fn dispatch(event: InputEvent<LibinputInputBackend>, s: &mut AppState, d: &mut Devices) {
    match event {
        InputEvent::DeviceAdded { device } => {
            let id = device.sysname();
            if d.register(id) {
                tracing::info!(id, "input device added");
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
