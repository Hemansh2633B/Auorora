use std::collections::HashMap;
use std::sync::{atomic::AtomicBool, Arc};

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
    desktop::{utils::under_from_surface_tree, WindowSurfaceType},
    input::{
        keyboard::{keysyms, FilterResult, KeyboardHandle, Keycode},
        pointer::{AxisFrame, ButtonEvent, CursorImageStatus, MotionEvent, PointerHandle},
        Seat, SeatHandler, SeatState,
    },
    output::{Mode, Output, PhysicalProperties, Subpixel},
    reexports::wayland_server::{
        backend::{ClientData, ClientId, DisconnectReason},
        protocol::{wl_buffer, wl_surface::WlSurface},
        Client, DisplayHandle, Resource,
    },
    utils::{Logical, Point, Serial, Transform, SERIAL_COUNTER},
    wayland::{
        buffer::BufferHandler,
        compositor::{CompositorClientState, CompositorHandler, CompositorState},
        output::{OutputHandler, OutputManagerState},
        shell::xdg::{
            Configure, PopupSurface, PositionerState, ToplevelSurface, XdgShellHandler,
            XdgShellState,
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
    pub _seat: Seat<Self>,
    pub keyboard: KeyboardHandle<Self>,
    pub pointer: PointerHandle<Self>,
    pub output: Output,
    windows: WindowManager,
    roles: HashMap<WindowId, Role>,
    pointer_time: Option<u32>,
    pointer_target: Option<PointerTarget>,
    suppressed_close_key: Option<Keycode>,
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
        let xdg_shell_state = XdgShellState::new_with_capabilities::<Self>(&display_handle, []);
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
            _seat: seat,
            keyboard,
            pointer,
            output,
            windows: WindowManager::new(config.max_windows),
            roles: HashMap::new(),
            pointer_time: None,
            pointer_target: None,
            suppressed_close_key: None,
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
        match event {
            InputEvent::Keyboard { event } => {
                let keyboard = self.keyboard.clone();
                let keycode = event.key_code();
                let key_state = event.state();
                let was_suppressed = self.suppressed_close_key == Some(keycode);
                let mut close_focused = false;
                keyboard.input::<(), _>(
                    self,
                    keycode,
                    key_state,
                    SERIAL_COUNTER.next_serial(),
                    event.time_msec(),
                    |_, modifiers, key| {
                        if modifiers.ctrl
                            && key.modified_sym().raw() == keysyms::KEY_q
                            && key_state == KeyState::Pressed
                        {
                            close_focused = true;
                            FilterResult::Intercept(())
                        } else if was_suppressed {
                            FilterResult::Intercept(())
                        } else {
                            FilterResult::Forward
                        }
                    },
                );
                if close_focused {
                    self.suppressed_close_key = Some(keycode);
                } else if was_suppressed && key_state == KeyState::Released {
                    self.suppressed_close_key = None;
                }
                if close_focused {
                    if let Some(role) = self.windows.focused().and_then(|id| self.roles.get(&id)) {
                        role.top.send_close();
                    }
                }
            }
            InputEvent::PointerMotionAbsolute { event } => {
                let location = event.position_transformed(size.into());
                self.pointer_time = Some(event.time_msec());
                self.motion(location, SERIAL_COUNTER.next_serial(), event.time_msec());
            }
            InputEvent::PointerButton { event } => {
                let serial = SERIAL_COUNTER.next_serial();
                let pointer = self.pointer.clone();
                if event.state() == ButtonState::Pressed && !pointer.is_grabbed() {
                    if let Some((id, _)) = self.hit_test(pointer.current_location()) {
                        let previous = self.windows.focused();
                        self.windows.focus(id).expect("hit test yields mapped IDs");
                        self.sync_focus(previous, serial);
                    }
                }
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
    pub fn scene(&self) -> impl Iterator<Item = (WindowId, &ToplevelSurface, Rect)> {
        self.windows.visible().filter_map(|(id, rect)| {
            let top = &self.roles.get(&id)?.top;
            top.alive().then_some((id, top, rect))
        })
    }

    fn hit_test(&self, location: Point<f64, Logical>) -> Option<(WindowId, PointerTarget)> {
        self.scene().find_map(|(id, top, rect)| {
            under_from_surface_tree(
                top.wl_surface(),
                location,
                (rect.x, rect.y),
                WindowSurfaceType::ALL,
            )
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
        if let Some(time) = self.pointer_time {
            let location = self.pointer.current_location();
            if self.hit_test(location).map(|(_, target)| target) == self.pointer_target {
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
        if previous == current {
            return;
        }
        for (id, active) in [(previous, false), (current, true)] {
            let Some(id) = id else {
                continue;
            };
            // Never configure a role which has already unmapped or been destroyed.
            if !matches!(self.windows.get(id), Ok((WindowState::Mapped, _))) {
                continue;
            }
            let top = &self.roles[&id].top;
            if !top.alive() {
                continue;
            }
            top.with_pending_state(|state| {
                // Activation alone is not a request to resize back to the initial suggestion.
                state.size = None;
                if active {
                    state.states.set(xdg_toplevel::State::Activated);
                } else {
                    state.states.unset(xdg_toplevel::State::Activated);
                }
            });
            top.send_pending_configure();
        }
        let target = current
            .and_then(|id| self.roles.get(&id))
            .filter(|role| role.top.alive())
            .map(|role| role.top.wl_surface().clone());
        self.keyboard.clone().set_focus(self, target, serial);
        self.dirty = true;
    }

    fn decline_mode_change(&self, top: &ToplevelSurface) {
        if let Some(id) = self.id_for(top.wl_surface()) {
            if matches!(
                self.windows.get(id),
                Ok((WindowState::Configured | WindowState::Mapped, _))
            ) {
                top.send_configure();
            }
        }
    }

    fn remove_root(&mut self, surface: &WlSurface) {
        if let Some(id) = self.id_for(surface) {
            let previous = self.windows.focused();
            self.windows.close(id).expect("registered window");
            self.roles.remove(&id);
            if surface.is_alive() {
                self.output.leave(surface);
            }
            self.sync_focus(previous, SERIAL_COUNTER.next_serial());
            self.dirty = true;
        }
    }

    /// Track output resizes from the host window.
    pub fn resize_output(&mut self, size: (i32, i32)) {
        if size.0 <= 0 || size.1 <= 0 {
            return;
        }
        let mode = Mode {
            size: size.into(),
            refresh: 60_000,
        };
        self.output
            .change_current_state(Some(mode), None, None, None);
        self.output.set_preferred(mode);
        self.windows
            .constrain_origins((size.0 as u32, size.1 as u32));
        self.dirty = true;
    }

    /// Remove protocol objects that were destroyed by clients.
    pub fn cleanup_surfaces(&mut self) {
        self.output.cleanup();
    }
}

impl BufferHandler for AppState {
    fn buffer_destroyed(&mut self, _buffer: &wl_buffer::WlBuffer) {
        self.dirty = true;
    }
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
        self.dirty = true;
        let Some(id) = self.id_for(surface) else {
            return;
        };
        let previous = self.windows.focused();
        let (state, mut rect) = self.windows.get(id).expect("registered window");
        let role = self.roles.get_mut(&id).unwrap();
        let size = with_renderer_surface_state(surface, |s| s.surface_size()).flatten();
        match (size, state) {
            (Some(size), WindowState::Configured | WindowState::Mapped) => {
                rect.width = size.w as u32;
                rect.height = size.h as u32;
                self.windows.set_geometry(id, rect).unwrap();
                if state != WindowState::Mapped {
                    self.windows.map(id).unwrap();
                    self.output.enter(surface);
                }
            }
            (None, WindowState::Mapped) => {
                self.windows.unmap(id).unwrap();
                role.initial_serial = None;
                self.output.leave(surface);
            }
            (None, WindowState::Created | WindowState::Unmapped)
                if role.initial_serial.is_none() =>
            {
                // Initial configure follows the empty commit, not get_toplevel. Repeat after unmap.
                role.top.with_pending_state(|s| {
                    s.size = Some((rect.width as i32, rect.height as i32).into());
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
        self.sync_focus(previous, SERIAL_COUNTER.next_serial());
    }

    fn destroyed(&mut self, surface: &WlSurface) {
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

    // Refuse unsupported modes with an unchanged configure. Before the initial empty
    // commit, that response must be folded into the initial configure, not sent early.
    fn maximize_request(&mut self, top: ToplevelSurface) {
        self.decline_mode_change(&top);
    }

    fn fullscreen_request(
        &mut self,
        top: ToplevelSurface,
        _: Option<smithay::reexports::wayland_server::protocol::wl_output::WlOutput>,
    ) {
        self.decline_mode_change(&top);
    }

    fn new_popup(&mut self, _surface: PopupSurface, _positioner: PositionerState) {
        warn!("xdg popups are not rendered by this prototype yet");
    }

    fn grab(
        &mut self,
        _surface: PopupSurface,
        _seat: smithay::reexports::wayland_server::protocol::wl_seat::WlSeat,
        _serial: Serial,
    ) {
    }

    fn reposition_request(
        &mut self,
        _surface: PopupSurface,
        _positioner: PositionerState,
        _token: u32,
    ) {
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
