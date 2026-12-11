use std::{
    collections::HashSet,
    error::Error,
    sync::atomic::Ordering,
    time::{Duration, Instant},
};

use aurora_core::config::Config;
use calloop::{generic::Generic, EventLoop, Interest, Mode, PostAction};
use smithay::{
    backend::{
        renderer::{
            element::{
                surface::{render_elements_from_surface_tree, WaylandSurfaceRenderElement},
                utils::CropRenderElement,
                Element, Id, Kind,
            },
            gles::GlesRenderer,
            utils::draw_render_elements,
            Color32F, Frame, ImportMemWl, Renderer,
        },
        winit::{self, WinitEvent},
    },
    desktop::utils::send_frames_surface_tree,
    reexports::wayland_server::Display,
    utils::{Rectangle, Transform},
    wayland::socket::ListeningSocketSource,
};
use tracing::{error, info, warn};

use crate::{
    backend::running_flag,
    state::{AppState, ClientState},
};

/// Run the nested compositor. Socket and event-loop sources are RAII-owned and removed on exit.
#[allow(unsafe_code)] // The Smithay/calloop display source requires exclusive access for dispatch.
pub(super) fn run(config: Config) -> Result<(), Box<dyn Error>> {
    let (mut backend, winit) = winit::init::<GlesRenderer>()?;
    let output_size = backend.window_size();

    let display: Display<AppState> = Display::new()?;
    let display_handle = display.handle();
    let running = running_flag();
    let signal_flag = running.clone();
    let mut event_loop = EventLoop::<AppState>::try_new()?;
    let signal = event_loop.get_signal();
    ctrlc::set_handler(move || {
        signal_flag.store(false, Ordering::Relaxed);
        signal.wakeup();
    })?;

    let mut state = AppState::new(
        display_handle.clone(),
        config,
        (output_size.w, output_size.h),
        running,
    );
    state
        .shm_state
        .update_formats(backend.renderer().shm_formats());

    let listener = ListeningSocketSource::new_auto()?;
    let socket_name = listener.socket_name().to_string_lossy().into_owned();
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
    info!(
        wayland_display = %socket_name,
        width = output_size.w,
        height = output_size.h,
        "Nested Wayland compositor is ready"
    );

    let started = Instant::now();
    let interval = Duration::from_nanos(1_000_000_000 / 60);
    let mut next_frame = started;
    event_loop
        .handle()
        .insert_source(winit, |event, _, state| match event {
            WinitEvent::Resized { size, .. } => state.resize_output((size.w, size.h)),
            WinitEvent::Input(input) => {
                let size = state.output_size();
                state.handle_input(input, size)
            }
            WinitEvent::CloseRequested => state.running.store(false, Ordering::Relaxed),
            WinitEvent::Redraw => state.dirty = true,
            WinitEvent::Focus(focused) => state.host_focus(focused),
        })?;
    let measure = std::env::var_os("AURORA_RESOURCE_TRACE").is_some();
    let mut previous = None;
    while state.running.load(Ordering::Relaxed) {
        let frame = (state.dirty && backend.window_size().w > 0 && backend.window_size().h > 0)
            .then(|| next_frame.saturating_duration_since(Instant::now()));
        // Idle means an fd wait. Only a dirty frame or a pending, not-yet-mapped
        // popup grab needs a timeout. Ctrl+C explicitly wakes the poller.
        let wait = frame.into_iter().chain(state.popup_timeout()).min();
        event_loop.dispatch(wait, &mut state)?;
        state.cleanup_surfaces();

        if state.dirty {
            state.refresh_pointer();
        }
        let size = backend.window_size();
        if state.dirty && Instant::now() >= next_frame && size.w > 0 && size.h > 0 {
            next_frame = Instant::now() + interval;
            state.flush_layout();
            state.refresh_pointer();
            state.flush_resize();
            let submitting = Instant::now();
            render_frame(&mut backend, &state, started.elapsed())?;
            tracing::debug!(
                render_us = submitting.elapsed().as_micros(),
                "nested frame submitted"
            );
            state.dirty = false;
        }
        // Input and post-submit frame callbacks are queued outside display dispatch, too.
        if measure {
            let counts = clients
                .borrow()
                .iter()
                .filter_map(|w| w.upgrade())
                .fold((0, 0), |(n, s), c| {
                    (n + 1, s + c.surfaces.load(Ordering::Relaxed))
                });
            if previous != Some(counts) {
                tracing::debug!(clients = counts.0, surfaces = counts.1, "resource counts");
                previous = Some(counts);
            }
        }
        control.update(&state);
        state.display_handle.flush_clients()?;
    }

    Ok(())
}

fn render_frame(
    backend: &mut smithay::backend::winit::WinitGraphicsBackend<GlesRenderer>,
    state: &AppState,
    elapsed: Duration,
) -> Result<(), String> {
    let size = backend.window_size();
    let damage = Rectangle::from_size(size);

    let scene = state.scene();
    let submitted: HashSet<Id> = {
        let (renderer, mut framebuffer) = backend.bind().map_err(|error| error.to_string())?;
        let mut elements: Vec<CropRenderElement<WaylandSurfaceRenderElement<GlesRenderer>>> =
            Vec::new();
        for (_, _, surface, placement, r) in &scene {
            let clip = Rectangle::new((r.x, r.y).into(), (r.width as i32, r.height as i32).into());
            elements.extend(
                render_elements_from_surface_tree::<_, WaylandSurfaceRenderElement<GlesRenderer>>(
                    renderer,
                    surface,
                    (placement.x, placement.y),
                    1.0,
                    1.0,
                    Kind::Unspecified,
                )
                .into_iter()
                .filter_map(|e| CropRenderElement::from_element(e, 1.0, clip)),
            );
        }

        let mut frame = renderer
            .render(&mut framebuffer, size, Transform::Flipped180)
            .map_err(|error| error.to_string())?;
        frame
            .clear(Color32F::new(0.055, 0.067, 0.085, 1.0), &[damage])
            .map_err(|error| error.to_string())?;
        draw_render_elements(&mut frame, 1.0, &elements, &[damage])
            .map_err(|error| error.to_string())?;
        let _ = frame.finish().map_err(|error| error.to_string())?;
        elements
            .iter()
            .map(|element| element.id().clone())
            .collect()
    };

    backend
        .submit(Some(&[damage]))
        .map_err(|error| error.to_string())?;
    for (_, id, surface, _, _) in scene {
        let output = &state.monitors[&id].output;
        send_frames_surface_tree(&surface, output, elapsed, None, |s, _| {
            submitted.contains(&Id::from(s)).then(|| output.clone())
        });
    }
    Ok(())
}
