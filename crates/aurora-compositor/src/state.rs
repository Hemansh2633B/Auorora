use std::sync::{
    atomic::{AtomicBool, Ordering},
    Arc,
};

use aurora_core::{config::Config, desktop::Rect};
use smithay::reexports::wayland_protocols::xdg::shell::server::xdg_toplevel;
use smithay::{
    backend::input::{
        AbsolutePositionEvent, Event, InputEvent, KeyState, KeyboardKeyEvent, PointerButtonEvent,
    },
    delegate_compositor, delegate_output, delegate_seat, delegate_shm, delegate_xdg_shell,
    input::{
        keyboard::{keysyms, FilterResult, KeyboardHandle, Keycode},
        pointer::{ButtonEvent, CursorImageStatus, MotionEvent, PointerHandle},
        Seat, SeatHandler, SeatState,
    },
    output::{Mode, Output, PhysicalProperties, Subpixel},
    reexports::wayland_server::{
        backend::{ClientData, ClientId, DisconnectReason},
        protocol::{wl_buffer, wl_pointer, wl_surface::WlSurface},
        Client, DisplayHandle,
    },
    utils::{Serial, Transform},
    wayland::{
        buffer::BufferHandler,
        compositor::{
            on_commit_buffer_handler, CompositorClientState, CompositorHandler, CompositorState,
        },
        output::{OutputHandler, OutputManagerState},
        shell::xdg::{
            PopupSurface, PositionerState, ToplevelSurface, XdgShellHandler, XdgShellState,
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
    pub focused_surface: Option<WlSurface>,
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
        let xdg_shell_state = XdgShellState::new::<Self>(&display_handle);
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
        let seat = seat_state.new_wl_seat(&display_handle, "aurora-seat0");
        let keyboard = seat
            .add_keyboard(Default::default(), 200, 200)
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
            focused_surface: None,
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
                    Serial::from(0),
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
                    if let Some(focused) = &self.focused_surface {
                        if let Some(toplevel) = self
                            .xdg_shell_state
                            .toplevel_surfaces()
                            .iter()
                            .find(|surface| surface.wl_surface() == focused)
                        {
                            toplevel.send_close();
                        }
                    }
                }
                self.dirty = true;
            }
            InputEvent::PointerMotionAbsolute { event } => {
                let location = event.position_transformed(size.into());
                let surfaces = self.xdg_shell_state.toplevel_surfaces();
                let focused = surfaces
                    .iter()
                    .enumerate()
                    .rev()
                    .find_map(|(index, surface)| {
                        let rect = Rect::floating(
                            index,
                            (self.config.window_width, self.config.window_height),
                            (size.0.max(1) as u32, size.1.max(1) as u32),
                        );
                        let inside = location.x >= f64::from(rect.x)
                            && location.y >= f64::from(rect.y)
                            && location.x < f64::from(rect.x.saturating_add(rect.width as i32))
                            && location.y < f64::from(rect.y.saturating_add(rect.height as i32));
                        (surface.alive() && inside).then(|| {
                            (
                                surface.wl_surface().clone(),
                                (f64::from(rect.x), f64::from(rect.y)).into(),
                            )
                        })
                    });
                let serial = Serial::from(0);
                if let Some((surface, _)) = &focused {
                    self.focused_surface = Some(surface.clone());
                    let keyboard = self.keyboard.clone();
                    keyboard.set_focus(self, Some(surface.clone()), serial);
                }
                let pointer = self.pointer.clone();
                pointer.motion(
                    self,
                    focused,
                    &MotionEvent {
                        location,
                        serial,
                        time: event.time_msec(),
                    },
                );
                pointer.frame(self);
                self.dirty = true;
            }
            InputEvent::PointerButton { event } => {
                let serial = Serial::from(0);
                let state = wl_pointer::ButtonState::from(event.state());
                if state == wl_pointer::ButtonState::Pressed {
                    if let Some(surface) = &self.focused_surface {
                        let keyboard = self.keyboard.clone();
                        keyboard.set_focus(self, Some(surface.clone()), serial);
                    }
                }
                let pointer = self.pointer.clone();
                pointer.button(
                    self,
                    &ButtonEvent {
                        button: event.button_code(),
                        state: state
                            .try_into()
                            .expect("Wayland and Smithay button states agree"),
                        serial,
                        time: event.time_msec(),
                    },
                );
                pointer.frame(self);
                self.dirty = true;
            }
            _ => {}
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
        let surfaces = self.xdg_shell_state.toplevel_surfaces();
        if surfaces.len() >= self.config.max_windows {
            warn!(
                limit = self.config.max_windows,
                "Rejecting toplevel beyond configured limit"
            );
            surface.send_close();
            return;
        }

        let index = surfaces.len();
        let size = self.output.current_mode().map_or(
            (self.config.window_width, self.config.window_height),
            |mode| {
                let available_width = (mode.size.w.max(1) as u32).saturating_sub(64);
                let available_height = (mode.size.h.max(1) as u32).saturating_sub(64);
                (
                    self.config.window_width.min(available_width.max(1)),
                    self.config.window_height.min(available_height.max(1)),
                )
            },
        );
        surface.with_pending_state(|state| {
            state.size = Some((size.0 as i32, size.1 as i32).into());
            state.states.set(xdg_toplevel::State::Activated);
        });
        surface.send_configure();
        self.focused_surface = Some(surface.wl_surface().clone());
        let keyboard = self.keyboard.clone();
        keyboard.set_focus(self, Some(surface.wl_surface().clone()), Serial::from(0));
        self.dirty = true;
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

/// Complete pending frame callbacks for a surface tree after rendering.
pub fn send_frame_callbacks(surface: &WlSurface, time: u32) {
    smithay::wayland::compositor::with_surface_tree_downward(
        surface,
        (),
        |_, _, &()| smithay::wayland::compositor::TraversalAction::DoChildren(()),
        |_surface, states, &()| {
            for callback in states
                .cached_state
                .get::<smithay::wayland::compositor::SurfaceAttributes>()
                .current()
                .frame_callbacks
                .drain(..)
            {
                callback.done(time);
            }
        },
        |_, _, &()| true,
    );
}
