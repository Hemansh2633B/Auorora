use super::*;
use smithay::wayland::shell::wlr_layer::{
    KeyboardInteractivity, Layer, LayerSurface, LayerSurfaceCachedState, WlrLayerShellHandler,
};
pub(super) struct LayerRole {
    pub role: LayerSurface,
    pub output: OutputId,
    rect: Rect,
    live: bool,
    started: bool,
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
        _: String,
    ) {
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
                started: false,
            });
        } else {
            role.send_close();
        }
    }
    fn layer_destroyed(&mut self, role: LayerSurface) {
        self.layers.retain(|l| l.role != role);
        self.arrange_layers();
        self.update_layer_focus();
        self.dirty = true;
    }
}
impl AppState {
    pub(super) fn layer_commit(&mut self, s: &WlSurface) -> bool {
        let Some(l) = self.layers.iter_mut().find(|l| l.role.wl_surface() == s) else {
            return false;
        };
        let live = mapped(s);
        if live && !l.role.ensure_configured() {
            return true;
        }
        let output = l.output;
        let enter = live && !l.live;
        let leave = !live && l.live;
        l.live = live;
        l.started = !leave;
        if leave {
            self.monitors[&output].output.leave(s)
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
                    l.rect = r;
                    l.role.with_pending_state(|s| {
                        s.size = Some((r.width as i32, r.height as i32).into())
                    });
                    l.role.send_pending_configure();
                }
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
