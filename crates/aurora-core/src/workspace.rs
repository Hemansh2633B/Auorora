//! Persistent numbered workspaces. Order is admission order, never z-order.
use crate::{
    desktop::WindowId,
    layout::{Layout, Settings},
};
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct WorkspaceId(pub u8);
#[derive(Clone, Debug)]
pub struct Workspace {
    pub id: WorkspaceId,
    pub name: String,
    pub layout: Layout,
    pub settings: Settings,
    pub(crate) order: Vec<WindowId>,
}
impl Workspace {
    pub(crate) fn new(id: WorkspaceId, settings: Settings) -> Self {
        Self {
            id,
            name: id.0.to_string(),
            layout: settings.default_layout,
            settings,
            order: vec![],
        }
    }
    pub fn members(&self) -> &[WindowId] {
        &self.order
    }
}
