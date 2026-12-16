mod activation;
mod display_settings;
mod interaction;
mod layers;
mod management;
mod outputs;
#[cfg(feature = "native")]
mod pad;
mod popup;
mod selection;
mod shortcut_inhibit;
use aurora_core::output::{OutputId, Topology};
use smithay::wayland::keyboard_shortcuts_inhibit::{
    KeyboardShortcutsInhibitState, KeyboardShortcutsInhibitorSeat,
};
use smithay::wayland::shell::wlr_layer::WlrLayerShellState;
pub type Scene = (
    Option<WindowId>,
    OutputId,
    WlSurface,
    Point<i32, Logical>,
    Rect,
);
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
            AbsolutePositionEvent, Axis, AxisSource, ButtonState, Event, InputBackend, InputEvent,
            KeyState, KeyboardKeyEvent, PointerAxisEvent, PointerButtonEvent, PointerMotionEvent,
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
        selection::{
            data_device::{set_data_device_focus, DataDeviceState},
            primary_selection::{set_primary_focus, PrimarySelectionState},
        },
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
    pub(crate) surfaces: std::sync::Arc<std::sync::atomic::AtomicUsize>,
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
    transient_for: Option<WindowId>,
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
    pub(crate) displays: display_settings::Displays,
    pub compositor_state: CompositorState,
    xdg_activation: smithay::wayland::xdg_activation::XdgActivationState,
    activation_serial: Option<Serial>,
    activation_origin: Option<aurora_core::workspace::WorkspaceId>,
    pending_activation: Option<(WlSurface, aurora_core::workspace::WorkspaceId, Instant)>,
    activation_count: u64,
    pub xdg_shell_state: XdgShellState,
    pub shm_state: ShmState,
    pub output_manager_state: OutputManagerState,
    foreign: smithay::wayland::xdg_foreign::XdgForeignState,
    _viewporter: smithay::wayland::viewporter::ViewporterState,
    data_device: DataDeviceState,
    primary_selection: PrimarySelectionState,
    pub seat_state: SeatState<Self>,
    pub seat: Seat<Self>,
    popups: PopupManager,
    popup_grab: Option<(PopupGrab<Self>, Instant)>,
    input_token: Option<(Serial, WlSurface, Instant)>,
    dragging: Option<WindowId>,
    offer_counts: HashMap<smithay::reexports::wayland_server::backend::ObjectId, u16>,
    drag_source: Option<smithay::reexports::wayland_server::protocol::wl_data_source::WlDataSource>,
    selection_serials: std::collections::VecDeque<(WlSurface, Serial, Instant)>,
    client_drag: bool,
    drag_icon: Option<WlSurface>,
    pub keyboard: KeyboardHandle<Self>,
    pub pointer: PointerHandle<Self>,
    pub(super) monitors: std::collections::BTreeMap<OutputId, outputs::Published>,
    pub(super) topology: Topology,
    canvas: (i32, i32),
    pair: bool,
    native: bool,
    pub cursor: CursorImageStatus,
    layer_state: WlrLayerShellState,
    layers: Vec<layers::LayerRole>,
    layer_focus: Option<WlSurface>,
    demand_focus: Option<WlSurface>,
    pub(super) visual_switcher: bool,
    pub(super) panel_keyboard: Option<OutputId>,
    pub(super) switch_direction: Option<bool>,
    pub(super) launcher: Option<OutputId>,
    pub(crate) input_caps: std::collections::BTreeMap<String, String>,
    windows: WindowManager,
    roles: HashMap<WindowId, Role>,
    pressed_buttons: HashSet<u32>,
    mapped_popups: Vec<WlSurface>,
    host_focused: bool,
    pointer_time: Option<u32>,
    pointer_target: Option<PointerTarget>,
    shortcut_inhibit: KeyboardShortcutsInhibitState,
    hotkeys: Option<crate::hotkeys::Worker>,
    #[cfg(feature = "native")]
    pub(crate) pads: HashMap<String, smithay::reexports::input::Device>,
    #[cfg(feature = "native")]
    pub(crate) pad_enabled: Option<bool>,
    suppressed: HashSet<Keycode>,
    pub(crate) bindings: Table,
    layout_dirty: bool,
    pub config: Config,
    pub running: Arc<AtomicBool>,
    pub dirty: bool,
}

