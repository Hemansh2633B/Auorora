mod interaction;
mod management;
mod popup;
use aurora_core::bindings::{Action, Table};
use aurora_core::floating::{Direction, Drag, DragSession, Modes, Placement};
use std::collections::{HashMap, HashSet};
use std::sync::{atomic::AtomicBool, Arc};
use std::time::Instant;

use aurora_core::{
    config::Config,
    desktop::{Rect, WindowId, WindowManager, WindowState},
};
use smithay::reexports::wayland_protocols::xdg::shell::server::xdg_toplevel;
use smithay::{
    backend::{
        input::{
            AbsolutePositionEvent, Axis, AxisSource, ButtonState, Event, InputEvent, KeyState,
            KeyboardKeyEvent, PointerAxisEvent, PointerButtonEvent,
        },
        renderer::utils::{on_commit_buffer_handler, with_renderer_surface_state},
    },
    delegate_compositor, delegate_output, delegate_seat, delegate_shm, delegate_xdg_shell,
    desktop::{
        utils::{bbox_from_surface_tree, under_from_surface_tree},
        PopupGrab, PopupKind, PopupManager, WindowSurfaceType,
    },
    input::{
        keyboard::{FilterResult, KeyboardHandle, Keycode},
        pointer::{AxisFrame, ButtonEvent, CursorImageStatus, MotionEvent, PointerHandle},
        Seat, SeatHandler, SeatState,
    },
    output::{Mode, Output, PhysicalProperties, Subpixel},
    reexports::wayland_server::{
        backend::{ClientData, ClientId, DisconnectReason},
        protocol::{wl_buffer, wl_output::WlOutput, wl_seat::WlSeat, wl_surface::WlSurface},
        Client, DisplayHandle, Resource,
    },
    utils::{Logical, Point, Rectangle, Serial, Transform, SERIAL_COUNTER},
    wayland::{
        buffer::BufferHandler,
        compositor::{with_states, CompositorClientState, CompositorHandler, CompositorState},
        output::{OutputHandler, OutputManagerState},
        shell::xdg::{
            Configure, PopupSurface, PositionerState, SurfaceCachedState, ToplevelSurface,
            XdgShellHandler, XdgShellState,
        },
        shm::{ShmHandler, ShmState},
    },
};
use tracing::{info, warn};

/// Per-client compositor bookkeeping required by Smithay's compositor protocol handler.
#[derive(Default)]
pub struct ClientState {
    compositor: CompositorClientState,
}

impl ClientData for ClientState {
    fn initialized(&self, client_id: ClientId) {
        info!(?client_id, "Wayland client connected");
    }

    fn disconnected(&self, client_id: ClientId, reason: DisconnectReason) {
        info!(?client_id, ?reason, "Wayland client disconnected");
    }
}

// The role is the adapter for a root wl_surface. No protocol resource enters the policy model.
struct Role {
    top: ToplevelSurface,
    initial_serial: Option<Serial>,
    layout_serial: Option<Serial>,
    layout_goal: Option<Rect>,
    resize: Option<interaction::ResizeAnchor>,
}

type PointerTarget = (WlSurface, Point<f64, Logical>);

/// State shared by Smithay protocol handlers and the calloop dispatch loop.
pub struct AppState {
    pub display_handle: DisplayHandle,
    pub compositor_state: CompositorState,
    pub xdg_shell_state: XdgShellState,
    pub shm_state: ShmState,
    pub output_manager_state: OutputManagerState,
    pub seat_state: SeatState<Self>,
    pub seat: Seat<Self>,
    popups: PopupManager,
    popup_grab: Option<(PopupGrab<Self>, Instant)>,
    input_token: Option<(Serial, WlSurface, Instant)>,
    dragging: Option<WindowId>,
    pub keyboard: KeyboardHandle<Self>,
    pub pointer: PointerHandle<Self>,
    pub output: Output,
    windows: WindowManager,
    roles: HashMap<WindowId, Role>,
    pressed_buttons: HashSet<u32>,
    mapped_popups: Vec<WlSurface>,
    host_focused: bool,
    pointer_time: Option<u32>,
    pointer_target: Option<PointerTarget>,
    suppressed: HashSet<Keycode>,
    bindings: Table,
    layout_dirty: bool,
    pub config: Config,
    pub running: Arc<AtomicBool>,
    pub dirty: bool,
}

