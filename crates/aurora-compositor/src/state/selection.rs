//! Client-owned transfers. The compositor routes offers, not their contents.
use super::{AppState, MotionEvent, Resource, Scene, Seat, Serial, WlSurface};
use smithay::reexports::wayland_server::protocol::wl_data_source::WlDataSource;
use smithay::wayland::selection::{
    data_device::{ClientDndGrabHandler, DataDeviceHandler, DataDeviceState, ServerDndGrabHandler},
    primary_selection::{PrimarySelectionHandler, PrimarySelectionState},
    SelectionHandler,
};

impl SelectionHandler for AppState {
    type SelectionUserData = ();
}

impl DataDeviceHandler for AppState {
    fn data_device_state(&self) -> &DataDeviceState {
        &self.data_device
    }
}

impl PrimarySelectionHandler for AppState {
    fn primary_selection_state(&self) -> &PrimarySelectionState {
        &self.primary_selection
    }
}

impl ClientDndGrabHandler for AppState {
    fn started(&mut self, _: Option<WlDataSource>, icon: Option<WlSurface>, _: Seat<Self>) {
        self.drag_icon = icon;
        self.client_drag = true;
        self.dirty = true;
    }
    fn dropped(&mut self, _: Option<WlSurface>, _: bool, _: Seat<Self>) {
        self.drag_icon = None;
        self.client_drag = false;
        self.dirty = true;
    }
}
impl AppState {
    pub fn render_scene(&self) -> Vec<Scene> {
        let mut scene = self.scene();
        if let Some(icon) = self.drag_icon.as_ref().filter(|s| s.is_alive()) {
            let pos = self.pointer.current_location().to_i32_round();
            for (id, m) in self.topology.iter() {
                scene.insert(0, (None, id, icon.clone(), pos, m.bounds));
            }
        }
        scene
    }
    pub(super) fn cancel_client_drag(&mut self, serial: Serial) {
        if self.client_drag {
            let pointer = self.pointer.clone();
            let time = self.pointer_time.unwrap_or(0);
            let location = pointer.current_location();
            pointer.motion(
                self,
                None,
                &MotionEvent {
                    location,
                    time,
                    serial,
                },
            );
            pointer.unset_grab(self, serial, time);
            pointer.frame(self);
            self.client_drag = false;
            self.drag_icon = None;
            self.dirty = true;
        }
    }
}
impl ServerDndGrabHandler for AppState {}
smithay::delegate_data_device!(AppState);
smithay::delegate_primary_selection!(AppState);
