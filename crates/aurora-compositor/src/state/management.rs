//! Bridge core policy transitions to the single seat and XDG configure stream.
use super::*;
use aurora_core::bindings::Action;
impl AppState {
    #[cfg(feature = "native")]
    pub(crate) fn accepts_system_swipe(&self) -> bool {
        self.host_focused
            && self.config.native.input.gestures
            && self.pressed_buttons.is_empty()
            && self.popup_grab.is_none()
            && !self.client_drag
            && self.dragging.is_none()
            && !self.pointer.is_grabbed()
            && self.launcher.is_none()
    }
    #[cfg(feature = "native")]
    pub(crate) fn finish_system_swipe(&mut self, swipe: aurora_core::native::Swipe) {
        use aurora_core::{native::Swipe, workspace::WorkspaceId};
        let step = match swipe {
            Swipe::Next => 1,
            Swipe::Previous => -1,
            Swipe::Tasks => {
                self.shortcut(Action::Task(true, None), SERIAL_COUNTER.next_serial());
                return;
            }
        };
        let mut ws = i16::from(self.windows.active().0) + step;
        while (1..=9).contains(&ws) {
            let id = WorkspaceId(ws as u8);
            if self.windows.workspace(id).is_ok() {
                self.shortcut(Action::Switch(id), SERIAL_COUNTER.next_serial());
                return;
            }
            ws += step;
        }
    }
    pub(crate) fn shortcut(&mut self, action: Action, serial: Serial) {
        self.cancel_client_drag(serial);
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
        if action == Action::Cancel && !self.windows.peeking() {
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
        let origin = self.windows.active();
        match action {
            Action::System(_) => return, // handled at the seat filter, never by shell commands
            Action::Displays => self.open_display_settings(),
            Action::Panel => {
                self.launcher = None;
                self.panel_keyboard = if self.visual_switcher && self.panel_keyboard.is_none() {
                    self.topology.active
                } else {
                    None
                };
            }
            Action::Launcher => {
                self.panel_keyboard = None;
                self.switch_direction = None;
                self.launcher = if self.launcher.is_none() {
                    self.topology.active
                } else {
                    None
                }
            }
            Action::ToggleOutput => {
                if !self.native && self.config.outputs.virtual_pair {
                    self.revert_display();
                    self.displays.custom_canvas = false;
                    self.pair = !self.pair;
                    self.resize_output(self.canvas);
                }
            }
            Action::MoveOutput => {
                if let Some(w) = old {
                    let dest = self
                        .topology
                        .iter()
                        .find(|(i, _)| Some(*i) != self.windows.output(w).unwrap())
                        .map(|p| p.0);
                    if let Some(i) = dest {
                        self.move_to(w, Some(i));
                        let _ = self.topology.select(i);
                    }
                }
            }
            Action::Switch(ws) => {
                let _ = self.windows.switch(ws);
            }
            Action::Move(ws, follow) => {
                if let Some(id) = old {
                    let _ = self.windows.transfer(id, ws, follow);
                }
            }
            Action::Snap(cell) => {
                if let Some(id) = old {
                    let _ = self.windows.snap(id, cell);
                }
            }
            Action::Cancel | Action::PeekDesktop => {
                self.panel_keyboard = None;
                self.launcher = None;
                self.switch_direction = None;
                self.windows.toggle_peek();
                self.revoke_activations();
            }
            Action::MinimizeAll => {
                self.panel_keyboard = None;
                self.windows.toggle_minimize_all();
            }
            Action::Minimize => {
                if let Some(id) = old {
                    let _ = self.windows.minimize(id);
                }
            }
            Action::Layout => self.windows.cycle_layout(),
            Action::Activate(id) => {
                self.launcher = None;
                let _ = self.windows.focus(id);
            }
            Action::Task(next, None) if self.visual_switcher => {
                self.switch_direction = Some(next);
                self.launcher = self.topology.active;
            }
            Action::Task(next, out) => {
                if let Some(o) = out.or(self.topology.active) {
                    self.windows.cycle_task(o, next)
                }
            }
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
            Action::Close => unreachable!(),
        }
        if self.windows.active() != origin {
            self.revoke_activations();
        }
        self.layout_dirty = true;
        self.dirty = true;
        self.sync_focus(old, serial);
        self.refresh_pointer();
    }
    pub(super) fn prepare_layout(&mut self) {
        if !std::mem::take(&mut self.layout_dirty) {
            return;
        }
        for (output, m) in self.topology.iter() {
            for (id, r) in self.windows.reflow_output(output, m.work) {
                self.roles.get_mut(&id).unwrap().layout_goal = Some(r);
                self.reactive_popups(self.roles[&id].top.wl_surface());
            }
        }
    }
    pub fn flush_layout(&mut self) {
        self.prepare_layout();
        for (&id, role) in &mut self.roles {
            if role.layout_goal.is_none()
                || self.windows.owner(id).unwrap() != self.windows.active()
            {
                continue;
            }
            let Some(r) = role.layout_goal.take() else {
                continue;
            };
            let tiled = self.windows.slot(id).unwrap().is_some();
            let placement = self.windows.placement_mut(id).unwrap();
            if placement.requested.floating() {
                let top = &role.top;
                let size = layout_size(top, r);
                top.with_pending_state(|s| {
                    interaction::set_tile_flags(s, tiled);
                    s.size = Some(size.into())
                });
                let serial = top.send_pending_configure();
                if serial.is_some() {
                    role.layout_serial = serial;
                } else if role.layout_serial.is_none() {
                    self.windows.finish_restore(id).unwrap();
                }
            } else {
                placement.set_restore(r);
            }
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

/// Request the client bounds, but never expand the visible cell.
pub(super) fn layout_size(top: &ToplevelSurface, r: Rect) -> (i32, i32) {
    with_states(top.wl_surface(), |s| {
        let mut cached = s.cached_state.get::<SurfaceCachedState>();
        let s = cached.current();
        let dimension = |cell: u32, min: i32, max: i32| {
            let lo = min.max(1);
            let hi = if max > 0 { max.max(lo) } else { i32::MAX };
            (cell as i32).clamp(lo, hi)
        };
        (
            dimension(r.width, s.min_size.w, s.max_size.w),
            dimension(r.height, s.min_size.h, s.max_size.h),
        )
    })
}