impl AppState {
    /// Initialize the protocol globals and a single nested output/seat.
    pub fn new(
        display_handle: DisplayHandle,
        config: Config,
        output_size: (i32, i32),
        running: Arc<AtomicBool>,
    ) -> Self {
        let compositor_state = CompositorState::new::<Self>(&display_handle);
        let xdg_shell_state = XdgShellState::new_with_capabilities::<Self>(
            &display_handle,
            [
                xdg_toplevel::WmCapabilities::Maximize,
                xdg_toplevel::WmCapabilities::Fullscreen,
            ],
        );
        let shm_state = ShmState::new::<Self>(&display_handle, vec![]);
        let output_manager_state = OutputManagerState::new();

        let output = Output::new(
            "aurora-0".to_owned(),
            PhysicalProperties {
                size: (0, 0).into(),
                subpixel: Subpixel::Unknown,
                make: "Aurora".into(),
                model: "Nested output".into(),
            },
        );
        let mode = Mode {
            size: output_size.into(),
            refresh: 60_000,
        };
        output.create_global::<Self>(&display_handle);
        output.change_current_state(
            Some(mode),
            Some(Transform::Normal),
            None,
            Some((0, 0).into()),
        );
        output.set_preferred(mode);

        let mut seat_state = SeatState::new();
        let mut seat = seat_state.new_wl_seat(&display_handle, "aurora-seat0");
        let keyboard = seat
            .add_keyboard(Default::default(), 200, 25)
            .expect("Smithay failed to initialize the virtual keyboard");
        let pointer = seat.add_pointer();

        Self {
            display_handle,
            compositor_state,
            xdg_shell_state,
            shm_state,
            output_manager_state,
            seat_state,
            seat,
            popups: PopupManager::default(),
            popup_grab: None,
            input_token: None,
            dragging: None,
            keyboard,
            pointer,
            output,
            windows: WindowManager::with_settings(config.max_windows, config.window_management),
            roles: HashMap::new(),
            pressed_buttons: HashSet::new(),
            mapped_popups: Vec::new(),
            host_focused: true,
            pointer_time: None,
            pointer_target: None,
            suppressed: Default::default(),
            bindings: config.keybindings.compile().expect("validated bindings"),
            layout_dirty: true,
            config,
            running,
            dirty: true,
        }
    }

