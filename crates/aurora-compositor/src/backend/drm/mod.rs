//! Single selected card, seat-brokered devices, per-CRTC composited swapchains.
mod gpu;
mod input;
mod render;
use crate::state::AppState;
use aurora_core::{
    config::Config,
    native::{FrameGate, SeatPhase},
    output::OutputId,
};
use smithay::{
    backend::{
        allocator::gbm::{GbmAllocator, GbmBufferFlags, GbmDevice},
        drm::{
            DrmDevice, DrmDeviceFd, DrmEvent, DrmEventMetadata, DrmEventTime, GbmBufferedSurface,
        },
        libinput::{LibinputInputBackend, LibinputSessionInterface},
        renderer::gles::GlesRenderer,
        session::{libseat::LibSeatSession, Event as SeatEvent, Session},
        udev::{primary_gpu, UdevBackend, UdevEvent},
    },
    reexports::{
        drm::control::{crtc, Mode as KMode},
        input::Libinput,
    },
};
use std::{
    cell::{Cell, RefCell},
    collections::{BTreeMap, HashMap},
    path::PathBuf,
    rc::Rc,
    sync::atomic::Ordering,
    time::Instant,
};
type NativeResult<T> = std::result::Result<T, Box<dyn std::error::Error>>;
#[derive(Default)]
struct Events {
    cards: BTreeMap<u64, PathBuf>,
    selected: Option<u64>,
    // Survives pause; connector names are only unique on this card.
    topology_card: Option<u64>,
    card_removed: bool,
    scan_at: Option<Instant>,
    reopen: bool,
    flips: HashMap<crtc::Handle, Option<DrmEventMetadata>>,
    card_error: Option<String>,
    fault: Option<String>,
}
/// Kernel completions on this FD identify a CRTC, not our Head instance.
/// Never reuse a CRTC in scan() while a buffer on its old queue is pending.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum ScanStep {
    NotDue,
    Drain,
    Discover,
}
fn scan_step(deadline: Option<Instant>, now: Instant, pending: bool) -> ScanStep {
    match deadline {
        Some(d) if d <= now && pending => ScanStep::Drain,
        Some(d) if d <= now => ScanStep::Discover,
        _ => ScanStep::NotDue,
    }
}
/// Shared policy for a live card reporting an error during rendering,
/// submission or completion. Never retry a failed preview as the new desktop.
#[derive(Default)]
struct Recovery {
    rebuilt: bool,
}
impl Recovery {
    fn reopen(
        &mut self,
        rolled_back: bool,
        restoring: bool,
        reason: &dyn std::fmt::Display,
    ) -> NativeResult<()> {
        if rolled_back {
            tracing::warn!(%reason,"presentation failed; restoring previous scanouts");
        } else if restoring {
            return Err(format!("failed to present restored scanout: {reason}").into());
        } else if self.rebuilt {
            return Err(
                format!("presentation still failing after renderer recreation: {reason}").into(),
            );
        } else {
            self.rebuilt = true;
            tracing::warn!(%reason,"rebuilding DRM/EGL resources");
        }
        Ok(())
    }
    fn fault(&mut self, state: &mut AppState, reason: &dyn std::fmt::Display) -> NativeResult<()> {
        let rolled_back = state.revert_display();
        self.reopen(rolled_back, state.displays.restoring.is_some(), reason)
    }
}
pub fn run(config: Config) -> NativeResult<()> {
    let(session,notifier)=LibSeatSession::new().map_err(|e|format!("libseat acquisition failed: {e}; start from an active local VT under logind or an authorized seatd session"))?;
    let seat = session.seat();
    let udev = UdevBackend::new(&seat)?;
    let preferred = if config.native.drm_device == "auto" {
        primary_gpu(&seat)?
    } else {
        Some(PathBuf::from(&config.native.drm_device))
    };
    let explicit = config.native.drm_device != "auto";
    let cards = udev
        .device_list()
        .map(|(d, p)| (d, p.to_owned()))
        .collect::<BTreeMap<_, _>>();
    tracing::info!(%seat,?cards,?preferred,"initial seat DRM inventory");
    if cards.is_empty() {
        return Err(format!("no DRM cards discovered on {seat}").into());
    }
    let cursor = render::Cursor::load(&config.native.input);
    let super::server::Server {
        mut state,
        mut event_loop,
        adapter: _adapter,
        control,
        socket_name,
        clients,
    } = super::server::new(config, (1, 1), Some(&seat))?;
    let started = Instant::now();
    let handle = event_loop.handle();
    let events = Rc::new(RefCell::new(Events {
        cards,
        reopen: true,
        ..Default::default()
    }));
    let e = events.clone();
    handle.insert_source(udev, move |event, _, state| {
        let mut e = e.borrow_mut();
        match event {
            UdevEvent::Added { device_id, path } => {
                e.cards.insert(device_id, path);
                if e.selected.is_none() {
                    e.reopen = true;
                }
            }
            UdevEvent::Changed { device_id } => {
                if e.selected == Some(device_id) {
                    // Invalidate an editor immediately, but coalesce connector-change
                    // storms into one bounded discovery pass, without delaying flips.
                    state.displays.invalidate();
                    state.revert_display();
                    e.scan_at.get_or_insert_with(|| {
                        Instant::now() + std::time::Duration::from_millis(80)
                    });
                }
            }
            UdevEvent::Removed { device_id } => {
                e.cards.remove(&device_id);
                if e.topology_card == Some(device_id) {
                    state.displays.invalidate();
                    state.revert_display();
                    e.card_removed = true;
                    e.reopen = true
                }
            }
        }
    })?;
    let mut input =
        Libinput::new_with_udev::<LibinputSessionInterface<LibSeatSession>>(session.clone().into());
    let assigned = Rc::new(Cell::new(false));
    if session.is_active() {
        input
            .udev_assign_seat(&seat)
            .map_err(|_| "libinput cannot assign session seat")?;
        assigned.set(true);
    }
    let devices = Rc::new(RefCell::new(aurora_core::native::Devices::default()));
    let input_devices = devices.clone();
    let phase = Rc::new(Cell::new(if session.is_active() {
        SeatPhase::Acquiring
    } else {
        SeatPhase::Waiting
    }));
    let input_phase = phase.clone();
    let active = session.clone();
    handle.insert_source(
        LibinputInputBackend::new(input.clone()),
        move |event, _, state| {
            use smithay::backend::input::InputEvent;
            if active.is_active()
                && (input_phase.get().can_present()
                    || matches!(
                        event,
                        InputEvent::DeviceAdded { .. } | InputEvent::DeviceRemoved { .. }
                    ))
            {
                input::dispatch(event, state, &mut input_devices.borrow_mut());
            }
        },
    )?;
    let seat_phase = phase.clone();
    let e = events.clone();
    let mut seat_input = input.clone();
    handle.insert_source(notifier, move |event, _, s| {
        let mut e = e.borrow_mut();
        e.reopen = true;
        e.flips.clear();
        match event {
            SeatEvent::PauseSession => {
                let mut p = seat_phase.get();
                p.pause();
                seat_phase.set(p);
                *devices.borrow_mut() = Default::default();
                s.host_focus(false);
                if assigned.get() {
                    seat_input.suspend();
                }
                tracing::info!("session paused");
            }
            SeatEvent::ActivateSession => {
                let mut p = seat_phase.get();
                p.activation();
                seat_phase.set(p);
                let ok = if assigned.get() {
                    seat_input.resume().is_ok()
                } else {
                    let ok = seat_input.udev_assign_seat(&seat).is_ok();
                    assigned.set(ok);
                    ok
                };
                if !ok {
                    e.fault = Some("libinput failed to acquire devices on activation".into());
                    s.host_focus(false);
                    return;
                }
                s.host_focus(true);
                tracing::info!("reacquiring active seat");
            }
        }
    })?;
    let mut card: Option<gpu::Gpu> = None;
    let mut ready = false;
    let mut recovery = Recovery::default();
    let measure = std::env::var_os("AURORA_RESOURCE_TRACE").is_some();
    let mut last_counts = None;
    while state.running.load(Ordering::Relaxed) {
        let mut e = events.borrow_mut();
        let rescan = e.scan_at.is_some_and(|t| Instant::now() >= t);
        if rescan || e.reopen {
            state.revert_display();
        }
        state.check_display_timeout();
        e.reopen |= std::mem::take(&mut state.displays.recreate);
        if let Some(reason) = e.fault.take() {
            return Err(reason.into());
        }
        if let Some(reason) = e.card_error.take() {
            if !session.is_active() || e.reopen {
                tracing::debug!(%reason,"discarded event from retiring card");
            } else {
                recovery.fault(&mut state, &reason)?;
                state.displays.recreate = false;
                e.reopen = true;
            }
        }
        if e.reopen {
            if std::mem::take(&mut e.card_removed) {
                e.topology_card = None;
                if state.displays.restoring.take().is_some() {
                    tracing::warn!("card removed; cannot restore its scanouts");
                }
                let ids: Vec<_> = state.topology.iter().map(|(id, _)| id).collect();
                for id in ids {
                    state.withdraw(id);
                }
            }
            if session.is_active() {
                let mut p = phase.get();
                p.activation();
                phase.set(p);
            }
            e.scan_at = None;
            if let Some(mut g) = card.take() {
                if !session.is_active() {
                    g.drm.pause();
                }
                drop(g);
            }
            state.displays.modes.clear();
            e.selected = None;
            e.flips.clear();
            e.reopen = false;
            if session.is_active() {
                let mut choices: Vec<_> = e
                    .cards
                    .iter()
                    .map(|(d, p)| (*d, p.clone()))
                    .filter(|(_, p)| !explicit || Some(p) == preferred.as_ref())
                    .collect();
                let had_candidate = !choices.is_empty();
                choices.sort_by_key(|(_, p)| Some(p) != preferred.as_ref());
                let mut reason = "no selected DRM device is available".to_owned();
                for (d, p) in choices {
                    match gpu::Gpu::open(&p, session.clone()) {
                        Ok((mut gpu, src)) => {
                            if e.topology_card.is_some_and(|old| old != d) {
                                state.displays.invalidate();
                                state.revert_display();
                                // An old card's working modes are not evidence of a
                                // working scanout on this replacement device.
                                if state.displays.restoring.take().is_some() {
                                    tracing::warn!("previous card unavailable; retiring its restoration snapshot");
                                }
                                let gone: Vec<_> =
                                    state.topology.iter().map(|(id, _)| id).collect();
                                for id in gone {
                                    state.withdraw(id);
                                }
                            }
                            e.topology_card = Some(d);
                            if let Err(err) = gpu.scan(&mut state) {
                                reason =
                                    format!("{}: connector discovery failed: {err}", p.display());
                                tracing::warn!(%reason);
                                drop(src);
                                if state.displays.changing_scanout() {
                                    break;
                                }
                                continue;
                            }
                            if !ready && gpu.heads.is_empty() {
                                reason=format!("{} has no usable connected output (check mode, CRTC and GBM/EGL diagnostics)",p.display());
                                drop(src);
                                continue;
                            }
                            let ev = events.clone();
                            let token = handle
                                .insert_source(src, move |v, meta, _| {
                                    let mut e = ev.borrow_mut();
                                    match v {
                                        DrmEvent::VBlank(c) => {
                                            tracing::trace!(?c, ?meta, "KMS vblank");
                                            e.flips.insert(c, *meta);
                                        }
                                        DrmEvent::Error(err) => {
                                            e.card_error = Some(format!("DRM event error: {err}"))
                                        }
                                    }
                                })
                                .map_err(|e| format!("register DRM event source: {e}"))?;
                            gpu.registration = Some(gpu::Registration {
                                handle: handle.clone(),
                                token,
                            });
                            let mut acquired = phase.get();
                            acquired.activation();
                            acquired.ready();
                            phase.set(acquired);
                            card = Some(gpu);
                            e.selected = Some(d);
                            tracing::info!(path=%p.display(),"acquired selected GPU");
                            break;
                        }
                        Err(err) => {
                            reason = format!("{}: {err}", p.display());
                            tracing::warn!(%reason,"GPU acquisition failed");
                            if state.displays.changing_scanout() {
                                break;
                            }
                        }
                    }
                }
                if card.is_none() {
                    let restore = state.revert_display();
                    if restore {
                        tracing::warn!(%reason,"preview acquisition failed; requesting previous working scanouts");
                        e.reopen = true;
                    }
                    if !restore && (!ready || had_candidate) {
                        return Err(reason.into());
                    }
                    if !restore {
                        let gone = state.topology.iter().map(|(id, _)| id).collect::<Vec<_>>();
                        for id in gone {
                            state.withdraw(id);
                        }
                        tracing::warn!(%reason,"waiting for device add");
                    }
                }
            }
        }
        if phase.get().can_present() && session.is_active() {
            if let Some(g) = card.as_mut() {
                for (c, meta) in std::mem::take(&mut e.flips) {
                    if let Some(h) = g.heads.get_mut(&c) {
                        if let Err(err) = h.finish(started.elapsed(), meta) {
                            recovery.fault(&mut state, &err)?;
                            e.reopen = true;
                            break;
                        }
                    }
                }
                if !e.reopen
                    && !g.heads.is_empty()
                    && g.heads.values().all(|h| h.last_flip.is_some())
                {
                    if !state.displays.recreate && state.displays.restoring.take().is_some() {
                        tracing::info!(
                            outputs = g.heads.len(),
                            "surviving restored scanouts presented"
                        );
                    }
                    state.display_presented();
                }
                let now = Instant::now();
                let step = scan_step(
                    e.scan_at,
                    now,
                    g.heads.values().any(|h| h.gate.wait(now).is_some()),
                );
                if step == ScanStep::Discover && !e.reopen {
                    e.scan_at = None;
                    if let Err(err) = g.scan(&mut state) {
                        recovery.fault(&mut state, &format_args!("connector rescan: {err}"))?;
                        e.reopen = true;
                    }
                }
                if state.dirty {
                    state.flush_layout();
                    state.refresh_pointer();
                    state.flush_resize();
                    for h in g.heads.values_mut() {
                        h.gate.invalidate();
                    }
                    state.dirty = false;
                }
                for h in g.heads.values_mut() {
                    if e.reopen {
                        break;
                    }
                    let result = if h.gate.wait(Instant::now()) == Some(std::time::Duration::ZERO) {
                        Err("page flip timed out".into())
                    } else if step == ScanStep::Drain {
                        continue; // dirty bits survive; watchdog still applies
                    } else {
                        h.render(&mut g.renderer, &state, &cursor)
                    };
                    if let Err(err) = result {
                        recovery.fault(&mut state, &format_args!("{}: {err}", h.name))?;
                        e.reopen = true;
                        break;
                    }
                }
                if !ready && !e.reopen && g.heads.values().any(|h| h.last_flip.is_some()) {
                    println!("AURORA_READY={socket_name}");
                    ready = true;
                }
            }
        }
        // Once due, wait for a flip or its watchdog, not a zero-timeout spin.
        let scan_wait = e
            .scan_at
            .filter(|_| !rescan)
            .map(|t| t.saturating_duration_since(Instant::now()));
        let retry = e.reopen || state.displays.recreate;
        drop(e);
        if measure {
            let counts = clients
                .borrow()
                .iter()
                .filter_map(|w| w.upgrade())
                .fold((0, 0), |(n, s), c| {
                    (n + 1, s + c.surfaces.load(Ordering::Relaxed))
                });
            if last_counts != Some(counts) {
                tracing::debug!(clients = counts.0, surfaces = counts.1, "resource counts");
                last_counts = Some(counts);
            }
        }
        control.update(&mut state);
        state.display_handle.flush_clients()?;
        event_loop.dispatch(
            if retry {
                Some(std::time::Duration::ZERO)
            } else {
                state
                    .popup_timeout()
                    .into_iter()
                    .chain(state.displays.wait())
                    .chain(scan_wait)
                    .chain(
                        card.iter()
                            .flat_map(|g| g.heads.values())
                            .filter_map(|h| h.gate.wait(Instant::now())),
                    )
                    .min()
            },
            &mut state,
        )?;
        state.cleanup_surfaces();
    }
    phase.set(SeatPhase::Stopping);
    drop(card);
    input.suspend();
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::Recovery;
    #[test]
    fn hotplug_drains_before_reassigning_crtc() {
        use super::{scan_step, FrameGate, Instant, ScanStep::*};
        let now = Instant::now();
        let mut old = FrameGate::default();
        old.queued(now);
        assert_eq!(scan_step(None, now, true), NotDue);
        assert_eq!(scan_step(Some(now), now, old.wait(now).is_some()), Drain);
        old.invalidate();
        assert!(!old.start());
        old.complete(); // dispatched against OLD queue
        assert_eq!(scan_step(Some(now), now, old.wait(now).is_some()), Discover);
    }
    #[test]
    fn presentation_errors_revert_before_retry_and_fail_closed_on_restore() {
        let mut recovery = Recovery::default();
        recovery
            .reopen(true, true, &"injected queue rejection during preview")
            .unwrap();
        assert!(!recovery.rebuilt);
        assert!(recovery
            .reopen(false, true, &"injected restored frame failure")
            .is_err());
        recovery
            .reopen(false, false, &"injected GBM buffer failure")
            .unwrap();
        assert!(recovery
            .reopen(false, false, &"injected flip timeout on replacement")
            .is_err());
    }
}
