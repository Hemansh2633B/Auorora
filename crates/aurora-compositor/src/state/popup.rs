//! XDG transient trees share the stack slot of their toplevel. Smithay owns the
//! parent chain, positioner constraint algorithm, configure queue and grab stack.
use super::*;
use smithay::{
    desktop::{
        find_popup_root_surface, get_popup_toplevel_coords, PopupKeyboardGrab, PopupPointerGrab,
        PopupUngrabStrategy,
    },
    input::pointer::Focus,
};

impl AppState {
    fn popup_target(&self, p: &PopupSurface) -> Option<Rectangle<i32, Logical>> {
        let kind = PopupKind::Xdg(p.clone());
        let root = find_popup_root_surface(&kind).ok()?;
        let (rect, b) = if let Some(w) = self.id_for(&root) {
            (self.windows.get(w).ok()?.1, self.monitor(w)?.bounds)
        } else {
            let l = self.layers.iter().find(|l| l.role.wl_surface() == &root)?;
            (l.rect, self.topology.get(l.output).ok()?.bounds)
        };
        let origin = Point::from((rect.x, rect.y)) + get_popup_toplevel_coords(&kind);
        Some(Rectangle::new(
            (-origin.x, -origin.y).into(),
            (b.width as i32, b.height as i32).into(),
        ))
    }

