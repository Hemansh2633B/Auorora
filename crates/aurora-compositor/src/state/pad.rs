//! Treat only explicit enabled/disabled libinput modes as reversible settings.
//! In particular, do not clobber disable-while-external-mouse-is-attached.
use smithay::reexports::input::{Device, SendEventsMode as Mode};
trait Pad {
    fn read(&self) -> Option<bool>;
    fn set(&mut self, enabled: bool) -> bool;
}
impl Pad for Device {
    fn read(&self) -> Option<bool> {
        match self.config_send_events_mode() {
            Mode::ENABLED => Some(true),
            Mode::DISABLED => Some(false),
            _ => None,
        }
    }
    fn set(&mut self, enabled: bool) -> bool {
        self.config_send_events_set_mode(if enabled {
            Mode::ENABLED
        } else {
            Mode::DISABLED
        })
        .is_ok()
    }
}
fn toggle<'a, P: Pad + 'a>(mut pads: impl Iterator<Item = &'a mut P>) -> Option<bool> {
    let pad = pads.next()?;
    if pads.next().is_some() {
        return None;
    }
    let next = !pad.read()?;
    (pad.set(next) && pad.read() == Some(next)).then_some(next)
}
impl super::AppState {
    pub(super) fn toggle_native_pad(&mut self) -> Option<bool> {
        let enabled = toggle(self.pads.values_mut())?;
        self.pad_enabled = Some(enabled);
        Some(enabled)
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[derive(Clone, Copy)]
    struct Fake(Option<bool>, bool, bool);
    impl Pad for Fake {
        fn read(&self) -> Option<bool> {
            self.0
        }
        fn set(&mut self, on: bool) -> bool {
            if self.1 && self.2 {
                self.0 = Some(on);
            }
            self.1
        }
    }
    #[test]
    fn absent_ambiguous_rejected_unconfirmed_and_reconnected() {
        let mut pads = vec![];
        assert_eq!(toggle(pads.iter_mut()), None);
        let ok = Fake(Some(true), true, true);
        pads.extend([ok, ok]);
        assert_eq!(toggle(pads.iter_mut()), None);
        pads.pop();
        for bad in [
            Fake(None, true, true),
            Fake(Some(true), false, false),
            Fake(Some(true), true, false),
        ] {
            pads[0] = bad;
            assert_eq!(toggle(pads.iter_mut()), None);
        }
        pads[0] = ok;
        assert_eq!(toggle(pads.iter_mut()), Some(false));
        assert_eq!(toggle(pads.iter_mut()), Some(true));
    }
}
