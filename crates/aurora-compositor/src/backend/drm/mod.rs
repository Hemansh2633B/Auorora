//! Single selected card, seat-brokered devices, per-CRTC composited swapchains.
mod atomic;
mod gpu;
mod input;
mod render;
mod sleep;
use crate::state::AppState;
use aurora_core::{config::Config, native::SeatPhase, output::OutputId};
use smithay::{
    backend::{
        allocator::gbm::{GbmAllocator, GbmBufferFlags, GbmDevice},
        drm::{DrmDevice, DrmDeviceFd, DrmEvent, DrmEventMetadata},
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
    collections::BTreeMap,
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
    revoked: bool,
    wake: bool,
    scan_at: Option<Instant>,
    reopen: bool,
    flips: Vec<(u64, crtc::Handle, Option<DrmEventMetadata>)>,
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
                    state.displays.atomic_ready = false;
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
                    state.displays.atomic_ready = false;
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
    let clock = Rc::new(RefCell::new(sleep::SleepClock::default()));
    clock.borrow_mut().resumed();
    let input_clock = clock.clone();
    let input_events = events.clone();
    let wake_devices = devices.clone();
    let wake_assigned = assigned.clone();
    let input_phase = phase.clone();
    let active = session.clone();
    handle.insert_source(
        LibinputInputBackend::new(input.clone()),
        move |event, _, state| {
            use smithay::backend::input::InputEvent;
            if input_clock.borrow_mut().resumed() {
                input_events.borrow_mut().wake = true;
            }
            if input_events.borrow().wake {
                return;
            }
            if active.is_active()
                && ((!input_events.borrow().reopen && input_phase.get().can_present())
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
                e.revoked = true;
                let mut p = seat_phase.get();
                p.pause();
                seat_phase.set(p);
                *devices.borrow_mut() = Default::default();
                s.input_caps.clear();
                s.pads.clear();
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

                tracing::info!("reacquiring active seat");
            }
        }
    })?;
    let mut card: Option<gpu::Gpu> = None;
    let mut epoch = 0u64;
    let mut ready = false;
    let mut recovery = Recovery::default();
    let measure = std::env::var_os("AURORA_RESOURCE_TRACE").is_some();
    let mut last_counts = None;
    while state.running.load(Ordering::Relaxed) {
        let mut e = events.borrow_mut();
        if clock.borrow_mut().resumed() || std::mem::take(&mut e.wake) {
            e.wake = false;
            e.reopen = true;
            e.flips.clear();
            state.host_focus(false);
            *wake_devices.borrow_mut() = Default::default();
            state.input_caps.clear();
            state.pads.clear();
            if session.is_active() && wake_assigned.get() {
                input.suspend();
                input
                    .resume()
                    .map_err(|_| "input reacquisition failed after sleep")?;
            }
            tracing::info!("suspended-time discontinuity; rediscovering seat resources");
        }
        let rescan = e.scan_at.is_some_and(|t| Instant::now() >= t);
        if e.reopen {
            state.revert_display();
        }
        state.check_display_timeout();
        if std::mem::take(&mut state.displays.recreate) {
            e.scan_at = Some(Instant::now());
        }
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
            state.host_focus(false);
            wake_devices.borrow_mut().clear_held();
            state.displays.kms.owner = None;
            state.displays.kms.routes.clear();
            let revoked = std::mem::take(&mut e.revoked) || e.card_removed;
            if std::mem::take(&mut e.card_removed) {
                e.topology_card = None;
                state.lost_restoration_owner();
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
                g.owner.revoke();
                if revoked || !session.is_active() {
                    g.drm.pause();
                }
                drop(g);
            }
            state.displays.invalidate();
            state.displays.atomic_ready = false;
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
                    epoch = epoch.checked_add(1).ok_or("seat epoch exhausted")?;
                    let source_epoch = epoch;
                    match gpu::Gpu::open(&p, session.clone(), epoch) {
                        Ok((mut gpu, src)) => {
                            if e.topology_card.is_some_and(|old| old != d) {
                                state.displays.invalidate();
                                state.revert_display();
                                // An old card's working modes are not evidence of a
                                // working scanout on this replacement device.
                                state.lost_restoration_owner();
                                let gone: Vec<_> =
                                    state.topology.iter().map(|(id, _)| id).collect();
                                for id in gone {
                                    state.withdraw(id);
                                }
                            }
                            e.topology_card = Some(d);
                            if let Err(err) = gpu.scan(&mut state, ready) {
                                reason =
                                    format!("{}: connector discovery failed: {err}", p.display());
                                state.displays.kms.last_failure = Some("discovery");
                                tracing::warn!(%reason);
                                drop(src);
                                if state.displays.changing_scanout() {
                                    break;
                                }
                                continue;
                            }
                            if !ready && !gpu.owner.has_outputs() {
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
                                            e.flips.push((source_epoch, c, *meta));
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

                            phase.set(acquired);
                            card = Some(gpu);
                            e.selected = Some(d);
                            state.displays.kms.owner =
                                p.file_name().and_then(|n| n.to_str()).map(str::to_owned);
                            state.displays.kms.epoch = epoch;
                            tracing::info!(path=%p.display(),"acquired selected GPU");
                            break;
                        }
                        Err(err) => {
                            reason = format!("{}: {err}", p.display());
                            state.displays.kms.last_failure = Some("acquisition");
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
        if matches!(phase.get(), SeatPhase::Acquiring | SeatPhase::Active) && session.is_active() {
            if let Some(g) = card.as_mut() {
                let advance = (|| -> NativeResult<()> {
                    if e.scan_at.is_some() {
                        g.owner.rescan = true;
                    }
                    for (source, c, meta) in std::mem::take(&mut e.flips) {
                        g.owner
                            .finish(source, c, meta, started.elapsed(), &mut state)?;
                    }
                    if scan_step(e.scan_at, Instant::now(), g.owner.pending()) == ScanStep::Discover
                    {
                        e.scan_at = None;
                        if let Err(err) = g.scan(&mut state, true) {
                            if state.revert_display() {
                                tracing::warn!(%err,"rejected candidate; verifying prior layout");
                                return Ok(());
                            }
                            return Err(err);
                        }
                    }
                    if state.dirty {
                        state.flush_layout();
                        state.refresh_pointer();
                        state.flush_resize();
                    }
                    g.owner.draw(&g.drm, &mut g.renderer, &state, &cursor)?;
                    state.dirty = false;
                    Ok(())
                })();
                if let Err(err) = advance {
                    state.displays.kms.last_failure = Some("presentation");
                    recovery.fault(&mut state, &err)?;
                    e.reopen = true;
                }
                if !e.reopen && g.owner.presented {
                    let mut p = phase.get();
                    p.ready();
                    phase.set(p);
                    state.host_focus(true);
                }
                if !ready && !e.reopen && g.owner.presented {
                    println!("AURORA_READY={socket_name}");
                    ready = true;
                }
            }
        }
        state.displays.kms.pending = card.as_ref().map_or(0, |g| g.owner.pending_crtcs());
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
                    .chain(card.iter().filter_map(|g| g.owner.wait()))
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
        use super::{scan_step, Instant, ScanStep::*};
        use aurora_core::card::Barrier;
        let now = Instant::now();
        let mut old = Barrier::new(12, [10, 20]);
        assert_eq!(scan_step(None, now, true), NotDue);
        assert!(!old.acknowledge(12, 20));
        assert_eq!(scan_step(Some(now), now, old.pending() != 0), Drain);
        assert!(old.acknowledge(12, 10));
        assert_eq!(scan_step(Some(now), now, old.pending() != 0), Discover);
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
