use super::*;
use smithay::{output::Scale, reexports::wayland_server::backend::GlobalId};
pub(crate) struct Published {
    pub output: Output,
    pub global: GlobalId,
}
impl AppState {
    fn publish(&mut self, id: OutputId) {
        let _ = self.topology.orient(id, self.config.outputs.orientation);
        let m = self.topology.get(id).unwrap();
        let output = Output::new(
            m.name.clone(),
            PhysicalProperties {
                size: (0, 0).into(),
                subpixel: Subpixel::Unknown,
                make: "Aurora".into(),
                model: "Winit virtual canvas".into(),
            },
        );
        let global = output.create_global::<Self>(&self.display_handle);
        self.monitors.insert(id, Published { output, global });
        self.mode(id);
    }
    fn mode(&self, id: OutputId) {
        let m = self.topology.get(id).unwrap();
        let o = &self.monitors[&id].output;
        let mode = Mode {
            size: m.mode().into(),
            refresh: 60000,
        };
        let old = o.current_mode();
        o.change_current_state(
            Some(mode),
            Some(match m.orientation {
                aurora_core::output::Orientation::Normal => Transform::Normal,
                aurora_core::output::Orientation::Left => Transform::_270,
                aurora_core::output::Orientation::Right => Transform::_90,
                aurora_core::output::Orientation::Inverted => Transform::_180,
            }),
            Some(Scale::Integer(m.scale.into())),
            Some((m.bounds.x, m.bounds.y).into()),
        );
        o.set_preferred(mode);
        if let Some(old) = old.filter(|v| *v != mode) {
            o.delete_mode(old);
        }
    }
    pub fn resize_output(&mut self, size: (i32, i32)) {
        if !(1..=16384).contains(&size.0) || !(1..=16384).contains(&size.1) {
            return;
        }
        self.canvas = size;
        if let Some(id) = self.dragging {
            self.cancel_drag(id)
        }
        let axis = self.config.outputs.layout;
        let regions = axis.regions(
            Rect {
                x: 0,
                y: 0,
                width: size.0 as u32,
                height: size.1 as u32,
            },
            self.pair,
            self.config.outputs.primary_percent,
        );
        let ids = self.topology.iter().map(|(id, _)| id).collect::<Vec<_>>();
        if ids.len() > regions.len() {
            self.withdraw(ids[1]);
        }
        let mut indices = (0..regions.len()).collect::<Vec<_>>();
        if ids.len() == 2
            && axis.extent(regions[0]) > axis.extent(self.topology.get(ids[0]).unwrap().bounds)
        {
            indices.reverse();
        }
        for i in indices {
            let r = regions[i];
            let scale = if i == 1 {
                self.config
                    .outputs
                    .secondary_scale
                    .unwrap_or(self.config.outputs.scale)
            } else {
                self.config.outputs.scale
            };
            if let Some(id) = ids.get(i) {
                if let Err(e) = self.topology.update(*id, r, scale) {
                    warn!(%e,"output resize rejected");
                    continue;
                }
                self.mode(*id);
            } else {
                match self.topology.register(
                    if i == 0 {
                        self.config.outputs.primary_name.clone()
                    } else {
                        self.config.outputs.secondary_name.clone()
                    },
                    r,
                    scale,
                ) {
                    Ok(id) => self.publish(id),
                    Err(e) => warn!(%e,"output registration rejected"),
                }
            }
        }
        if let Some(out) = self.topology.active {
            for w in self.windows.members_on(None) {
                self.move_to(w, Some(out));
            }
        }
        self.arrange_layers();
        let ids = self.topology.iter().map(|p| p.0).collect::<Vec<_>>();
        for out in ids {
            self.area_changed(out);
        }
        self.dirty = true;
    }
    fn withdraw(&mut self, id: OutputId) {
        self.cancel_popup_grab();
        let fallback = self.topology.remove(id).unwrap();
        if self.launcher == Some(id) {
            self.launcher = None
        }
        let closing = self
            .layers
            .iter()
            .filter(|l| l.output == id)
            .map(|l| l.role.clone())
            .collect::<Vec<_>>();
        for role in closing {
            let s = role.wl_surface();
            if let Some(o) = self.monitors.get(&id) {
                leave_tree(&o.output, s);
                for (p, _) in PopupManager::popups_for_surface(s) {
                    leave_tree(&o.output, p.wl_surface());
                }
            }
            self.dismiss_descendants(s);
            role.send_close();
        }
        self.layers.retain(|l| l.output != id);
        let ids = self.windows.members_on(Some(id));
        for w in ids {
            self.move_to(w, fallback);
        }
        if let Some(p) = self.monitors.remove(&id) {
            self.display_handle.remove_global::<Self>(p.global);
        }
        self.update_layer_focus();
    }
    pub(super) fn move_to(&mut self, w: WindowId, to: Option<OutputId>) {
        let old = self.windows.output(w).unwrap();
        let surfaces = self
            .roles
            .get(&w)
            .map(|r| {
                let root = r.top.wl_surface();
                std::iter::once(root.clone())
                    .chain(PopupManager::popups_for_surface(root).map(|p| p.0.wl_surface().clone()))
                    .filter(mapped)
                    .collect::<Vec<_>>()
            })
            .unwrap_or_default();
        self.cancel_drag(w);
        for s in &surfaces {
            if let Some(o) = old.and_then(|i| self.monitors.get(&i)) {
                leave_tree(&o.output, s);
            }
        }
        let area = to
            .and_then(|i| self.topology.get(i).ok())
            .map(|m| m.work)
            .unwrap_or(Rect {
                x: 0,
                y: 0,
                width: 1,
                height: 1,
            });
        self.windows.assign(w, to, area).unwrap();
        if let Some(i) = to {
            for s in &surfaces {
                self.enter_output(i, s);
            }
            self.area_changed(i);
        }
        self.layout_dirty = true;
        self.dirty = true;
    }
    pub(super) fn enter_output(&self, id: OutputId, s: &WlSurface) {
        if let Some(o) = self.monitors.get(&id) {
            smithay::desktop::utils::with_surfaces_surface_tree(s, |surface, d| {
                o.output.enter(surface);
                smithay::wayland::compositor::send_surface_state(
                    surface,
                    d,
                    o.output.current_scale().integer_scale(),
                    o.output.current_transform(),
                );
            });
        }
    }
    pub(super) fn area_changed(&mut self, id: OutputId) {
        let m = self.topology.get(id).unwrap();
        for (&w, r) in &self.roles {
            if self.windows.output(w) != Ok(Some(id)) {
                continue;
            }
            self.windows.assign(w, Some(id), m.work).unwrap();
            let mode = self.windows.placement(w).unwrap().requested;
            if !mode.floating() && self.windows.get(w).unwrap().0 == WindowState::Mapped {
                let area = if mode.fullscreen { m.local() } else { m.work };
                r.top.with_pending_state(|s| {
                    s.size = Some((area.width as i32, area.height as i32).into())
                });
                r.top.send_pending_configure();
            }
            self.reactive_popups(r.top.wl_surface());
        }
        self.layout_dirty = true;
        self.dirty = true;
    }
    pub(super) fn monitor(&self, id: WindowId) -> Option<&aurora_core::output::Monitor> {
        self.topology.get(self.windows.output(id).ok()??).ok()
    }
}

pub(super) fn leave_tree(o: &Output, s: &WlSurface) {
    smithay::desktop::utils::with_surfaces_surface_tree(s, |surface, _| o.leave(surface));
}