    /// Dispatch an input event from Smithay's nested Winit backend.
    pub fn handle_input(
        &mut self,
        event: InputEvent<smithay::backend::winit::WinitInput>,
        size: (i32, i32),
    ) {
        if !self.host_focused {
            return;
        }
        match event {
            InputEvent::Keyboard { event } => {
                let keyboard = self.keyboard.clone();
                let keycode = event.key_code();
                let key_state = event.state();
                if key_state == KeyState::Released && !keyboard.pressed_keys().contains(&keycode) {
                    return;
                }
                let serial = SERIAL_COUNTER.next_serial();
                let pressed = key_state == KeyState::Pressed;
                let action = keyboard.input(
                    self,
                    keycode,
                    key_state,
                    serial,
                    event.time_msec(),
                    |state, mods, key| {
                        if state.suppressed.contains(&keycode) {
                            if !pressed {
                                state.suppressed.remove(&keycode);
                            }
                            return FilterResult::Intercept(None);
                        }
                        if pressed {
                            let mask = u8::from(mods.logo)
                                | u8::from(mods.shift) << 1
                                | u8::from(mods.alt) << 2
                                | u8::from(mods.ctrl) << 3;
                            if let Some(action) = key
                                .raw_latin_sym_or_raw_current_sym()
                                .and_then(|sym| state.bindings.get(&(mask, sym.raw())))
                                .copied()
                            {
                                if action != Action::Cancel
                                    || state.dragging.is_some()
                                    || state.popup_grab.is_some()
                                {
                                    state.suppressed.insert(keycode);
                                    return FilterResult::Intercept(Some(action));
                                }
                            }
                        }
                        FilterResult::Forward
                    },
                );
                if let Some(Some(act)) = action {
                    self.shortcut(act, serial);
                } else if pressed && action.is_none() {
                    self.input_token = keyboard
                        .current_focus()
                        .map(|s| (serial, s, Instant::now()));
                }
            }
            InputEvent::PointerMotionAbsolute { event } => {
                let location = event.position_transformed(size.into());
                self.pointer_time = Some(event.time_msec());
                self.motion(location, SERIAL_COUNTER.next_serial(), event.time_msec());
            }
            InputEvent::PointerButton { event } => {
                if event.state() == ButtonState::Pressed && self.outside_popup_chain() {
                    self.cancel_popup_grab();
                    return; // consume the dismissing click and its unmatched release
                }
                if event.state() == ButtonState::Pressed {
                    self.pressed_buttons.insert(event.button_code());
                } else if !self.pressed_buttons.remove(&event.button_code()) {
                    return;
                }
                let serial = SERIAL_COUNTER.next_serial();
                let pointer = self.pointer.clone();
                if event.state() == ButtonState::Pressed && !pointer.is_grabbed() {
                    if let Some((id, _)) = self.hit_test(pointer.current_location()) {
                        let previous = self.windows.focused();
                        self.windows.focus(id).expect("hit test yields mapped IDs");
                        self.sync_focus(previous, serial);
                        self.modifier_drag(id, event.button_code(), serial);
                    }
                }
                if event.state() == ButtonState::Pressed && self.dragging.is_none() {
                    self.input_token = pointer.current_focus().map(|s| (serial, s, Instant::now()));
                }
                self.dirty |= self.popup_grab.is_some();
                pointer.button(
                    self,
                    &ButtonEvent {
                        button: event.button_code(),
                        state: event.state(),
                        serial,
                        time: event.time_msec(),
                    },
                );
                pointer.frame(self);
            }
            InputEvent::PointerAxis { event } => {
                let mut frame = AxisFrame::new(event.time_msec()).source(event.source());
                for axis in [Axis::Horizontal, Axis::Vertical] {
                    let discrete = event.amount_v120(axis);
                    let amount = event.amount(axis).or_else(|| discrete.map(|v| v / 8.0));
                    if let Some(value) = amount {
                        if value != 0.0 {
                            frame = frame.value(axis, value);
                            if let Some(v) = discrete {
                                frame = frame.v120(axis, v as i32);
                            }
                        } else if event.source() == AxisSource::Finger {
                            frame = frame.stop(axis);
                        }
                    }
                }
                let pointer = self.pointer.clone();
                pointer.axis(self, frame);
                pointer.frame(self);
            }
            _ => {}
        }
    }

