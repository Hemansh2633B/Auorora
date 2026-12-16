//! xdg-activation-v1 is a transferable one-shot user gesture, not a focus API
//! for arbitrary applications. Never put a bearer token in a log or snapshot.
use super::*;
use smithay::wayland::xdg_activation::{
    XdgActivationHandler, XdgActivationState, XdgActivationToken, XdgActivationTokenData,
};
use std::time::Duration;
const TTL: Duration = Duration::from_secs(5);
impl AppState {
    pub(super) fn revoke_activations(&mut self) {
        self.xdg_activation.retain_tokens(|_, _| false);
        self.activation_origin = None;
        self.pending_activation = None;
        self.activation_serial = self.input_token.as_ref().map(|p| p.0);
    }
    pub(super) fn expire_activations(&mut self) {
        self.xdg_activation
            .retain_tokens(|_, t| t.timestamp.elapsed() < TTL);
        if self.pending_activation.as_ref().is_some_and(|(s, ws, t)| {
            !s.is_alive() || *ws != self.windows.active() || t.elapsed() >= TTL
        }) {
            self.pending_activation = None;
        }
    }
    fn activation_allowed(&self) -> bool {
        self.host_focused
            && !self.client_drag
            && self.dragging.is_none()
            && self.popup_grab.is_none()
            && self.layer_focus.is_none()
            && !self.pointer.is_grabbed()
    }
    // Ordinary mapping owns initial focus. Count startup only after a real
    // root buffer commit actually delivered focus; never override map policy.
    pub(super) fn complete_startup(&mut self, surface: &WlSurface) {
        if !self
            .pending_activation
            .as_ref()
            .is_some_and(|(target, _, _)| target == surface)
        {
            return;
        }
        let (_, ws, timestamp) = self.pending_activation.take().unwrap();
        if self.activation_allowed()
            && ws == self.windows.active()
            && timestamp.elapsed() < TTL
            && self.keyboard.current_focus().as_ref() == Some(surface)
        {
            self.activation_count = self.activation_count.saturating_add(1);
        }
    }
}
impl XdgActivationHandler for AppState {
    fn activation_state(&mut self) -> &mut XdgActivationState {
        &mut self.xdg_activation
    }
    fn token_created(&mut self, _: XdgActivationToken, data: XdgActivationTokenData) -> bool {
        let Some((serial, seat)) = data.serial else {
            return false;
        };
        let Some((last, source, when)) = &self.input_token else {
            return false;
        };
        if !self.host_focused
            || self.activation_serial == Some(serial)
            || *last != serial
            || when.elapsed() > Duration::from_secs(2)
            || Seat::from_resource(&seat).as_ref() != Some(&self.seat)
            || source.client().map(|c| c.id()) != data.client_id
            || data.surface.as_ref().is_some_and(|s| s != source)
            || self.keyboard.current_focus().as_ref() != Some(source)
            || self.client_drag
            || self.popup_grab.is_some()
        {
            return false;
        }
        self.xdg_activation.retain_tokens(|_, _| false);
        self.activation_serial = Some(serial);
        self.activation_origin = Some(self.windows.active());
        true
    }
    fn request_activation(
        &mut self,
        token: XdgActivationToken,
        data: XdgActivationTokenData,
        target: WlSurface,
    ) {
        if !self.xdg_activation.remove_token(&token)
            || self.activation_origin.take() != Some(self.windows.active())
            || data.timestamp.elapsed() >= TTL
            || !self.activation_allowed()
        {
            return;
        }
        // Toolkits may redeem before first map, even before assigning the
        // xdg-toplevel role. Hold at most one exact surface, never a PID/app_id.
        let Some(id) = self.id_for(&target).filter(|id| {
            self.windows
                .get(*id)
                .is_ok_and(|s| s.0 == WindowState::Mapped)
        }) else {
            self.pending_activation = Some((target, self.windows.active(), data.timestamp));
            return;
        };
        if !self.windows.output(id).is_ok_and(|o| o.is_some()) {
            return;
        }
        let old = self.windows.focused();
        if self.windows.focus(id).is_ok() {
            self.sync_focus(old, SERIAL_COUNTER.next_serial());
            self.dirty = true;
            self.activation_count = self.activation_count.saturating_add(1);
        }
    }
}
smithay::delegate_xdg_activation!(AppState);
