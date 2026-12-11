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

// Smithay 0.7 delegates focus policy for selection writes, but its request
// handlers ignore set_selection.serial. Keep its transfer/offer implementation
// and validate the input evidence before forwarding only the device requests.
use smithay::reexports::{
    wayland_protocols::wp::primary_selection::zv1::server::{
        zwp_primary_selection_device_manager_v1::ZwpPrimarySelectionDeviceManagerV1 as PrimaryManager,
        zwp_primary_selection_device_v1::{
            Request as PrimaryRequest, ZwpPrimarySelectionDeviceV1 as Primary,
        },
        zwp_primary_selection_source_v1::ZwpPrimarySelectionSourceV1 as PrimarySource,
    },
    wayland_server::{
        delegate_dispatch, delegate_global_dispatch,
        protocol::{
            wl_data_device::{Request, WlDataDevice},
            wl_data_device_manager::WlDataDeviceManager,
        },
        Client, DataInit, Dispatch, DisplayHandle,
    },
};
use smithay::wayland::selection::{
    data_device::{DataDeviceUserData, DataSourceUserData},
    primary_selection::{
        PrimaryDeviceManagerGlobalData, PrimaryDeviceUserData, PrimarySourceUserData,
    },
};
impl AppState {
    pub(super) fn remember_serial(&mut self, focus: Option<WlSurface>, serial: Serial) {
        if let Some(surface) = focus {
            if self.selection_serials.len() == 32 {
                self.selection_serials.pop_front();
            }
            self.selection_serials
                .push_back((surface, serial, std::time::Instant::now()));
        }
    }
    fn allows_selection(&self, client: &Client, serial: u32) -> bool {
        let serial = Serial::from(serial);
        let owns = |s: &WlSurface| s.client().is_some_and(|c| c.id() == client.id());
        self.host_focused
            && self.keyboard.current_focus().as_ref().is_some_and(owns)
            && (self.keyboard.last_enter() == Some(serial)
                || self
                    .selection_serials
                    .iter()
                    .any(|(s, n, t)| *n == serial && t.elapsed().as_secs() < 60 && owns(s)))
    }
}
delegate_global_dispatch!(AppState:[WlDataDeviceManager:()]=>DataDeviceState);
delegate_dispatch!(AppState:[WlDataDeviceManager:()]=>DataDeviceState);
delegate_dispatch!(AppState:[WlDataSource:DataSourceUserData]=>DataDeviceState);
impl Dispatch<WlDataDevice, DataDeviceUserData> for AppState {
    fn request(
        state: &mut Self,
        client: &Client,
        device: &WlDataDevice,
        req: Request,
        data: &DataDeviceUserData,
        dh: &DisplayHandle,
        init: &mut DataInit<'_, Self>,
    ) {
        match &req {
            Request::SetSelection { serial, .. } if !state.allows_selection(client, *serial) => {
                return
            }
            Request::StartDrag { origin, serial, .. } => {
                let ptr = &state.pointer;
                if !state.host_focused
                    || !ptr.has_grab((*serial).into())
                    || !ptr
                        .grab_start_data()
                        .and_then(|v| v.focus)
                        .is_some_and(|(s, _)| {
                            s == *origin && s.client().is_some_and(|c| c.id() == client.id())
                        })
                {
                    return;
                }
            }
            _ => (),
        }
        <DataDeviceState as Dispatch<WlDataDevice, DataDeviceUserData, Self>>::request(
            state, client, device, req, data, dh, init,
        );
    }
}
delegate_global_dispatch!(AppState:[PrimaryManager:PrimaryDeviceManagerGlobalData]=>PrimarySelectionState);
delegate_dispatch!(AppState:[PrimaryManager:()]=>PrimarySelectionState);
delegate_dispatch!(AppState:[PrimarySource:PrimarySourceUserData]=>PrimarySelectionState);
impl Dispatch<Primary, PrimaryDeviceUserData> for AppState {
    fn request(
        state: &mut Self,
        client: &Client,
        device: &Primary,
        req: PrimaryRequest,
        data: &PrimaryDeviceUserData,
        dh: &DisplayHandle,
        init: &mut DataInit<'_, Self>,
    ) {
        if matches!(&req,PrimaryRequest::SetSelection{serial,..} if !state.allows_selection(client,*serial))
        {
            return;
        }
        <PrimarySelectionState as Dispatch<Primary, PrimaryDeviceUserData, Self>>::request(
            state, client, device, req, data, dh, init,
        );
    }
}