    /// Front-to-back order is shared by rendering and hit testing. Rect is in output coordinates.
    pub fn scene(&self) -> impl Iterator<Item = (WindowId, WlSurface, Point<i32, Logical>)> + '_ {
        self.windows
            .visible()
            .filter_map(|(id, rect)| {
                let top = &self.roles.get(&id)?.top;
                top.alive()
                    .then_some((id, top.wl_surface(), Point::from((rect.x, rect.y))))
            })
            .flat_map(|(id, root, loc)| {
                let root_origin = loc - surface_geometry(root).loc;
                // PopupManager supplies transitive parent-relative offsets. Later mapped
                // siblings go in front, without crossing their toplevel's stack slot.
                let mut children: Vec<_> = PopupManager::popups_for_surface(root)
                    .filter_map(|(p, offset)| {
                        let z = self
                            .mapped_popups
                            .iter()
                            .position(|s| s == p.wl_surface())?;
                        Some((z, p, offset))
                    })
                    .collect();
                children.sort_unstable_by_key(|(z, _, _)| std::cmp::Reverse(*z));
                children
                    .into_iter()
                    .map(move |(_, p, offset)| {
                        (
                            id,
                            p.wl_surface().clone(),
                            loc + offset - surface_geometry(p.wl_surface()).loc,
                        )
                    })
                    .chain(std::iter::once((id, root.clone(), root_origin)))
            })
    }

    pub fn output_size(&self) -> (i32, i32) {
        let size = self.output.current_mode().unwrap().size;
        (size.w, size.h)
    }
    fn hit_test(&self, location: Point<f64, Logical>) -> Option<(WindowId, PointerTarget)> {
        self.scene().find_map(|(id, surface, origin)| {
            if let Some(r) = self.clip(id, &surface) {
                if location.x < r.x as f64
                    || location.y < r.y as f64
                    || location.x >= r.x as f64 + r.width as f64
                    || location.y >= r.y as f64 + r.height as f64
                {
                    return None;
                }
            }
            under_from_surface_tree(&surface, location, origin, WindowSurfaceType::ALL)
                .map(|(surface, origin)| (id, (surface, origin.to_f64())))
        })
    }

    fn motion(&mut self, location: Point<f64, Logical>, serial: Serial, time: u32) {
        let focus = self.hit_test(location).map(|(_, target)| target);
        self.pointer_target.clone_from(&focus);
        let pointer = self.pointer.clone();
        pointer.motion(
            self,
            focus,
            &MotionEvent {
                location,
                serial,
                time,
            },
        );
        pointer.frame(self);
    }

    pub fn refresh_pointer(&mut self) {
        if !self.host_focused {
            return;
        }
        if let Some(time) = self.pointer_time {
            let location = self.pointer.current_location();
            let hit = self.hit_test(location).map(|(_, target)| target);
            if hit == self.pointer_target
                && (self.pointer.is_grabbed()
                    || self.pointer.current_focus() == hit.map(|(s, _)| s))
            {
                return;
            }
            self.motion(location, SERIAL_COUNTER.next_serial(), time);
        }
    }

    fn id_for(&self, surface: &WlSurface) -> Option<WindowId> {
        self.roles
            .iter()
            .find_map(|(id, role)| (role.top.wl_surface() == surface).then_some(*id))
    }

    fn sync_focus(&mut self, previous: Option<WindowId>, serial: Serial) {
        let current = self.windows.focused();
        if previous != current {
            self.layout_dirty = true;
            self.cancel_popup_grab();
            self.input_token = None;
        }
        self.prepare_layout();
        if previous == current {
            return;
        }
        for (id, active) in [(previous, false), (current, self.host_focused)] {
            if let Some(id) = id {
                self.activate(id, active);
            }
        }
        let target = current
            .filter(|_| self.host_focused)
            .and_then(|id| self.roles.get(&id))
            .filter(|role| role.top.alive())
            .map(|role| role.top.wl_surface().clone());
        self.keyboard.clone().set_focus(self, target, serial);
        self.dirty = true;
    }

    fn activate(&self, id: WindowId, active: bool) {
        // Never configure a role which has already unmapped or been destroyed.
        if !matches!(self.windows.get(id), Ok((WindowState::Mapped, _))) {
            return;
        }
        let top = &self.roles[&id].top;
        if !top.alive() {
            return;
        }
        top.with_pending_state(|state| {
            // Activation alone is not a request to resize back to the initial suggestion.
            if !state.states.contains(xdg_toplevel::State::Resizing)
                && self.windows.placement(id).unwrap().requested.floating()
                && self.windows.placement(id).unwrap().committed.floating()
                && self.roles[&id].resize.is_none()
                && self.windows.slot(id).unwrap().is_none()
                && self.roles[&id].layout_serial.is_none()
                && self.roles[&id].layout_goal.is_none()
            {
                state.size = None;
            }
            if active {
                state.states.set(xdg_toplevel::State::Activated);
            } else {
                state.states.unset(xdg_toplevel::State::Activated);
            }
        });
        // A pending active layout goal will carry activation in the same configure.
        if self.roles[&id].layout_goal.is_none()
            || self.windows.owner(id).unwrap() != self.windows.active()
            || !self.windows.placement(id).unwrap().requested.floating()
        {
            top.send_pending_configure();
        }
    }
    pub fn host_focus(&mut self, focused: bool) {
        if self.host_focused == focused {
            return;
        }
        self.host_focused = focused;
        if !focused {
            self.host_blur();
        }
        let current = self.windows.focused();
        if let Some(id) = current {
            self.activate(id, focused);
        }
        let focus = current
            .filter(|_| focused)
            .and_then(|id| self.roles.get(&id))
            .map(|r| r.top.wl_surface().clone());
        let serial = SERIAL_COUNTER.next_serial();
        self.keyboard.clone().set_focus(self, focus, serial);
        if !focused {
            let pointer = self.pointer.clone();
            let event = MotionEvent {
                location: pointer.current_location(),
                serial,
                time: self.pointer_time.unwrap_or(0),
            };
            pointer.motion(self, None, &event);
            pointer.frame(self);
            self.pointer_target = None;
        }
        self.dirty = true;
    }
    fn remove_root(&mut self, surface: &WlSurface) {
        if let Some(id) = self.id_for(surface) {
            let previous = self.windows.focused();
            let visible = self.windows.visible().any(|(other, _)| other == id);
            self.dismiss_descendants(surface);
            self.cancel_drag(id);
            self.layout_dirty |= self.windows.owner(id).unwrap() == self.windows.active();
            self.windows.close(id).expect("registered window");
            self.roles.remove(&id);
            if surface.is_alive() {
                self.output.leave(surface);
            }
            self.sync_focus(previous, SERIAL_COUNTER.next_serial());
            self.dirty |= visible;
        }
    }

    /// Track output resizes from the host window.
    pub fn resize_output(&mut self, size: (i32, i32)) {
        if size.0 <= 0 || size.1 <= 0 {
            return;
        }
        if let Some(id) = self.dragging {
            self.cancel_drag(id);
        }
        let mode = Mode {
            size: size.into(),
            refresh: 60_000,
        };
        self.output
            .change_current_state(Some(mode), None, None, None);
        self.layout_dirty = true;
        self.output.set_preferred(mode);
        self.windows
            .constrain_origins((size.0 as u32, size.1 as u32));
        for (id, role) in &self.roles {
            if !self.windows.placement(*id).unwrap().requested.floating()
                && self
                    .windows
                    .get(*id)
                    .is_ok_and(|(s, _)| s == WindowState::Mapped)
            {
                role.top.with_pending_state(|s| s.size = Some(size.into()));
                role.top.send_pending_configure();
            }
            self.reactive_popups(role.top.wl_surface());
        }
        self.dirty = true;
    }

    /// Remove protocol objects that were destroyed by clients.
    pub fn cleanup_surfaces(&mut self) {
        self.output.cleanup();
        self.popup_maintenance();
    }
}