impl AppState {
    fn send_hotkey(&mut self, name: &'static str) -> bool {
        let out = self
            .topology
            .active
            .and_then(|id| self.topology.get(id).ok())
            .map_or("", |o| o.name.as_str());
        self.hotkeys.as_mut().is_some_and(|w| w.send(name, out))
    }
    fn toggle_pad(&mut self) -> bool {
        #[cfg(feature = "native")]
        if let Some(enabled) = self.toggle_native_pad() {
            self.send_hotkey(if enabled { "pad_on" } else { "pad_off" });
            return true;
        }
        self.send_hotkey("pad_unavailable")
    }
    pub(crate) fn input_report(&mut self) -> String {
        let mut report = if self.native {
            "Native seat capabilities"
        } else {
            "Native devices: NOT AVAILABLE in a nested session"
        }
        .to_owned();
        use std::fmt::Write;
        let active = self.keyboard.clone().with_xkb_state(self, |ctx| {
            let x = ctx.xkb().lock().unwrap();
            x.layout_name(x.active_layout()).to_owned()
        });
        let _ = write!(report, "\nXKB active layout: {active}");
        let i = &self.config.native.input;
        let _=write!(report,"\nKeyboards: {}\nXKB configured layout={:?} variant={:?} options={:?} (empty = XKB default)\nFn-lock state: not exposed.\nNative service worker: {}", self.input_caps.values().filter(|c|c.starts_with("keyboard")).count(),i.xkb_layout,i.xkb_variant,i.xkb_options,self.hotkeys.is_some());
        for ((mask, sym), action) in &self.bindings {
            if let Action::System(name) = action {
                let _ = write!(report, "\nconfigured {name}: mods={mask} keysym=0x{sym:x}");
            }
        }
        for (id, caps) in &self.input_caps {
            if report.len() + id.len() + caps.len() > 32_000 {
                report.push_str("\nAdditional device detail omitted (snapshot limit).");
                break;
            }
            let _ = write!(report, "\n{id}: {caps}");
        }
        report
    }
    pub(crate) fn space_rows(&self) -> impl Iterator<Item = (u8, &str, bool)> {
        (1..=9).filter_map(|n| {
            self.windows
                .workspace(aurora_core::workspace::WorkspaceId(n))
                .ok()
                .map(|w| (n, w.name.as_str(), w.members().is_empty()))
        })
    }
    pub(crate) fn change_space(&mut self, n: u8, create: bool) {
        use aurora_core::workspace::WorkspaceId;
        let id = WorkspaceId(n);
        if create && self.windows.workspace(id).is_err() {
            if self.windows.create_workspace(id).is_ok() {
                if let Some(name) = self
                    .config
                    .shell
                    .workspace_names
                    .split(';')
                    .nth(usize::from(n) - 1)
                    .filter(|s| !s.is_empty())
                {
                    let _ = self.windows.rename(id, name.to_string());
                }
            }
        } else if !create {
            let _ = self.windows.remove_workspace(id);
        }
    }
    pub fn valid_workspace(&self, id: aurora_core::workspace::WorkspaceId) -> bool {
        self.windows.workspace(id).is_ok()
    }
    pub(crate) fn task_summary(&self, output: OutputId) -> (usize, String, String) {
        let mut mapped = self.windows.tasks_on(output);
        let Some(id) = mapped.next() else {
            return (0, String::new(), String::new());
        };
        let (title, app) = self.task_text(id);
        (1 + mapped.count(), title, app)
    }
    pub(crate) fn task_rows(
        &self,
        out: OutputId,
    ) -> impl Iterator<Item = (u64, String, String)> + '_ {
        self.windows.tasks_on(out).take(24).map(|id| {
            let (title, app) = self.task_text(id);
            (
                id.get(),
                if self.windows.minimized(id) {
                    format!("Minimized: {title}")
                } else {
                    title
                },
                app,
            )
        })
    }
    pub(crate) fn resolve_task(&self, out: OutputId, raw: u64) -> Option<WindowId> {
        self.windows.tasks_on(out).find(|w| w.get() == raw)
    }
    pub(crate) fn overview_rows(&self) -> Vec<String> {
        let mut tasks: Vec<_> = self.windows.mapped_tasks().collect();
        tasks.sort_by_key(|(ws, out, id)| (ws.0, out.0, id.get()));
        tasks
            .into_iter()
            .take(40)
            .map(|(ws, out, id)| {
                let (title, app) = self.task_text(id);
                let flag = if self.windows.minimized(id) {
                    "Minimized"
                } else if self.windows.focused() == Some(id) {
                    "Active"
                } else {
                    "Open"
                };
                format!(
                    "row\t{}\t{}\t{}\t{flag}\t{title}\t{app}",
                    ws.0,
                    out.0,
                    id.get()
                )
            })
            .collect()
    }
    pub(crate) fn overview_target(
        &self,
        ws: aurora_core::workspace::WorkspaceId,
        out: OutputId,
        raw: u64,
    ) -> Option<WindowId> {
        self.windows
            .mapped_tasks()
            .find(|&(w, o, id)| (w, o, id.get()) == (ws, out, raw))
            .map(|(_, _, id)| id)
    }
    fn task_text(&self, id: WindowId) -> (String, String) {
        use smithay::wayland::shell::xdg::XdgToplevelSurfaceData;
        let scrub = |s: Option<&str>| {
            s.unwrap_or("")
                .chars()
                .filter(|c| {
                    !c.is_control() && !matches!(c,'\u{202a}'..='\u{202e}'|'\u{2066}'..='\u{2069}')
                })
                .take(40)
                .collect()
        };
        with_states(self.roles[&id].top.wl_surface(), |s| {
            let data = s
                .data_map
                .get::<XdgToplevelSurfaceData>()
                .unwrap()
                .lock()
                .unwrap();
            (scrub(data.title.as_deref()), scrub(data.app_id.as_deref()))
        })
    }
    pub(crate) fn session_info(&self) -> String {
        use std::fmt::Write;
        let mut info = format!(
            "backend={} enabled_outputs={} workspace={}",
            if self.native { "drm" } else { "winit" },
            self.topology.iter().count(),
            self.active_workspace()
        );
        let _ = write!(info, " protocol=2 compositor={} host_focused={} active_output={} gtk_peer={} panel_keyboard={} chooser_output={}", env!("CARGO_PKG_VERSION"),self.host_focused,self.topology.active.map_or(0,|id|id.0),self.visual_switcher,self.panel_keyboard.map_or(0,|id|id.0),self.launcher.map_or(0,|id|id.0));
        let _ = write!(info, " xdg_activations={}", self.activation_count);
        let focused = self.keyboard.current_focus().and_then(|s| self.id_for(&s));
        let _ = write!(info, " client_keyboard={}", focused.is_some());
        for (id, m) in self.topology.iter().take(8) {
            let name: String = m
                .name
                .chars()
                .filter(|c| c.is_ascii_graphic())
                .take(64)
                .collect();
            let b = m.bounds;
            let _ = write!(
                info,
                "\noutput={} {} {}x{} at {},{} scale={} orientation={:?} work={}x{}+{}+{}",
                id.0,
                name,
                b.width,
                b.height,
                b.x,
                b.y,
                m.scale,
                m.orientation,
                m.work.width,
                m.work.height,
                m.work.x,
                m.work.y
            );
        }
        #[cfg(feature = "native")]
        if self.native {
            let k = &self.displays.kms;
            let _ = write!(info,"\nkms_owner={} epoch={} published={} pending_crtcs={} pipeline=gles-linear-xrgb8888 last_failure={}",k.owner.as_deref().unwrap_or("none"), k.epoch,k.published,k.pending,k.last_failure.unwrap_or("none"));
            for (connector, modes) in self.displays.modes.iter().take(8) {
                let _ = write!(
                    info,
                    "\nconnector={connector} crtc={:?} modes={} first_modes=",
                    k.routes.get(connector),
                    modes.len()
                );
                for m in modes.iter().take(8) {
                    let _ = write!(info, "{}x{}@{};", m.size.w, m.size.h, m.refresh);
                }
            }
        }
        self.layer_diagnostics(&mut info);
        info
    }
    pub(crate) fn peeking(&self) -> bool {
        self.windows.peeking()
    }
    pub fn active_workspace(&self) -> u8 {
        self.windows.active().0
    }
    /// Initialize the protocol globals and a single nested output/seat.
    pub fn new(
        display_handle: DisplayHandle,
        config: Config,
        output_size: (i32, i32),
        running: Arc<AtomicBool>,
        seat_name: Option<&str>,
    ) -> Result<Self, Box<dyn std::error::Error>> {
        let compositor_state = CompositorState::new::<Self>(&display_handle);
        let xdg_shell_state = XdgShellState::new_with_capabilities::<Self>(
            &display_handle,
            [
                xdg_toplevel::WmCapabilities::Minimize,
                xdg_toplevel::WmCapabilities::Maximize,
                xdg_toplevel::WmCapabilities::Fullscreen,
            ],
        );
        let shm_state = ShmState::new::<Self>(&display_handle, vec![]);
        let output_manager_state = OutputManagerState::new_with_xdg_output::<Self>(&display_handle);

        let layer_state = WlrLayerShellState::new::<Self>(&display_handle);
        let mut seat_state = SeatState::new();
        let mut seat = seat_state.new_wl_seat(&display_handle, seat_name.unwrap_or("aurora-seat0"));
        let i = &config.native.input;
        let (kb, delay, rate) = {
            (
                smithay::input::keyboard::XkbConfig {
                    layout: &i.xkb_layout,
                    variant: &i.xkb_variant,
                    options: (!i.xkb_options.is_empty()).then(|| i.xkb_options.clone()),
                    ..Default::default()
                },
                i.repeat_delay,
                i.repeat_rate,
            )
        };
        let keyboard = seat.add_keyboard(kb, delay, rate)?;
        let pointer = seat.add_pointer();

        let mut state = Self {
            xdg_activation: smithay::wayland::xdg_activation::XdgActivationState::new::<Self>(
                &display_handle,
            ),
            activation_serial: None,
            activation_origin: None,
            pending_activation: None,
            activation_count: 0,
            shortcut_inhibit: KeyboardShortcutsInhibitState::new::<Self>(&display_handle),
            foreign: smithay::wayland::xdg_foreign::XdgForeignState::new::<Self>(&display_handle),
            _viewporter: smithay::wayland::viewporter::ViewporterState::new::<Self>(
                &display_handle,
            ),
            data_device: DataDeviceState::new::<Self>(&display_handle),
            primary_selection: PrimarySelectionState::new::<Self>(&display_handle),
            display_handle,
            displays: Default::default(),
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
            selection_serials: Default::default(),
            offer_counts: Default::default(),
            drag_source: None,
            client_drag: false,
            drag_icon: None,
            keyboard,
            pointer,
            monitors: Default::default(),
            topology: Default::default(),
            canvas: output_size,
            native: seat_name.is_some(),
            cursor: CursorImageStatus::default_named(),
            pair: config.outputs.virtual_pair,
            layer_state,
            layers: vec![],
            layer_focus: None,
            demand_focus: None,
            launcher: None,
            visual_switcher: false,
            panel_keyboard: None,
            switch_direction: None,
            input_caps: Default::default(),
            windows: WindowManager::with_settings(config.max_windows, config.window_management),
            roles: HashMap::new(),
            pressed_buttons: HashSet::new(),
            mapped_popups: Vec::new(),
            host_focused: true,
            pointer_time: None,
            pointer_target: None,
            hotkeys: seat_name.and_then(|_| crate::hotkeys::Worker::start().ok()),
            #[cfg(feature = "native")]
            pads: Default::default(),
            #[cfg(feature = "native")]
            pad_enabled: None,
            suppressed: Default::default(),
            bindings: config.keybindings.compile().expect("validated bindings"),
            layout_dirty: true,
            config,
            running,
            dirty: true,
        };
        for (i, name) in state
            .config
            .shell
            .workspace_names
            .split(';')
            .enumerate()
            .filter(|(_, s)| !s.is_empty())
        {
            let _ = state.windows.rename(
                aurora_core::workspace::WorkspaceId(i as u8 + 1),
                name.to_string(),
            );
        }
        if !state.native {
            state.resize_output(output_size);
        }
        Ok(state)
    }

    /// Dispatch an input event from Smithay's nested Winit backend.
    pub fn handle_input<B: InputBackend>(&mut self, event: InputEvent<B>, size: (i32, i32)) {
        if !self.host_focused {
            return;
        }
        match event {
            InputEvent::Keyboard { event } => {
                self.seat_key(event.key_code(), event.state(), event.time_msec())
            }
            InputEvent::PointerMotion { event } => {
                self.move_pointer(
                    self.pointer.current_location() + event.delta(),
                    event.time_msec(),
                );
            }
            InputEvent::PointerMotionAbsolute { event } => {
                self.move_pointer(event.position_transformed(size.into()), event.time_msec());
            }
            InputEvent::PointerButton { event } => {
                self.seat_button(event.button_code(), event.state(), event.time_msec())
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

    pub fn seat_key(&mut self, keycode: Keycode, key_state: KeyState, time: u32) {
        let keyboard = self.keyboard.clone();
        if (key_state == KeyState::Pressed) == keyboard.pressed_keys().contains(&keycode) {
            return;
        }
        let serial = SERIAL_COUNTER.next_serial();
        let pressed = key_state == KeyState::Pressed;
        if pressed {
            self.revoke_activations();
        }
        let action = keyboard.input(
            self,
            keycode,
            key_state,
            serial,
            time,
            |state, mods, key| {
                if state.suppressed.contains(&keycode) {
                    if !pressed {
                        state.suppressed.remove(&keycode);
                    }
                    return FilterResult::Intercept(None);
                }
                if state
                    .keyboard
                    .current_focus()
                    .and_then(|f| state.seat.keyboard_shortcuts_inhibitor_for_surface(&f))
                    .is_some_and(|i| i.is_active())
                {
                    return FilterResult::Forward;
                }
                if pressed {
                    let mask = u8::from(mods.logo)
                        | u8::from(mods.shift) << 1
                        | u8::from(mods.alt) << 2
                        | u8::from(mods.ctrl) << 3;
                    let effective = key.modified_sym().raw();
                    let symbol = if aurora_core::function_row::SPECIAL
                        .iter()
                        .any(|s| s.symbol == effective)
                    {
                        Some(effective)
                    } else {
                        key.raw_latin_sym_or_raw_current_sym()
                            .map(|s| s.raw())
                            .filter(|s| *s != 0)
                            .or_else(|| {
                                if state.native {
                                    keycode
                                        .raw()
                                        .checked_sub(8)
                                        .and_then(aurora_core::function_row::evdev_symbol)
                                } else {
                                    None
                                }
                            })
                    };
                    if let Some(action) = symbol
                        .and_then(|sym| state.bindings.get(&(mask, sym)))
                        .copied()
                    {
                        if let Action::System(name) = action {
                            if !state.native {
                                return FilterResult::Forward;
                            }
                            let handled = match name {
                                "display_switch" => true,
                                "touchpad_toggle" => state.toggle_pad(),
                                other => state.send_hotkey(other),
                            };
                            if !handled {
                                return FilterResult::Forward;
                            }
                            state.suppressed.insert(keycode);
                            return FilterResult::Intercept(if name == "display_switch" {
                                Some(Action::Displays)
                            } else {
                                None
                            });
                        }
                        if action == Action::Panel && !state.visual_switcher {
                            return FilterResult::Forward;
                        }
                        if state.layer_focus.is_some()
                            && !matches!(action, Action::Launcher | Action::Panel)
                            && !(state.demand_focus.is_some()
                                && state.layer_focus == state.demand_focus
                                && (action == Action::PeekDesktop
                                    || action == Action::Cancel && state.windows.peeking()))
                            && state.popup_grab.is_none()
                        {
                            return FilterResult::Forward;
                        }
                        if action != Action::Cancel
                            || state.windows.peeking()
                            || state.client_drag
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
        if action.is_none() {
            self.remember_serial(keyboard.current_focus(), serial);
        }
        if let Some(Some(act)) = action {
            self.shortcut(act, serial);
        } else if pressed && action.is_none() {
            self.input_token = keyboard
                .current_focus()
                .map(|s| (serial, s, Instant::now()));
        }
    }
    pub fn seat_button(&mut self, button: u32, state: ButtonState, time: u32) {
        if state == ButtonState::Pressed {
            self.revoke_activations();
        }
        if state == ButtonState::Pressed && self.outside_popup_chain() {
            self.cancel_popup_grab();
            return; // consume the dismissing click and its unmatched release
        }
        if state == ButtonState::Pressed {
            self.pressed_buttons.insert(button);
        } else if !self.pressed_buttons.remove(&button) {
            return;
        }
        let serial = SERIAL_COUNTER.next_serial();
        let pointer = self.pointer.clone();
        if state == ButtonState::Pressed && !pointer.is_grabbed() {
            if let Some((owner, (surface, _))) = self.hit_test(pointer.current_location()) {
                self.demand_focus = owner.is_none().then_some(surface);
                self.update_layer_focus();
                if let Some(id) = owner {
                    let previous = self.windows.focused();
                    self.windows.focus(id).expect("hit test yields mapped IDs");
                    self.sync_focus(previous, serial);
                    self.modifier_drag(id, button, serial);
                }
            }
        }
        if state == ButtonState::Pressed && self.dragging.is_none() {
            self.input_token = pointer.current_focus().map(|s| (serial, s, Instant::now()));
        }
        self.remember_serial(pointer.current_focus(), serial);
        self.dirty |= self.popup_grab.is_some();
        pointer.button(
            self,
            &ButtonEvent {
                button,
                state,
                serial,
                time,
            },
        );
        pointer.frame(self);
    }
    /// Front-to-back order is shared by rendering and hit testing. Rect is in output coordinates.
    pub fn scene(&self) -> Vec<Scene> {
        let mut items = self.layer_scene(true);
        let mut stack: Vec<_> = self.windows.visible().collect();
        if self.roles.values().any(|r| r.transient_for.is_some()) {
            // Walk children before their parent, retaining the existing order among
            // siblings and unrelated windows. Identical stack for pixels and input.
            let mut children: HashMap<_, Vec<_>> = HashMap::new();
            for entry in &stack {
                if let Some(p) = self.roles.get(&entry.0).and_then(|r| r.transient_for) {
                    children.entry(p).or_default().push(*entry);
                }
            }
            let mut seen = HashSet::new();
            let mut ordered = Vec::with_capacity(stack.len());
            for entry in stack {
                let mut todo = vec![(entry, false)];
                while let Some((item, emit)) = todo.pop() {
                    if emit {
                        ordered.push(item);
                    } else if seen.insert(item.0) {
                        todo.push((item, true));
                        if let Some(kids) = children.get(&item.0) {
                            todo.extend(kids.iter().rev().map(|e| (*e, false)));
                        }
                    }
                }
            }
            stack = ordered;
        }
        for (id, rect) in stack {
            let Some(out) = self.windows.output(id).ok().flatten() else {
                continue;
            };
            let Ok(m) = self.topology.get(out) else {
                continue;
            };
            let top = &self.roles[&id].top;
            if !top.alive() {
                continue;
            }
            let b = m.bounds;
            let loc = Point::<i32, Logical>::from((b.x + rect.x, b.y + rect.y));
            let root = top.wl_surface();
            let mut kids: Vec<_> = PopupManager::popups_for_surface(root)
                .filter_map(|(p, off)| {
                    Some((
                        self.mapped_popups
                            .iter()
                            .position(|s| s == p.wl_surface())?,
                        p,
                        off,
                    ))
                })
                .collect();
            kids.sort_unstable_by_key(|v| std::cmp::Reverse(v.0));
            for (_, p, off) in kids {
                items.push((
                    Some(id),
                    out,
                    p.wl_surface().clone(),
                    loc + off - surface_geometry(p.wl_surface()).loc,
                    b,
                ));
            }
            let clip = self
                .clip(id, root)
                .map(|r| Rect {
                    x: b.x + r.x,
                    y: b.y + r.y,
                    ..r
                })
                .unwrap_or(b);
            items.push((
                Some(id),
                out,
                root.clone(),
                loc - surface_geometry(root).loc,
                clip,
            ));
        }
        items.extend(self.layer_scene(false));
        items
    }
    pub fn output_size(&self) -> (i32, i32) {
        self.canvas
    }
    fn hit_test(&self, location: Point<f64, Logical>) -> Option<(Option<WindowId>, PointerTarget)> {
        self.scene()
            .into_iter()
            .find_map(|(id, _, surface, origin, clip)| {
                if !clip.contains(location.x, location.y) {
                    return None;
                }
                under_from_surface_tree(&surface, location, origin, WindowSurfaceType::ALL)
                    .map(|(surface, origin)| (id, (surface, origin.to_f64())))
            })
    }
    pub fn reconcile_pointer(&mut self) {
        let pos = self.pointer.current_location();
        if !self
            .topology
            .iter()
            .any(|(_, m)| m.bounds.contains(pos.x, pos.y))
        {
            if let Some((x, y)) = self.topology.nearest(pos.x, pos.y) {
                self.move_pointer((x, y).into(), self.pointer_time.unwrap_or(0));
            }
        }
    }
    fn move_pointer(&mut self, loc: Point<f64, Logical>, time: u32) {
        let loc = if self.native || self.displays.custom_canvas {
            let Some((x, y)) = self.topology.nearest(loc.x, loc.y) else {
                return;
            };
            self.dirty = true;
            (x, y).into()
        } else {
            loc
        };
        self.dirty |= self.drag_icon.is_some();
        self.topology.point(loc.x, loc.y);
        self.pointer_time = Some(time);
        self.motion(loc, SERIAL_COUNTER.next_serial(), time);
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
            if let Some(out) = current.and_then(|w| self.windows.output(w).ok().flatten()) {
                let _ = self.topology.select(out);
            }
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
        // A desktop click gives the background focus on demand, not forever.
        // A newly activated toplevel supersedes that click even when it was
        // opened by the launcher without another pointer event. Exclusive
        // layers still take precedence until their actual dismissal.
        if current.is_some() && self.demand_focus.take().is_some() {
            self.update_layer_focus();
        }
        let target = current
            .filter(|_| self.host_focused)
            .and_then(|id| self.roles.get(&id))
            .filter(|role| role.top.alive())
            .map(|role| role.top.wl_surface().clone());
        self.keyboard
            .clone()
            .set_focus(self, self.layer_focus.clone().or(target), serial);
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
        self.revoke_activations();
        self.host_focused = focused;
        if self.native {
            self.hotkeys = if focused {
                crate::hotkeys::Worker::start().ok()
            } else {
                None
            };
        }
        if !focused {
            self.panel_keyboard = None;
            self.revert_display();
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
        self.keyboard.clone().set_focus(
            self,
            if focused {
                self.layer_focus.clone().or(focus)
            } else {
                None
            },
            serial,
        );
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
            let out = self.windows.output(id).unwrap();
            self.windows.close(id).expect("registered window");
            self.roles.remove(&id);
            if surface.is_alive() {
                if let Some(o) = out.and_then(|i| self.monitors.get(&i)) {
                    outputs::leave_tree(&o.output, surface);
                }
            }
            self.sync_focus(previous, SERIAL_COUNTER.next_serial());
            self.dirty |= visible;
        }
    }

    /// Remove protocol objects that were destroyed by clients.
    pub fn cleanup_surfaces(&mut self) {
        if self.drag_source.as_ref().is_some_and(|s| !s.is_alive()) {
            self.cancel_client_drag(SERIAL_COUNTER.next_serial());
        }
        for m in self.monitors.values() {
            m.output.cleanup();
        }
        self.popup_maintenance();
        self.expire_activations();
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

    fn new_surface(&mut self, s: &WlSurface) {
        layers::guard_retired_layer(s);
        if let Some(c) = s.client() {
            if let Some(data) = c.get_data::<ClientState>() {
                with_states(s, |states| {
                    states
                        .data_map
                        .insert_if_missing_threadsafe(|| data.surfaces.clone())
                });
                if data
                    .surfaces
                    .fetch_add(1, std::sync::atomic::Ordering::Relaxed)
                    >= 256
                {
                    s.post_error(0u32, "Aurora per-client surface limit reached");
                }
            }
        }
    }
    fn commit(&mut self, surface: &WlSurface) {
        on_commit_buffer_handler::<Self>(surface);
        self.dirty |=
            self.native && matches!(&self.cursor,CursorImageStatus::Surface(s) if s==surface);
        if self.layer_commit(surface) {
            return;
        }
        // Hidden content still participates in protocol/lifecycle, not output damage.
        let mut root = surface.clone();
        while let Some(parent) = smithay::wayland::compositor::get_parent(&root) {
            root = parent;
        }
        if self.drag_icon.as_ref() == Some(&root) {
            self.dirty = true;
            return;
        }
        if let Some(p) = self.popups.find_popup(&root) {
            if let Ok(s) = smithay::desktop::find_popup_root_surface(&p) {
                root = s;
            }
        }
        if smithay::wayland::compositor::get_parent(surface).is_some() {
            let out = self
                .id_for(&root)
                .filter(|w| {
                    self.windows
                        .get(*w)
                        .is_ok_and(|p| p.0 == WindowState::Mapped)
                })
                .and_then(|w| self.windows.output(w).ok().flatten())
                .or_else(|| {
                    self.layers
                        .iter()
                        .find(|l| l.live && l.role.wl_surface() == &root)
                        .map(|l| l.output)
                });
            if let Some(out) = out {
                self.enter_output(out, surface);
            }
        }
        self.dirty |= self
            .layers
            .iter()
            .any(|l| l.live && l.role.wl_surface() == &root);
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
        let out = self.windows.output(id).unwrap();
        let m = self.monitor(id).cloned();
        let bounds = m.as_ref().map(|v| v.local()).unwrap_or(Rect {
            x: 0,
            y: 0,
            width: 1,
            height: 1,
        });
        let work = m.as_ref().map(|v| v.work).unwrap_or(bounds);
        let output = (bounds.width as i32, bounds.height as i32);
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
                let modes = self.windows.placement(id).unwrap().committed;
                if modes.maximized && !modes.fullscreen {
                    rect.x = work.x;
                    rect.y = work.y;
                } else if modes.floating() && self.windows.slot(id).unwrap().is_none() {
                    rect = work.fit(rect);
                }
                self.windows.set_geometry(id, rect).unwrap();
                if state != WindowState::Mapped {
                    self.layout_dirty = true;
                    self.windows.map(id).unwrap();
                    if let Some(out) = out {
                        self.enter_output(out, surface)
                    }
                }
            }
            (None, WindowState::Mapped) => {
                role.resize = None;
                role.layout_goal = None;
                role.layout_serial = None;
                self.layout_dirty = true;
                self.windows.unmap(id).unwrap();
                role.initial_serial = None;
                if let Some(o) = out.and_then(|i| self.monitors.get(&i)) {
                    outputs::leave_tree(&o.output, surface);
                }
                self.dismiss_descendants(surface);
                self.cancel_drag(id);
            }
            (None, WindowState::Created | WindowState::Unmapped)
                if role.initial_serial.is_none() =>
            {
                // Initial configure follows the empty commit, not get_toplevel. Repeat after unmap.
                let placement = self.windows.placement(id).unwrap();
                let target = if placement.requested.maximized && !placement.requested.fullscreen {
                    work
                } else {
                    placement.target(rect, output)
                };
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
        if state != WindowState::Mapped
            && self
                .windows
                .get(id)
                .is_ok_and(|s| s.0 == WindowState::Mapped)
        {
            self.complete_startup(surface);
        }
    }

    fn destroyed(&mut self, surface: &WlSurface) {
        with_states(surface, |states| {
            if let Some(n) = states
                .data_map
                .get::<std::sync::Arc<std::sync::atomic::AtomicUsize>>()
            {
                n.fetch_sub(1, std::sync::atomic::Ordering::Relaxed);
            }
        });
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
        let Some(out) = self
            .topology
            .placement_output(&self.config.outputs.primary_output)
        else {
            surface.send_close();
            return;
        };
        let area = self.topology.get(out).unwrap().work;
        let rect = area.fit(Rect::floating(
            self.roles.len(),
            (self.config.window_width, self.config.window_height),
            (area.width, area.height),
        ));
        match self.windows.create_on(rect, Some(out)) {
            Ok(id) => {
                self.roles.insert(
                    id,
                    Role {
                        transient_for: None,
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

    fn parent_changed(&mut self, surface: ToplevelSurface) {
        let Some(id) = self.id_for(surface.wl_surface()) else {
            return;
        };
        let parent = surface
            .parent()
            .and_then(|p| self.id_for(&p))
            .filter(|p| *p != id);
        if let Some(r) = self.roles.get_mut(&id) {
            r.transient_for = parent;
        }
        if let Some(parent) = parent {
            let old = self.windows.focused();
            if let Ok(ws) = self.windows.owner(parent) {
                let _ = self.windows.transfer(id, ws, false);
            }
            if let Ok(out) = self.windows.output(parent) {
                if self.windows.output(id).ok() != Some(out) {
                    self.move_to(id, out);
                }
            }
            self.sync_focus(old, SERIAL_COUNTER.next_serial());
        }
        self.layout_dirty = true;
        self.dirty = true;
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
    fn minimize_request(&mut self, top: ToplevelSurface) {
        if self
            .id_for(top.wl_surface())
            .is_some_and(|id| self.windows.focused() == Some(id))
        {
            self.shortcut(Action::Minimize, SERIAL_COUNTER.next_serial());
        }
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

    fn focus_changed(&mut self, seat: &Seat<Self>, focused: Option<&WlSurface>) {
        self.selection_serials.clear();
        let dh = &self.display_handle;
        let client = focused.and_then(|surface| dh.get_client(surface.id()).ok());
        set_data_device_focus(dh, seat, client.clone());
        set_primary_focus(dh, seat, client);
    }

    fn cursor_image(&mut self, _seat: &Seat<Self>, image: CursorImageStatus) {
        self.cursor = image;
        self.dirty |= self.native;
    }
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

smithay::delegate_layer_shell!(AppState);

smithay::delegate_viewporter!(AppState);

impl smithay::wayland::xdg_foreign::XdgForeignHandler for AppState {
    fn xdg_foreign_state(&mut self) -> &mut smithay::wayland::xdg_foreign::XdgForeignState {
        &mut self.foreign
    }
}
smithay::delegate_xdg_foreign!(AppState);

#[cfg(test)]
mod function_seat_tests {
    use super::*;
    use aurora_core::native::{Devices, Press};
    use std::io::Read;
    #[test]
    fn physical_edges_run_one_mock_action_and_balance_unplug() {
        let display = smithay::reexports::wayland_server::Display::<AppState>::new().unwrap();
        let mut config = Config::default();
        config.native.input.xkb_layout = "de".into();
        let mut state = AppState::new(
            display.handle(),
            config,
            (640, 480),
            Arc::new(AtomicBool::new(true)),
            None,
        )
        .unwrap();
        // Use real Smithay + XKB filtering. No card, bus or host service.
        let (worker, mut peer) = crate::hotkeys::Worker::fixture();
        state.hotkeys = Some(worker);
        state.native = true;
        let mut devices = Devices::default();
        let code = 115 + 8;
        let k = Press::Key(code);
        for id in ["internal", "external"] {
            devices.register(id);
        }
        for id in ["internal", "internal", "external"] {
            if devices.transition(id, k, true) {
                state.seat_key(code.into(), KeyState::Pressed, 0);
            }
        }
        state.seat_key(code.into(), KeyState::Pressed, 1);
        assert!(state.suppressed.contains(&code.into()));
        let mut packet = [0; 96];
        peer.read_exact(&mut packet).unwrap();
        assert!(packet.starts_with(b"volume_up\n"));
        assert!(
            matches!(peer.read(&mut packet),Err(e) if e.kind()==std::io::ErrorKind::WouldBlock)
        );
        assert!(devices.remove("internal").is_empty());
        assert_eq!(devices.remove("external"), vec![k]);
        state.seat_key(code.into(), KeyState::Released, 2);
        assert!(state.suppressed.is_empty());
        state.seat_key(code.into(), KeyState::Pressed, 3);
        peer.read_exact(&mut packet).unwrap();
        state.host_focus(false);
        assert!(state.suppressed.is_empty());
        assert!(state.keyboard.pressed_keys().is_empty());
    }
}