    pub(super) fn track_popup(&mut self, p: PopupSurface, pos: PositionerState) {
        // Validate the immediate parent before walking any protocol-supplied chain.
        let parent = p.get_parent_surface();
        if parent.is_none() && self.xdg_shell_state.popup_surfaces().len() <= 64 {
            p.with_pending_state(|s| s.positioner = pos);
            return;
        }
        if self.xdg_shell_state.popup_surfaces().len() > 64
            || !parent.is_some_and(|parent| {
                self.id_for(&parent).is_some()
                    || self.layers.iter().any(|l| l.role.wl_surface() == &parent)
                    || self.popups.find_popup(&parent).is_some()
            })
        {
            p.send_popup_done();
            return;
        }
        let Some(area) = self.popup_target(&p) else {
            p.send_popup_done();
            return;
        };
        p.with_pending_state(|s| {
            s.positioner = pos;
            s.geometry = pos.get_unconstrained_geometry(area);
        });
        let _ = self.popups.track_popup(PopupKind::Xdg(p));
    }
    pub(super) fn reposition(&self, p: PopupSurface, pos: PositionerState, token: u32) {
        if self.popups.find_popup(p.wl_surface()).is_none() {
            return;
        }
        if let Some(area) = self.popup_target(&p) {
            p.with_pending_state(|s| {
                s.geometry = pos.get_unconstrained_geometry(area);
                s.positioner = pos;
            });
            p.send_repositioned(token);
        }
    }
    pub(super) fn reactive_popups(&self, root: &WlSurface) {
        for (kind, _) in PopupManager::popups_for_surface(root) {
            if let PopupKind::Xdg(p) = kind {
                if let Some(area) = self.popup_target(&p) {
                    let reactive = p.with_pending_state(|s| {
                        if s.positioner.reactive {
                            s.geometry = s.positioner.get_unconstrained_geometry(area);
                        }
                        s.positioner.reactive
                    });
                    if reactive && p.is_initial_configure_sent() {
                        let _ = p.send_pending_configure();
                    }
                }
            }
        }
    }
    /// Smithay drops a dead parent's subtree during cleanup. Notify still-live
    /// children first; they may outlive their parent's role during teardown.
    pub(super) fn remove_popup(&mut self, p: PopupSurface) {
        self.mapped_popups.retain(|s| s != p.wl_surface());
        if let Ok(root) = find_popup_root_surface(&PopupKind::Xdg(p.clone())) {
            let mut orphaned = false;
            for child in self.xdg_shell_state.popup_surfaces() {
                if child.alive() && child.get_parent_surface().as_ref() == Some(p.wl_surface()) {
                    let _ = PopupManager::dismiss_popup(&root, &PopupKind::Xdg(child.clone()));
                    orphaned = true;
                }
            }
            if orphaned
                && self.popup_grab.as_ref().is_some_and(|(g, _)| {
                    g.keyboard_grab_start_data().focus.as_ref() == Some(&root)
                })
            {
                self.cancel_popup_grab();
            }
        }
        self.dirty = true;
    }
    pub(super) fn popup_commit(&mut self, s: &WlSurface) {
        self.popups.commit(s);
        if let Some(PopupKind::Xdg(p)) = self.popups.find_popup(s) {
            if mapped(s) {
                // Role creation may precede parent mapping, content may not.
                if !p.get_parent_surface().is_some_and(|parent| {
                    self.id_for(&parent).is_some_and(|id| {
                        self.windows
                            .get(id)
                            .is_ok_and(|(state, _)| state == WindowState::Mapped)
                    }) || self
                        .layers
                        .iter()
                        .any(|l| l.live && l.role.wl_surface() == &parent)
                        || self.mapped_popups.contains(&parent)
                }) {
                    let kind = PopupKind::Xdg(p);
                    if let Ok(root) = find_popup_root_surface(&kind) {
                        let _ = PopupManager::dismiss_popup(&root, &kind);
                    }
                    return;
                }
                if p.ensure_configured() && !self.mapped_popups.contains(s) {
                    self.mapped_popups.push(s.clone());
                    if let Ok(root) = find_popup_root_surface(&PopupKind::Xdg(p.clone())) {
                        if let Some(i) = self
                            .id_for(&root)
                            .and_then(|w| self.windows.output(w).ok().flatten())
                            .or_else(|| {
                                self.layers
                                    .iter()
                                    .find(|l| l.role.wl_surface() == &root)
                                    .map(|l| l.output)
                            })
                        {
                            self.enter_output(i, s);
                        }
                    }
                }
            } else if self.mapped_popups.contains(s) {
                self.mapped_popups.retain(|p| p != s);
                for m in self.monitors.values() {
                    outputs::leave_tree(&m.output, s)
                }
                let kind = PopupKind::Xdg(p);
                if let Ok(root) = find_popup_root_surface(&kind) {
                    let _ = PopupManager::dismiss_popup(&root, &kind);
                }
                self.cancel_popup_grab();
                return;
            } else if !p.is_initial_configure_sent() {
                if let Some(area) = self.popup_target(&p) {
                    p.with_pending_state(|s| {
                        s.geometry = s.positioner.get_unconstrained_geometry(area)
                    });
                }
                let _ = p.send_configure();
            }
            if let Ok(root) = find_popup_root_surface(&PopupKind::Xdg(p)) {
                self.reactive_popups(&root);
            }
        }
    }
    pub(super) fn dismiss_descendants(&mut self, root: &WlSurface) {
        if self
            .popup_grab
            .as_ref()
            .is_some_and(|(g, _)| g.keyboard_grab_start_data().focus.as_ref() == Some(root))
        {
            self.cancel_popup_grab();
        }
        for (p, _) in PopupManager::popups_for_surface(root) {
            if root.is_alive() {
                let _ = PopupManager::dismiss_popup(root, &p);
            } else if let PopupKind::Xdg(x) = p {
                x.send_popup_done();
            }
        }
    }
    pub(super) fn cancel_popup_grab(&mut self) {
        if let Some((mut grab, _)) = self.popup_grab.take() {
            grab.ungrab(PopupUngrabStrategy::All);
            self.clear_popup_handles();
        }
    }
    fn clear_popup_handles(&mut self) {
        let serial = SERIAL_COUNTER.next_serial();
        self.keyboard.clone().unset_grab(self);
        self.pointer
            .clone()
            .unset_grab(self, serial, self.pointer_time.unwrap_or(0));
        self.pointer_target = None;
        let focus = self
            .windows
            .focused()
            .and_then(|id| self.roles.get(&id))
            .filter(|r| r.top.alive())
            .map(|r| r.top.wl_surface().clone());
        self.keyboard
            .clone()
            .set_focus(self, self.layer_focus.clone().or(focus), serial);
        self.dirty = true;
    }
    pub fn popup_timeout(&self) -> Option<std::time::Duration> {
        let (g, since) = self.popup_grab.as_ref()?;
        (!g.current_grab().as_ref().is_some_and(mapped))
            .then(|| std::time::Duration::from_secs(1).saturating_sub(since.elapsed()))
    }
    pub(super) fn popup_maintenance(&mut self) {
        self.popups.cleanup();
        let Some((grab, since)) = &self.popup_grab else {
            return;
        };
        let grab = grab.clone();
        if grab.has_ended() || grab.current_grab() == grab.keyboard_grab_start_data().focus {
            self.popup_grab = None;
            self.clear_popup_handles();
            return;
        }
        let focus = grab.current_grab();
        if !focus.as_ref().is_some_and(mapped) {
            if since.elapsed().as_secs() >= 1 {
                self.cancel_popup_grab();
            }
            return;
        }
        let serial = grab.serial();
        if self.keyboard.current_focus() != focus || !self.keyboard.has_grab(serial) {
            self.keyboard.clone().set_focus(self, focus, serial);
            self.keyboard
                .clone()
                .set_grab(self, PopupKeyboardGrab::new(&grab), serial);
        }
    }
    pub(super) fn outside_popup_chain(&self) -> bool {
        let Some((grab, _)) = &self.popup_grab else {
            return false;
        };
        let mut top = grab.current_grab();
        let target = self
            .hit_test(self.pointer.current_location())
            .map(|(_, (s, _))| xdg_root(s));
        while let Some(s) = top {
            let Some(PopupKind::Xdg(p)) = self.popups.find_popup(&s) else {
                break;
            };
            if target.as_ref() == Some(&s) {
                return false;
            }
            top = p.get_parent_surface();
        }
        true
    }
    pub(super) fn request_popup_grab(&mut self, p: PopupSurface, seat: WlSeat, serial: Serial) {
        let kind = PopupKind::Xdg(p.clone());
        if self.popups.find_popup(p.wl_surface()).is_none() {
            return;
        }
        let Ok(root) = find_popup_root_surface(&kind) else {
            return;
        };
        let parent = p.get_parent_surface();
        let nested = self.popup_grab.as_ref().is_some_and(|(g, _)| {
            !g.has_ended() && g.current_grab() == parent && g.serial() == serial
        });
        let recent = self.input_token.as_ref().is_some_and(|(s, focus, time)| {
            *s == serial && time.elapsed().as_secs() < 2 && Some(xdg_root(focus.clone())) == parent
        });
        let compatible = !self.pointer.is_grabbed()
            || self.pointer.has_grab(serial)
            || self.popup_grab.as_ref().is_some_and(|(g, _)| {
                g.current_grab() == parent && self.pointer.has_grab(g.serial())
            });
        if !self.host_focused
            || !compatible
            || Seat::from_resource(&seat).as_ref() != Some(&self.seat)
            || self.dragging.is_some()
            || !(self
                .id_for(&root)
                .is_some_and(|id| Some(id) == self.windows.focused())
                || self
                    .layers
                    .iter()
                    .any(|l| l.live && l.role.wl_surface() == &root))
            || !(nested || recent)
            || (self.popup_grab.is_none() && parent.as_ref() != Some(&root))
        {
            let _ = PopupManager::dismiss_popup(&root, &kind);
            self.dirty = true;
            return;
        }
        if let Ok(grab) = self.popups.grab_popup(root, kind, &self.seat, serial) {
            self.input_token = None;
            // A nested popup has not mapped yet. Do not let the previous keyboard
            // grab redirect keys to it until the first acknowledged content commit.
            self.keyboard.clone().unset_grab(self);
            self.pointer
                .clone()
                .set_grab(self, PopupPointerGrab::new(&grab), serial, Focus::Keep);
            self.popup_grab = Some((grab, Instant::now()));
        }
    }
}

fn xdg_root(mut s: WlSurface) -> WlSurface {
    while let Some(parent) = smithay::wayland::compositor::get_parent(&s) {
        s = parent;
    }
    s
}