impl BufferHandler for AppState {
    fn buffer_destroyed(&mut self, _buffer: &wl_buffer::WlBuffer) {}
}

impl CompositorHandler for AppState {
    fn compositor_state(&mut self) -> &mut CompositorState {
        &mut self.compositor_state
    }

    fn client_compositor_state<'a>(&self, client: &'a Client) -> &'a CompositorClientState {
        &client
            .get_data::<ClientState>()
            .expect("Aurora clients are inserted with ClientState")
            .compositor
    }

    fn commit(&mut self, surface: &WlSurface) {
        on_commit_buffer_handler::<Self>(surface);
        // Hidden content still participates in protocol/lifecycle, not output damage.
        let mut root = surface.clone();
        while let Some(parent) = smithay::wayland::compositor::get_parent(&root) {
            root = parent;
        }
        if let Some(p) = self.popups.find_popup(&root) {
            if let Ok(s) = smithay::desktop::find_popup_root_surface(&p) {
                root = s;
            }
        }
        self.dirty |= self.id_for(&root).is_some_and(|id| {
            self.windows.owner(id).ok() == Some(self.windows.active())
                && (self.windows.get(id).unwrap().0 != WindowState::Mapped
                    || self.windows.visible().any(|(v, _)| v == id))
        });
        let Some(id) = self.id_for(surface) else {
            self.popup_commit(surface);
            return;
        };
        let previous = self.windows.focused();
        let (state, mut rect) = self.windows.get(id).expect("registered window");
        let output = self.output_size();
        let role = self.roles.get_mut(&id).unwrap();
        let size = with_renderer_surface_state(surface, |s| s.surface_size()).flatten();
        match (size, state) {
            (Some(_), WindowState::Configured | WindowState::Mapped) => {
                let size = surface_geometry(surface).size;
                rect.width = size.w as u32;
                rect.height = size.h as u32;
                rect = interaction::committed_geometry(
                    role,
                    self.windows.placement_mut(id).unwrap(),
                    rect,
                );
                if self.windows.placement(id).unwrap().committed.floating() {
                    if let Some(slot) = self.windows.slot(id).unwrap() {
                        rect.x = slot.x;
                        rect.y = slot.y;
                    }
                }
                if role.layout_serial.is_some_and(|s| {
                    interaction::committed_serial(&role.top).is_some_and(|v| v.is_no_older_than(&s))
                }) {
                    role.layout_serial = None;
                }
                if role.layout_serial.is_none() && role.layout_goal.is_none() {
                    self.windows.finish_restore(id).unwrap();
                    let placement = self.windows.placement(id).unwrap();
                    if placement.committed.floating() && placement.requested.floating() {
                        if let Some(slot) = self.windows.slot(id).unwrap() {
                            let desired = management::layout_size(&role.top, slot);
                            if role.top.current_state().size != Some(desired.into()) {
                                role.layout_goal = Some(slot);
                            }
                        }
                    }
                }
                self.windows.set_geometry(id, rect).unwrap();
                if state != WindowState::Mapped {
                    self.layout_dirty = true;
                    self.windows.map(id).unwrap();
                    self.output.enter(surface);
                }
            }
            (None, WindowState::Mapped) => {
                role.resize = None;
                role.layout_goal = None;
                role.layout_serial = None;
                self.layout_dirty = true;
                self.windows.unmap(id).unwrap();
                role.initial_serial = None;
                self.output.leave(surface);
                self.dismiss_descendants(surface);
                self.cancel_drag(id);
            }
            (None, WindowState::Created | WindowState::Unmapped)
                if role.initial_serial.is_none() =>
            {
                // Initial configure follows the empty commit, not get_toplevel. Repeat after unmap.
                let placement = self.windows.placement(id).unwrap();
                let target = placement.target(rect, output);
                role.top.with_pending_state(|s| {
                    interaction::set_mode_flags(s, placement.requested);
                    s.size = Some((target.width as i32, target.height as i32).into());
                    s.states.unset(xdg_toplevel::State::Activated);
                });
                role.initial_serial = Some(role.top.send_configure());
            }
            (Some(_), _) => {
                role.top.ensure_configured();
                return;
            }
            _ => return,
        }
        self.reactive_popups(surface);
        self.sync_focus(previous, SERIAL_COUNTER.next_serial());
    }

    fn destroyed(&mut self, surface: &WlSurface) {
        self.mapped_popups.retain(|s| s != surface);
        self.remove_root(surface);
    }
}

