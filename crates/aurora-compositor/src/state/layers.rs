use super::*;
use smithay::wayland::shell::wlr_layer::{
    KeyboardInteractivity, Layer, LayerSurface, LayerSurfaceCachedState, WlrLayerShellHandler,
};
// Smithay 0.7 keeps its layer-size pre-commit validator attached to the
// wl_surface after the layer object is destroyed, but resets size/anchor to
// zero. GTK4 commits a final detached buffer before destroying wl_surface.
// Supply a nonzero inert size *only* for commits with a destroyed role.
// An actual (including newly assigned) layer must always pass normal validation.
struct Retired(std::sync::atomic::AtomicBool);
pub(super) fn guard_retired_layer(surface: &WlSurface) {
    smithay::wayland::compositor::add_pre_commit_hook::<AppState, _>(surface, |_, _, s| {
        with_states(s, |states| {
            if states
                .data_map
                .get::<Retired>()
                .is_some_and(|flag| flag.0.load(std::sync::atomic::Ordering::Relaxed))
            {
                states
                    .cached_state
                    .get::<LayerSurfaceCachedState>()
                    .pending()
                    .size = (1, 1).into();
            }
        });
    });
}
pub(super) struct LayerRole {
    pub role: LayerSurface,
    pub output: OutputId,
    pub(super) rect: Rect,
    pub(super) live: bool,
    initial: Option<Serial>,
    acked: bool,
    started: bool,
    namespace: &'static str,
    submitted: bool,
}
impl LayerRole {
    fn cached(&self) -> LayerSurfaceCachedState {
        with_states(self.role.wl_surface(), |s| {
            *s.cached_state.get::<LayerSurfaceCachedState>().current()
        })
    }
}
impl WlrLayerShellHandler for AppState {
    fn shell_state(&mut self) -> &mut WlrLayerShellState {
        &mut self.layer_state
    }
    fn new_layer_surface(
        &mut self,
        role: LayerSurface,
        output: Option<WlOutput>,
        _: Layer,
        namespace: String,
    ) {
        with_states(role.wl_surface(), |states| {
            if let Some(flag) = states.data_map.get::<Retired>() {
                flag.0.store(false, std::sync::atomic::Ordering::Relaxed);
                states
                    .cached_state
                    .get::<LayerSurfaceCachedState>()
                    .pending()
                    .size = (0, 0).into();
            }
        });
        let id = if let Some(wl) = output {
            Output::from_resource(&wl).and_then(|o| {
                self.monitors
                    .iter()
                    .find(|(_, m)| m.output == o)
                    .map(|(i, _)| *i)
            })
        } else {
            self.topology.active
        };
        if let Some(output) = id.filter(|_| self.layers.len() < 48) {
            self.layers.push(LayerRole {
                role,
                output,
                rect: Rect::default(),
                live: false,
                initial: None,
                acked: false,
                started: false,
                submitted: false,
                namespace: match namespace.as_str() {
                    "Aurora panel" => "panel",
                    "Aurora background" => "background",
                    "Applications" => "launcher",
                    "Switch windows" => "switcher",
                    _ => "other",
                },
            });
        } else {
            role.send_close();
        }
    }
    fn new_popup(&mut self, parent: LayerSurface, popup: PopupSurface) {
        if self.layers.iter().any(|l| l.role == parent) {
            let pos = popup.with_pending_state(|s| s.positioner);
            self.track_popup(popup, pos);
        } else {
            popup.send_popup_done();
        }
    }
    fn ack_configure(
        &mut self,
        s: WlSurface,
        c: smithay::wayland::shell::wlr_layer::LayerSurfaceConfigure,
    ) {
        if let Some(l) = self.layers.iter_mut().find(|l| l.role.wl_surface() == &s) {
            if l.initial
                .is_some_and(|serial| c.serial.is_no_older_than(&serial))
            {
                l.acked = true;
            }
        }
    }
    fn layer_destroyed(&mut self, role: LayerSurface) {
        with_states(role.wl_surface(), |states| {
            states
                .data_map
                .get_or_insert_threadsafe(|| Retired(true.into()))
                .0
                .store(true, std::sync::atomic::Ordering::Relaxed);
        });
        self.dismiss_descendants(role.wl_surface());
        if let Some(l) = self.layers.iter().find(|l| l.role == role) {
            outputs::leave_tree(&self.monitors[&l.output].output, role.wl_surface());
        }
        self.layers.retain(|l| l.role != role);
        self.arrange_layers();
        self.update_layer_focus();
        self.dirty = true;
    }
}
impl AppState {
    // Winit only: mark roots with an imported element after successful submit.
    // Not proof of visible pixels (a higher layer could occlude them).
    pub(crate) fn nested_layers_submitted(
        &mut self,
        elements: &std::collections::HashSet<smithay::backend::renderer::element::Id>,
    ) {
        for l in self.layers.iter_mut().filter(|l| l.live && !l.submitted) {
            l.submitted = elements.contains(&smithay::backend::renderer::element::Id::from(
                l.role.wl_surface(),
            ));
        }
    }
    pub(super) fn layer_diagnostics(&self, info: &mut String) {
        use std::fmt::Write;
        for l in self.layers.iter().take(48) {
            let c = l.cached();
            let _ = write!(info, "\nlayer={} output={} kind={:?} configure={} ack={} buffer={} submitted={} rect={}x{}+{}+{} request={}x{} anchors={} margins={},{},{},{} zone={} keyboard={:?} focused={}",
                l.namespace, l.output.0, c.layer, l.initial.is_some(), l.acked,l.live,l.submitted,
                l.rect.width,l.rect.height,l.rect.x,l.rect.y,c.size.w,c.size.h,c.anchor.bits(),c.margin.top,c.margin.right,c.margin.bottom,c.margin.left,i32::from(c.exclusive_zone),c.keyboard_interactivity,self.keyboard.current_focus().as_ref()==Some(l.role.wl_surface()));
        }
    }
    pub(super) fn layer_commit(&mut self, s: &WlSurface) -> bool {
        let Some(l) = self.layers.iter_mut().find(|l| l.role.wl_surface() == s) else {
            return false;
        };
        let live = mapped(s);
        if live && !l.acked {
            l.role
                .shell_surface()
                .post_error(0u32, "buffer before initial configure acknowledgement");
            return true;
        }
        if live && !l.role.ensure_configured() {
            return true;
        }
        let output = l.output;
        let enter = live && !l.live;
        let leave = !live && l.live;
        l.live = live;
        l.started = !leave;
        if leave {
            l.submitted = false;
            l.acked = false;
            l.initial = None;
            outputs::leave_tree(&self.monitors[&output].output, s);
            self.dismiss_descendants(s);
        }
        if enter {
            self.enter_output(output, s)
        }
        self.arrange_layers();
        self.update_layer_focus();
        self.dirty = true;
        true
    }
    pub(super) fn arrange_layers(&mut self) {
        let ids = self.topology.iter().map(|v| v.0).collect::<Vec<_>>();
        for id in ids {
            let bounds = self.topology.get(id).unwrap().local();
            let mut work = bounds;
            let mut moved = Vec::new();
            for exclusive in [true, false] {
                for l in self
                    .layers
                    .iter_mut()
                    .filter(|l| l.output == id && l.started)
                {
                    let c = l.cached();
                    let zone = i32::from(c.exclusive_zone);
                    if (zone > 0) != exclusive {
                        continue;
                    }
                    let r = aurora_core::output::arrange(
                        bounds,
                        &mut work,
                        c.anchor.bits(),
                        (c.size.w, c.size.h),
                        [c.margin.top, c.margin.right, c.margin.bottom, c.margin.left],
                        zone,
                        l.live,
                    );
                    if l.live && l.rect != r {
                        moved.push(l.role.wl_surface().clone());
                    }
                    l.rect = r;
                    l.role.with_pending_state(|s| {
                        s.size = Some((r.width as i32, r.height as i32).into())
                    });
                    if l.initial.is_none() {
                        l.initial = Some(l.role.send_configure());
                    } else {
                        l.role.send_pending_configure();
                    }
                }
            }
            for root in moved {
                self.reactive_popups(&root);
            }
            if self.topology.set_work(id, work) == Ok(true) {
                self.area_changed(id)
            }
        }
    }
    pub(super) fn update_layer_focus(&mut self) {
        let focus = self
            .layers
            .iter()
            .rev()
            .filter(|l| l.live)
            .find(|l| {
                l.cached().layer == Layer::Overlay
                    && l.cached().keyboard_interactivity == KeyboardInteractivity::Exclusive
            })
            .or_else(|| {
                self.layers.iter().rev().find(|l| {
                    l.live
                        && l.cached().layer == Layer::Top
                        && l.cached().keyboard_interactivity == KeyboardInteractivity::Exclusive
                })
            })
            .map(|l| l.role.wl_surface().clone())
            .or_else(|| {
                self.demand_focus.clone().filter(|s| {
                    self.layers.iter().any(|l| {
                        l.live
                            && l.role.wl_surface() == s
                            && l.cached().keyboard_interactivity == KeyboardInteractivity::OnDemand
                    })
                })
            });
        if self.layer_focus != focus {
            if focus.is_some() {
                self.cancel_popup_grab();
                if let Some(w) = self.dragging {
                    self.cancel_drag(w)
                }
            }
            self.layer_focus = focus.clone();
            if self.host_focused {
                let target = focus.or_else(|| {
                    self.windows
                        .focused()
                        .map(|w| self.roles[&w].top.wl_surface().clone())
                });
                self.keyboard
                    .clone()
                    .set_focus(self, target, SERIAL_COUNTER.next_serial());
            }
        }
    }
    pub(super) fn layer_scene(&self, upper: bool) -> Vec<Scene> {
        let mut items = Vec::new();
        for kind in if upper {
            [Layer::Overlay, Layer::Top]
        } else {
            [Layer::Bottom, Layer::Background]
        } {
            for l in self
                .layers
                .iter()
                .rev()
                .filter(|l| l.live && l.cached().layer == kind)
            {
                let b = self.topology.get(l.output).unwrap().bounds;
                let origin = Point::<i32, Logical>::from((l.rect.x + b.x, l.rect.y + b.y));
                for (p, off) in PopupManager::popups_for_surface(l.role.wl_surface()) {
                    if self.mapped_popups.contains(p.wl_surface()) {
                        items.push((
                            None,
                            l.output,
                            p.wl_surface().clone(),
                            origin + off - surface_geometry(p.wl_surface()).loc,
                            b,
                        ));
                    }
                }
                items.push((
                    None,
                    l.output,
                    l.role.wl_surface().clone(),
                    (l.rect.x + b.x, l.rect.y + b.y).into(),
                    b,
                ));
            }
        }
        items
    }
}
