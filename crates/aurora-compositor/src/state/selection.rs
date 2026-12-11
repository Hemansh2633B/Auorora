//! Client-owned transfers. The compositor routes offers, not their contents.
use super::AppState;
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

impl ClientDndGrabHandler for AppState {}
impl ServerDndGrabHandler for AppState {}
smithay::delegate_data_device!(AppState);
smithay::delegate_primary_selection!(AppState);