impl ShmHandler for AppState {
    fn shm_state(&self) -> &ShmState {
        &self.shm_state
    }
}

impl XdgShellHandler for AppState {
    fn xdg_shell_state(&mut self) -> &mut XdgShellState {
        &mut self.xdg_shell_state
    }

    fn new_toplevel(&mut self, surface: ToplevelSurface) {
        let size = self
            .output
            .current_mode()
            .expect("nested output has a mode")
            .size;
        let rect = Rect::floating(
            self.roles.len(),
            (self.config.window_width, self.config.window_height),
            (size.w as u32, size.h as u32),
        );
        match self.windows.create(rect) {
            Ok(id) => {
                self.roles.insert(
                    id,
                    Role {
                        top: surface,
                        initial_serial: None,
                        layout_serial: None,
                        layout_goal: None,
                        resize: None,
                    },
                );
            }
            Err(_) => {
                warn!("Window limit reached");
                surface.send_close();
            }
        }
    }

    fn ack_configure(&mut self, surface: WlSurface, configure: Configure) {
        if let (Some(id), Configure::Toplevel(ack)) = (self.id_for(&surface), configure) {
            let role = self.roles.get_mut(&id).unwrap();
            if role
                .initial_serial
                .is_some_and(|initial| ack.serial.is_no_older_than(&initial))
            {
                self.windows
                    .configure(id)
                    .expect("initial configure acknowledgment");
                role.initial_serial = None;
            }
        }
    }

