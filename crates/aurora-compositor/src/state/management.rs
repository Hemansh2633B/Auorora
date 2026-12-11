//! Bridge core policy transitions to the single seat and XDG configure stream.
use super::*;
use aurora_core::bindings::Action;
impl AppState {
    pub(super) fn shortcut(&mut self, action: Action, serial: Serial) {
        let old = self.windows.focused();
        if action == Action::Close {
            if let Some(id) = old {
                self.roles[&id].top.send_close()
            }
            return;
        }
        if let Some(id) = self.dragging {
            self.cancel_drag(id)
        }
        self.cancel_popup_grab();
        if action == Action::Cancel {
            return;
        }
        // Balance an implicit click grab before hiding or moving its target. Winit's
        // later physical release is discarded because it is no longer in pressed_buttons.
        for button in std::mem::take(&mut self.pressed_buttons) {
            self.pointer.clone().button(
                self,
                &ButtonEvent {
                    button,
                    state: ButtonState::Released,
                    serial,
                    time: self.pointer_time.unwrap_or(0),
                },
            );
        }
        self.pointer.clone().frame(self);
        self.input_token = None;
        match action {
            Action::Switch(ws) => {
                let _ = self.windows.switch(ws);
            }
            Action::Move(ws, follow) => {
                if let Some(id) = old {
                    let _ = self.windows.transfer(id, ws, follow);
                }
            }
            Action::Layout => self.windows.cycle_layout(),
            Action::Focus(next) => self.windows.navigate(next, false),
            Action::Reorder(next) => self.windows.navigate(next, true),
            Action::Float => {
                if let Some(id) = old {
                    let _ = self.windows.toggle_float(id);
                }
            }
            Action::Previous => self.windows.back(),
            Action::Populated => self.windows.next_populated(),
            Action::Fullscreen | Action::Maximize => {
                if let Some(id) = old {
                    let top = self.roles[&id].top.clone();
                    let m = self.windows.placement(id).unwrap().requested;
                    self.request_mode(
                        &top,
                        (action == Action::Fullscreen).then_some(!m.fullscreen),
                        (action == Action::Maximize).then_some(!m.maximized),
                    );
                }
            }
            Action::Cancel | Action::Close => unreachable!(),
        }
        self.layout_dirty = true;
        self.dirty = true;
        self.sync_focus(old, serial);
    }
    pub fn flush_layout(&mut self) {
        if !std::mem::take(&mut self.layout_dirty) {
            return;
        }
        let size = self.output_size();
        for (id, r) in self.windows.reflow(size) {
            let placement = self.windows.placement_mut(id).unwrap();
            if placement.requested.floating() {
                let top = &self.roles[&id].top;
                top.with_pending_state(|s| s.size = Some((r.width as i32, r.height as i32).into()));
                self.roles.get_mut(&id).unwrap().layout_serial = top.send_pending_configure();
            } else {
                placement.set_restore(r);
            }
            self.reactive_popups(self.roles[&id].top.wl_surface());
        }
    }
    pub fn clip(&self, id: WindowId, surface: &WlSurface) -> Option<Rect> {
        if self.roles[&id].top.wl_surface() != surface
            || !self.windows.placement(id).ok()?.committed.floating()
        {
            return None;
        }
        self.windows.slot(id).ok()?
    }
}
