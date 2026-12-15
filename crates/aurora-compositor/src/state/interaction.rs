use super::*;
use smithay::{
    input::pointer::*,
    wayland::{
        compositor::get_parent,
        shell::xdg::{ToplevelState, XdgToplevelSurfaceData},
    },
};

pub(super) struct ResizeAnchor {
    start: Rect,
    edges: Drag,
    final_serial: Option<Serial>,
}

pub(super) fn committed_serial(top: &ToplevelSurface) -> Option<Serial> {
    with_states(top.wl_surface(), |s| {
        s.data_map
            .get::<XdgToplevelSurfaceData>()
            .unwrap()
            .lock()
            .unwrap()
            .current_serial
    })
}

pub(super) fn committed_geometry(role: &mut Role, placement: &mut Placement, rect: Rect) -> Rect {
    let state = role.top.current_state();
    let modes = Modes {
        fullscreen: state.states.contains(xdg_toplevel::State::Fullscreen),
        maximized: state.states.contains(xdg_toplevel::State::Maximized),
    };
    let mut rect = placement.commit(modes, rect);
    if let Some(anchor) = &role.resize {
        if modes.floating() {
            if matches!(anchor.edges, Drag::Resize(Direction::Before, _)) {
                rect.x = (anchor.start.x + anchor.start.width as i32 - rect.width as i32).max(0);
            }
            if matches!(anchor.edges, Drag::Resize(_, Direction::Before)) {
                rect.y = (anchor.start.y + anchor.start.height as i32 - rect.height as i32).max(0);
            }
        }
        if let Some(end) = anchor.final_serial {
            let done = committed_serial(&role.top).is_some_and(|s| s.is_no_older_than(&end));
            if done {
                role.resize = None;
            }
        }
    }
    rect
}
pub(super) fn set_tile_flags(s: &mut ToplevelState, tiled: bool) {
    use xdg_toplevel::State::*;
    for edge in [TiledLeft, TiledRight, TiledTop, TiledBottom] {
        if tiled {
            s.states.set(edge);
        } else {
            s.states.unset(edge);
        }
    }
}
pub(super) fn set_mode_flags(s: &mut ToplevelState, m: Modes) {
    for (flag, on) in [
        (xdg_toplevel::State::Fullscreen, m.fullscreen),
        (xdg_toplevel::State::Maximized, m.maximized),
    ] {
        if on {
            s.states.set(flag);
        } else {
            s.states.unset(flag);
        }
    }
}
pub(super) fn edge_drag(edge: xdg_toplevel::ResizeEdge) -> Option<Drag> {
    use xdg_toplevel::ResizeEdge::*;
    use Direction::*;
    let (h, v) = match edge {
        Top => (Fixed, Before),
        Bottom => (Fixed, After),
        Left => (Before, Fixed),
        Right => (After, Fixed),
        TopLeft => (Before, Before),
        TopRight => (After, Before),
        BottomLeft => (Before, After),
        BottomRight => (After, After),
        _ => return Option::None,
    };
    Some(Drag::Resize(h, v))
}
impl AppState {
    pub(super) fn request_mode(
        &mut self,
        top: &ToplevelSurface,
        full: Option<bool>,
        max: Option<bool>,
    ) {
        let Some(id) = self.id_for(top.wl_surface()) else {
            return;
        };
        self.cancel_drag(id);
        let (state, rect) = self.windows.get(id).unwrap();
        let Some(m) = self.monitor(id) else { return };
        let work = m.work;
        let output = (m.bounds.width as i32, m.bounds.height as i32);
        let role = self.roles.get_mut(&id).unwrap();
        let slot = self.windows.slot(id).unwrap();
        let placement = self.windows.placement_mut(id).unwrap();
        let mut mode = placement.requested;
        if let Some(v) = full {
            mode.fullscreen = v;
        }
        if let Some(v) = max {
            mode.maximized = v;
        }
        placement.request(mode, rect);
        let target = if mode.floating() {
            slot.unwrap_or_else(|| placement.target(rect, output))
        } else if !mode.fullscreen {
            work
        } else {
            placement.target(rect, output)
        };
        if state == WindowState::Mapped
            || state == WindowState::Configured
            || role.initial_serial.is_some()
        {
            let target_size = if mode.floating() && slot.is_some() {
                management::layout_size(top, target)
            } else {
                (target.width as i32, target.height as i32)
            };
            top.with_pending_state(|s| {
                set_mode_flags(s, mode);
                set_tile_flags(s, mode.floating() && slot.is_some());
                s.size = Some(target_size.into());
            });
            top.send_configure();
        }
    }
    pub(super) fn client_drag(
        &mut self,
        top: ToplevelSurface,
        seat: WlSeat,
        serial: Serial,
        drag: Drag,
    ) {
        if Seat::from_resource(&seat).as_ref() != Some(&self.seat) || !self.pointer.has_grab(serial)
        {
            return;
        }
        let Some(start) = self.pointer.grab_start_data() else {
            return;
        };
        let Some((mut root, _)) = start.focus.clone() else {
            return;
        };
        while let Some(parent) = get_parent(&root) {
            root = parent;
        }
        if root != *top.wl_surface() {
            return;
        }
        if let Some(id) = self.id_for(&root) {
            self.start_drag(id, drag, start, serial);
        }
    }
    pub(super) fn modifier_drag(&mut self, id: WindowId, button: u32, serial: Serial) {
        if !self.keyboard.modifier_state().logo {
            return;
        }
        let location = self.pointer.current_location();
        let rect = self.windows.get(id).unwrap().1;
        let action = match button {
            0x110 => Drag::Move,
            0x111 => Drag::resize_at(
                rect,
                location.x - self.monitor(id).unwrap().bounds.x as f64,
                location.y - self.monitor(id).unwrap().bounds.y as f64,
            ),
            _ => return,
        };
        self.start_drag(
            id,
            action,
            GrabStartData {
                focus: self.pointer_target.clone(),
                button,
                location,
            },
            serial,
        );
    }
    fn start_drag(
        &mut self,
        id: WindowId,
        action: Drag,
        start: GrabStartData<Self>,
        serial: Serial,
    ) {
        if self.windows.slot(id).ok().flatten().is_some()
            || !self.windows.visible().any(|(v, _)| v == id)
            || self.popup_grab.is_some()
            || self.dragging.is_some()
        {
            return;
        }
        let Ok((WindowState::Mapped, rect)) = self.windows.get(id) else {
            return;
        };
        let role = self.roles.get_mut(&id).unwrap();
        if role.resize.is_some()
            || !self.windows.placement(id).unwrap().committed.floating()
            || !self.windows.placement(id).unwrap().requested.floating()
        {
            return;
        }
        self.input_token = None;
        self.dragging = Some(id);
        if action != Drag::Move {
            role.resize = Some(ResizeAnchor {
                start: rect,
                edges: action,
                final_serial: None,
            });
            role.top.with_pending_state(|s| {
                s.states.set(xdg_toplevel::State::Resizing);
                s.size = Some((rect.width as i32, rect.height as i32).into());
            });
            role.top.send_pending_configure();
        }
        self.pointer.clone().set_grab(
            self,
            WindowGrab {
                start,
                id,
                session: DragSession::begin(action, rect),
                released: false,
            },
            serial,
            Focus::Clear,
        );
    }
    pub(super) fn cancel_drag(&mut self, id: WindowId) {
        if self.dragging == Some(id) {
            let serial = SERIAL_COUNTER.next_serial();
            let time = self.pointer_time.unwrap_or(0);
            let pointer = self.pointer.clone();
            self.dragging = None; // distinguish cancellation from a physical release
            if let Some(start) = pointer.grab_start_data() {
                if self.pressed_buttons.remove(&start.button) {
                    pointer.button(
                        self,
                        &ButtonEvent {
                            button: start.button,
                            state: ButtonState::Released,
                            serial,
                            time,
                        },
                    );
                    pointer.frame(self);
                    return;
                }
            }
            pointer.unset_grab(self, serial, time);
        }
    }
    /// A synthetic release on unplug balances the seat but must not authorize
    /// a drop, commit a resize or complete a move. Devices::remove already
    /// filtered buttons still physically held on another admitted device.
    #[cfg(feature = "native")]
    pub(crate) fn lost_pointer_button(&mut self, button: u32) {
        if self
            .pointer
            .grab_start_data()
            .is_some_and(|g| g.button == button)
        {
            self.cancel_client_drag(SERIAL_COUNTER.next_serial());
            if let Some(id) = self.dragging {
                self.cancel_drag(id);
            }
            self.cancel_popup_grab();
        }
        self.input_token = None;
        self.seat_button(
            button,
            ButtonState::Released,
            self.pointer_time.unwrap_or(0),
        );
    }
    pub fn host_blur(&mut self) {
        self.cancel_client_drag(SERIAL_COUNTER.next_serial());
        self.input_token = None;
        let time = self.pointer_time.unwrap_or(0);
        // Winit need not send releases after the host loses focus. Balance Smithay's
        // pressed set and ignore subsequent unmatched host releases.
        if let Some(id) = self.dragging {
            self.cancel_drag(id);
        }
        for button in std::mem::take(&mut self.pressed_buttons) {
            self.pointer.clone().button(
                self,
                &ButtonEvent {
                    button,
                    state: ButtonState::Released,
                    serial: SERIAL_COUNTER.next_serial(),
                    time,
                },
            );
        }
        self.pointer.clone().frame(self);
        self.cancel_popup_grab();
        let keyboard = self.keyboard.clone();
        for code in keyboard.pressed_keys() {
            let hidden = self.suppressed.contains(&code);
            keyboard.input::<(), _>(
                self,
                code,
                KeyState::Released,
                SERIAL_COUNTER.next_serial(),
                self.pointer_time.unwrap_or(0),
                |_, _, _| {
                    if hidden {
                        FilterResult::Intercept(())
                    } else {
                        FilterResult::Forward
                    }
                },
            );
        }
        self.suppressed.clear();
    }
    pub fn flush_resize(&self) {
        if let Some(role) = self.dragging.and_then(|id| self.roles.get(&id)) {
            if role.resize.is_some() {
                role.top.send_pending_configure();
            }
        }
    }
}

