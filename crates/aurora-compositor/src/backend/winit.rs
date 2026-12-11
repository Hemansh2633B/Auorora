use std::{
    error::Error,
    sync::atomic::Ordering,
    time::{Duration, Instant},
};

use aurora_core::{config::Config, desktop::Rect};
use calloop::{generic::Generic, EventLoop, Interest, Mode, PostAction};
use smithay::reexports::winit::platform::pump_events::PumpStatus;
use smithay::{
    backend::{
        renderer::{
            element::{
                surface::{render_elements_from_surface_tree, WaylandSurfaceRenderElement},
                Kind,
            },
            gles::GlesRenderer,
            utils::draw_render_elements,
            Color32F, Frame, ImportMemWl, Renderer,
        },
        winit::{self, WinitEvent},
    },
    reexports::wayland_server::Display,
    utils::{Rectangle, Transform},
    wayland::socket::ListeningSocketSource,
};
use tracing::{error, info, warn};

use crate::{
    backend::running_flag,
    state::{send_frame_callbacks, AppState, ClientState},
};

/// Run the nested compositor. Socket and event-loop sources are RAII-owned and removed on exit.
#[allow(unsafe_code)] // The Smithay/calloop display source requires exclusive access for dispatch.
pub(super) fn run(config: Config) -> Result<(), Box<dyn Error>> {
    let (mut backend, mut winit) = winit::init::<GlesRenderer>()?;
    let output_size = backend.window_size();

    let display: Display<AppState> = Display::new()?;
    let display_handle = display.handle();
    let running = running_flag();
    let signal_flag = running.clone();
    ctrlc::set_handler(move || signal_flag.store(false, Ordering::Relaxed))?;

    let mut state = AppState::new(
        display_handle.clone(),
        config,
        (output_size.w, output_size.h),
        running,
    );
    state
        .shm_state
        .update_formats(backend.renderer().shm_formats());

    let mut event_loop = EventLoop::<AppState>::try_new()?;
    let listener = ListeningSocketSource::new_auto()?;
    let socket_name = listener.socket_name().to_string_lossy().into_owned();
    event_loop
        .handle()
        .insert_source(listener, |stream, _, state| {
            if let Err(error) = state
                .display_handle
                .insert_client(stream, std::sync::Arc::new(ClientState::default()))
            {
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
            if let Err(error) = display.flush_clients() {
                warn!(%error, "Failed to flush Wayland client events");
            }
            Ok::<PostAction, std::io::Error>(PostAction::Continue)
        },
    )?;

    info!(
        wayland_display = %socket_name,
        width = output_size.w,
        height = output_size.h,
        "Nested Wayland compositor is ready"
    );

    let started = Instant::now();
    while state.running.load(Ordering::Relaxed) {
        match winit.dispatch_new_events(|event| match event {
            WinitEvent::Resized { size, .. } => state.resize_output((size.w, size.h)),
            WinitEvent::Input(event) => {
                let size = backend.window_size();
                state.handle_input(event, (size.w, size.h));
            }
            WinitEvent::CloseRequested => state.running.store(false, Ordering::Relaxed),
            WinitEvent::Redraw => state.dirty = true,
            WinitEvent::Focus(_) => {}
        }) {
            PumpStatus::Continue => {}
            PumpStatus::Exit(_) => state.running.store(false, Ordering::Relaxed),
        }

        if !state.running.load(Ordering::Relaxed) {
            break;
        }

        event_loop.dispatch(Some(Duration::from_millis(16)), &mut state)?;
        state.cleanup_surfaces();

        if state.dirty {
            if let Err(error) = render_frame(&mut backend, &mut state, started.elapsed()) {
                error!(%error, "Nested output render failed");
            }
            state.dirty = false;
        }
    }

    Ok(())
}

fn render_frame(
    backend: &mut smithay::backend::winit::WinitGraphicsBackend<GlesRenderer>,
    state: &mut AppState,
    elapsed: Duration,
) -> Result<(), String> {
    let size = backend.window_size();
    let damage = Rectangle::from_size(size);
    let surfaces = state.xdg_shell_state.toplevel_surfaces();
    {
        let (renderer, mut framebuffer) = backend.bind().map_err(|error| error.to_string())?;
        let mut elements: Vec<WaylandSurfaceRenderElement<GlesRenderer>> = Vec::new();
        let output_size = (size.w.max(1) as u32, size.h.max(1) as u32);
        for (index, surface) in surfaces.iter().enumerate() {
            if !surface.alive() {
                continue;
            }
            let placement = Rect::floating(
                index,
                (state.config.window_width, state.config.window_height),
                output_size,
            );
            elements.extend(render_elements_from_surface_tree(
                renderer,
                surface.wl_surface(),
                (placement.x, placement.y),
                1.0,
                1.0,
                Kind::Unspecified,
            ));
        }

        let mut frame = renderer
            .render(&mut framebuffer, size, Transform::Normal)
            .map_err(|error| error.to_string())?;
        frame
            .clear(Color32F::new(0.055, 0.067, 0.085, 1.0), &[damage])
            .map_err(|error| error.to_string())?;
        draw_render_elements(&mut frame, 1.0, &elements, &[damage])
            .map_err(|error| error.to_string())?;
        let _ = frame.finish().map_err(|error| error.to_string())?;
    }

    backend
        .submit(Some(&[damage]))
        .map_err(|error| error.to_string())?;
    let frame_time = elapsed.as_millis() as u32;
    for surface in surfaces {
        if surface.alive() {
            send_frame_callbacks(surface.wl_surface(), frame_time);
        }
    }
    Ok(())
}