    fn toplevel_destroyed(&mut self, surface: ToplevelSurface) {
        self.remove_root(surface.wl_surface());
    }

    fn maximize_request(&mut self, top: ToplevelSurface) {
        self.request_mode(&top, None, Some(true));
    }
    fn unmaximize_request(&mut self, top: ToplevelSurface) {
        self.request_mode(&top, None, Some(false));
    }
    fn fullscreen_request(&mut self, top: ToplevelSurface, _: Option<WlOutput>) {
        self.request_mode(&top, Some(true), None);
    }
    fn unfullscreen_request(&mut self, top: ToplevelSurface) {
        self.request_mode(&top, Some(false), None);
    }
    fn move_request(&mut self, top: ToplevelSurface, seat: WlSeat, serial: Serial) {
        self.client_drag(top, seat, serial, Drag::Move);
    }
    fn resize_request(
        &mut self,
        top: ToplevelSurface,
        seat: WlSeat,
        serial: Serial,
        edge: xdg_toplevel::ResizeEdge,
    ) {
        if let Some(drag) = interaction::edge_drag(edge) {
            self.client_drag(top, seat, serial, drag);
        }
    }
    fn new_popup(&mut self, surface: PopupSurface, positioner: PositionerState) {
        self.track_popup(surface, positioner);
    }
    fn grab(&mut self, surface: PopupSurface, seat: WlSeat, serial: Serial) {
        self.request_popup_grab(surface, seat, serial);
    }
    fn reposition_request(
        &mut self,
        surface: PopupSurface,
        positioner: PositionerState,
        token: u32,
    ) {
        self.reposition(surface, positioner, token);
    }
    fn popup_destroyed(&mut self, p: PopupSurface) {
        self.remove_popup(p);
    }
}

impl SeatHandler for AppState {
    type KeyboardFocus = WlSurface;
    type PointerFocus = WlSurface;
    type TouchFocus = WlSurface;

    fn seat_state(&mut self) -> &mut SeatState<Self> {
        &mut self.seat_state
    }

    fn focus_changed(&mut self, _seat: &Seat<Self>, _focused: Option<&WlSurface>) {}

    fn cursor_image(&mut self, _seat: &Seat<Self>, _image: CursorImageStatus) {}
}

impl OutputHandler for AppState {}

impl AsMut<OutputManagerState> for AppState {
    fn as_mut(&mut self) -> &mut OutputManagerState {
        &mut self.output_manager_state
    }
}

delegate_compositor!(AppState);
delegate_shm!(AppState);
delegate_xdg_shell!(AppState);
delegate_seat!(AppState);
delegate_output!(AppState);

fn mapped(s: &WlSurface) -> bool {
    with_renderer_surface_state(s, |r| r.buffer().is_some()).unwrap_or(false)
}
fn surface_geometry(s: &WlSurface) -> Rectangle<i32, Logical> {
    let bbox = bbox_from_surface_tree(s, (0, 0));
    with_states(s, |d| {
        d.cached_state
            .get::<SurfaceCachedState>()
            .current()
            .geometry
            .and_then(|g| g.intersection(bbox))
    })
    .unwrap_or(bbox)
}