struct WindowGrab {
    start: GrabStartData<AppState>,
    id: WindowId,
    session: DragSession,
    released: bool,
}
type Inner<'a> = PointerInnerHandle<'a, AppState>;
macro_rules! ignore_gestures {($($name:ident : $event:ty),*)=>{$(fn $name(&mut self,_:&mut AppState,_:&mut Inner<'_>,_:&$event){})*};}
impl PointerGrab<AppState> for WindowGrab {
    fn motion(
        &mut self,
        data: &mut AppState,
        handle: &mut Inner<'_>,
        _: Option<super::PointerTarget>,
        event: &MotionEvent,
    ) {
        handle.motion(data, None, event);
        let Some(role) = data.roles.get(&self.id) else {
            return;
        };
        let delta = (event.location - self.start.location).to_i32_round();
        let (min, max) = with_states(role.top.wl_surface(), |s| {
            let mut cached = s.cached_state.get::<SurfaceCachedState>();
            let s = cached.current();
            (s.min_size, s.max_size)
        });
        let Some(m) = data.monitor(self.id) else {
            return;
        };
        let area = m.work;
        let next = self
            .session
            .update_in((delta.x, delta.y), area, (min.w, min.h), (max.w, max.h));
        if self.session.kind == Drag::Move {
            data.windows.set_geometry(self.id, area.fit(next)).unwrap();
            data.reactive_popups(role.top.wl_surface());
        } else {
            role.top.with_pending_state(|s| {
                s.size = Some((next.width as i32, next.height as i32).into())
            });
        }
        data.dirty = true;
    }
    fn button(&mut self, data: &mut AppState, h: &mut Inner<'_>, e: &ButtonEvent) {
        if e.button == self.start.button && e.state == ButtonState::Released {
            self.released = data.dragging.is_some();
            h.unset_grab(self, data, e.serial, e.time, true);
        }
    }
    fn start_data(&self) -> &GrabStartData<AppState> {
        &self.start
    }
    fn unset(&mut self, data: &mut AppState) {
        data.dragging = None;
        data.pointer_target = None;
        data.dirty = true;
        let Some(role) = data.roles.get_mut(&self.id) else {
            return;
        };
        if !role.top.alive() || !matches!(data.windows.get(self.id), Ok((WindowState::Mapped, _))) {
            return;
        }
        let target = self.session.finish(self.released);
        if let Some(anchor) = &mut role.resize {
            role.top.with_pending_state(|s| {
                s.states.unset(xdg_toplevel::State::Resizing);
                s.size = Some((target.width as i32, target.height as i32).into());
            });
            anchor.final_serial = Some(role.top.send_configure());
        } else if !self.released {
            data.windows.set_geometry(self.id, target).unwrap();
        }
    }
    fn axis(&mut self, _: &mut AppState, _: &mut Inner<'_>, _: AxisFrame) {}
    fn frame(&mut self, _: &mut AppState, _: &mut Inner<'_>) {}
    fn relative_motion(
        &mut self,
        _: &mut AppState,
        _: &mut Inner<'_>,
        _: Option<super::PointerTarget>,
        _: &RelativeMotionEvent,
    ) {
    }
    ignore_gestures!(gesture_hold_begin:GestureHoldBeginEvent,gesture_hold_end:GestureHoldEndEvent,gesture_swipe_begin:GestureSwipeBeginEvent,gesture_swipe_update:GestureSwipeUpdateEvent,gesture_swipe_end:GestureSwipeEndEvent,gesture_pinch_begin:GesturePinchBeginEvent,gesture_pinch_update:GesturePinchUpdateEvent,gesture_pinch_end:GesturePinchEndEvent);
}
