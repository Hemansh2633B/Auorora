//! The Wayland server, control endpoint and shutdown source are backend-independent.
use super::running_flag;
use crate::{
    control::Control,
    state::{AppState, ClientState},
};
use aurora_core::config::Config;
use calloop::{generic::Generic, EventLoop, Interest, Mode, PostAction};
use smithay::{reexports::wayland_server::Display, wayland::socket::ListeningSocketSource};
use std::{
    cell::RefCell,
    error::Error,
    rc::Rc,
    sync::{atomic::Ordering, Weak},
};
use tracing::{error, warn};
pub(super) struct Server {
    pub state: AppState,
    pub adapter: Option<super::x11::Adapter>,
    pub event_loop: EventLoop<'static, AppState>,
    pub control: Control,
    pub socket_name: String,
    pub clients: Rc<RefCell<Vec<Weak<ClientState>>>>,
}
#[allow(unsafe_code)]
pub(super) fn new(
    config: Config,
    size: (i32, i32),
    seat: Option<&str>,
) -> Result<Server, Box<dyn Error>> {
    let display: Display<AppState> = Display::new()?;
    let display_handle = display.handle();
    let running = running_flag();
    let signal_flag = running.clone();
    let event_loop = EventLoop::<AppState>::try_new()?;
    let signal = event_loop.get_signal();
    ctrlc::set_handler(move || {
        signal_flag.store(false, Ordering::Relaxed);
        signal.wakeup();
    })?;

    let mut state = AppState::new(display_handle, config, size, running, seat)?;
    let listener = ListeningSocketSource::new_auto()?;
    let socket_name = listener.socket_name().to_string_lossy().into_owned();
    state.displays.setup(event_loop.handle(), &socket_name);
    let clients = std::rc::Rc::new(std::cell::RefCell::new(
        Vec::<std::sync::Weak<ClientState>>::new(),
    ));
    let tracked = clients.clone();
    event_loop
        .handle()
        .insert_source(listener, move |stream, _, state| {
            let mut clients = tracked.borrow_mut();
            clients.retain(|w| w.strong_count() > 0);
            if clients.len() >= 64 {
                warn!("client limit reached");
                return;
            }
            let data = std::sync::Arc::new(ClientState::default());
            clients.push(std::sync::Arc::downgrade(&data));
            if let Err(error) = state.display_handle.insert_client(stream, data) {
                warn!(%error, "Failed to register a Wayland client");
            }
        })?;

    event_loop.handle().insert_source(
        Generic::new(display, Interest::READ, Mode::Level),
        |_, source, state| {
            // SAFETY: the display is owned by this calloop source and is never moved or dropped
            // while this callback is executing.
            let display = unsafe { source.get_mut() };
            if let Err(error) = display.dispatch_clients(state) {
                error!(%error, "Wayland client dispatch failed; stopping compositor");
                state.running.store(false, Ordering::Relaxed);
            }
            Ok::<PostAction, std::io::Error>(PostAction::Continue)
        },
    )?;

    let control = crate::control::Control::install(event_loop.handle(), &socket_name)?;
    let adapter = if state.config.xwayland {
        super::x11::Adapter::start(&socket_name)
    } else {
        None
    };
    Ok(Server {
        adapter,
        state,
        event_loop,
        control,
        socket_name,
        clients,
    })
}
