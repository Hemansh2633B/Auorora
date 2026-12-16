//! Window lifecycle, workspace membership, geometry and focus, independent of Wayland.

use crate::floating::Placement;
use crate::output::OutputId;
use crate::{
    layout::{self, Layout, Settings},
    workspace::{Workspace, WorkspaceId},
};
use std::collections::BTreeMap;
use thiserror::Error;

/// Integer logical-pixel rectangle.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Rect {
    /// Left edge.
    pub x: i32,
    /// Top edge.
    pub y: i32,
    /// Width.
    pub width: u32,
    /// Height.
    pub height: u32,
}

impl Rect {
    pub(crate) fn constrain_origin(&mut self, output: (u32, u32)) {
        let edge = |length: u32, content| {
            i32::try_from(length.saturating_sub(content)).unwrap_or(i32::MAX)
        };
        self.x = self.x.clamp(0, edge(output.0, self.width));
        self.y = self.y.clamp(0, edge(output.1, self.height));
    }
    /// Place a client in a deterministic cascading stack while keeping it on-screen.
    #[must_use]
    pub fn floating(index: usize, window: (u32, u32), output: (u32, u32)) -> Self {
        let width = window.0.clamp(1, output.0.max(1));
        let height = window.1.clamp(1, output.1.max(1));
        let inset = i32::try_from(index.saturating_mul(32)).unwrap_or(i32::MAX);
        let max_x = i32::try_from(output.0.saturating_sub(width)).unwrap_or(i32::MAX);
        let max_y = i32::try_from(output.1.saturating_sub(height)).unwrap_or(i32::MAX);
        Self {
            x: (32_i32.saturating_add(inset)).min(max_x.max(0)),
            y: (32_i32.saturating_add(inset)).min(max_y.max(0)),
            width,
            height,
        }
    }
}

/// Stable identity for a managed window in the pure policy model.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct WindowId(u64);

impl WindowId {
    /// Numeric ID, useful for diagnostics and tests.
    #[must_use]
    pub const fn get(self) -> u64 {
        self.0
    }
}

/// Lifecycle state independent of Wayland protocol objects.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WindowState {
    /// Role exists; no initial configure has been acknowledged.
    Created,
    /// Ready for the first content commit.
    Configured,
    /// Explicit null-buffer commit; remapping requires another handshake.
    Unmapped,
    /// Has committed content; workspace and layout determine scene visibility.
    Mapped,
}

/// Invalid transition or a reference to an unknown window.
#[derive(Clone, Copy, Debug, Error, PartialEq, Eq)]
pub enum WindowError {
    #[error("invalid layout settings")]
    InvalidSettings,
    #[error("unknown workspace")]
    UnknownWorkspace,
    #[error("workspace is active or contains windows")]
    WorkspaceInUse,
    /// Registration would exceed the window or identity limit.
    #[error("window limit reached")]
    LimitReached,
    /// The ID is not present in this manager.
    #[error("unknown window")]
    UnknownWindow,
    /// The requested operation is not valid from the current state.
    #[error("invalid window state transition")]
    InvalidTransition,
}

#[derive(Clone, Debug)]
struct Window {
    output: Option<OutputId>,
    id: WindowId,
    state: WindowState,
    geometry: Rect,
    placement: Placement,
    workspace: WorkspaceId,
    snap: Option<crate::snap::Snap>,
    exception: bool,
    slot: Option<Rect>,
    floating: Option<Rect>,
    hidden: bool,
    minimized: bool,
    batch_minimized: bool,
}

/// Bounded role registry in back-to-front stacking order. Workspace order is separate.
#[derive(Clone, Debug)]
pub struct WindowManager {
    limit: usize,
    next_id: u64,
    windows: Vec<Window>,
    spaces: BTreeMap<WorkspaceId, Workspace>,
    active: WorkspaceId,
    previous: Option<WorkspaceId>,
    peeking: bool,
}

impl WindowManager {
    /// Create an empty stack with a hard limit on registered roles (including unmapped ones).
    pub fn new(limit: usize) -> Self {
        Self::with_settings(limit, Settings::default())
    }
    pub fn with_settings(limit: usize, s: Settings) -> Self {
        assert!(s.valid());
        Self {
            limit,
            next_id: 0,
            windows: Vec::new(),
            spaces: (1..=s.default_workspace_count)
                .map(|i| (WorkspaceId(i), Workspace::new(WorkspaceId(i), s)))
                .collect(),
            active: WorkspaceId(1),
            previous: None,
            peeking: false,
        }
    }

    /// Register a role without making it visible.
    pub fn create(&mut self, geometry: Rect) -> Result<WindowId, WindowError> {
        self.create_on(geometry, Some(OutputId(1)))
    }
    pub fn create_on(
        &mut self,
        geometry: Rect,
        output: Option<OutputId>,
    ) -> Result<WindowId, WindowError> {
        if self.windows.len() >= self.limit {
            return Err(WindowError::LimitReached);
        }
        self.next_id = self
            .next_id
            .checked_add(1)
            .ok_or(WindowError::LimitReached)?;
        let id = WindowId(self.next_id);
        self.spaces.get_mut(&self.active).unwrap().order.push(id);
        self.windows.push(Window {
            output,
            workspace: self.active,
            snap: None,
            exception: false,
            hidden: false,
            minimized: false,
            batch_minimized: false,
            slot: None,
            floating: None,
            id,
            state: WindowState::Created,
            placement: Placement::default(),
            geometry,
        });
        Ok(id)
    }

    /// Record acknowledgment of the initial configure for this mapping cycle.
    pub fn configure(&mut self, id: WindowId) -> Result<(), WindowError> {
        let index = self.index(id)?;
        if !matches!(
            self.windows[index].state,
            WindowState::Created | WindowState::Unmapped
        ) {
            return Err(WindowError::InvalidTransition);
        }
        self.windows[index].state = WindowState::Configured;
        Ok(())
    }

    /// First content commit raises and focuses; subsequent commits do not steal focus.
    pub fn map(&mut self, id: WindowId) -> Result<(), WindowError> {
        let index = self.index(id)?;
        match self.windows[index].state {
            WindowState::Configured => {
                if self.windows[index].workspace == self.active
                    && self.windows[index].output.is_some()
                {
                    self.peeking = false;
                }
                self.windows[index].state = WindowState::Mapped;
                self.raise(id)
            }
            WindowState::Mapped => Ok(()),
            _ => Err(WindowError::InvalidTransition),
        }
    }

    /// Focus a visible window and raise it above the other windows.
    pub fn focus(&mut self, id: WindowId) -> Result<(), WindowError> {
        let index = self.index(id)?;
        if self.windows[index].state != WindowState::Mapped {
            return Err(WindowError::InvalidTransition);
        }
        if self.windows[index].workspace != self.active {
            return Err(WindowError::InvalidTransition);
        }
        self.peeking = false;
        self.windows[index].minimized = false;
        self.windows[index].batch_minimized = false;
        self.raise(id)
    }
    pub fn minimized(&self, id: WindowId) -> bool {
        self.index(id).is_ok_and(|i| self.windows[i].minimized)
    }
    pub fn minimize(&mut self, id: WindowId) -> Result<(), WindowError> {
        let i = self.index(id)?;
        if self.windows[i].state != WindowState::Mapped {
            return Err(WindowError::InvalidTransition);
        }
        self.windows[i].minimized = true;
        self.windows[i].batch_minimized = false;
        Ok(())
    }
    /// Toggle only windows this action hid on the active workspace. Keep the
    /// stacking order, and never resurrect a manually minimized or closed role.
    pub fn toggle_minimize_all(&mut self) {
        self.peeking = false;
        let ws = self.active;
        let restore = self
            .windows
            .iter()
            .any(|w| w.workspace == ws && w.batch_minimized);
        for w in self
            .windows
            .iter_mut()
            .filter(|w| w.workspace == ws && w.state == WindowState::Mapped)
        {
            if restore {
                if w.batch_minimized {
                    w.batch_minimized = false;
                    w.minimized = false;
                }
            } else if w.output.is_some() && !w.minimized {
                w.batch_minimized = true;
                w.minimized = true;
            }
        }
    }
    /// A scene and focus filter, not a change to the stack, minimized flags or tile slots.
    pub fn peeking(&self) -> bool {
        self.peeking
    }
    pub fn toggle_peek(&mut self) {
        self.peeking = !self.peeking;
    }
    fn raise(&mut self, id: WindowId) -> Result<(), WindowError> {
        let index = self.index(id)?;
        let window = self.windows.remove(index);
        self.windows.push(window);

        Ok(())
    }

    /// Hide the window and fall back to the next visible window in stacking order.
    pub fn unmap(&mut self, id: WindowId) -> Result<(), WindowError> {
        let index = self.index(id)?;
        if self.windows[index].state != WindowState::Mapped {
            return Err(WindowError::InvalidTransition);
        }
        self.windows[index].state = WindowState::Unmapped;
        self.windows[index].placement = Placement::default();
        self.windows[index].slot = None;
        self.windows[index].hidden = false;
        self.windows[index].minimized = false;
        self.windows[index].batch_minimized = false;
        self.windows[index].snap = None;
        if let Some(r) = self.windows[index].floating.take() {
            self.windows[index].geometry = r;
        }
        Ok(())
    }

    /// Destruction is terminal: remove the entry rather than retaining tombstones.
    pub fn close(&mut self, id: WindowId) -> Result<(), WindowError> {
        let index = self.index(id)?;
        let w = self.windows.remove(index);
        self.spaces
            .get_mut(&w.workspace)
            .unwrap()
            .order
            .retain(|v| *v != id);
        Ok(())
    }

    /// Mapped windows from front to back, for rendering and input.
    pub fn visible(&self) -> impl Iterator<Item = (WindowId, Rect)> + '_ {
        self.windows
            .iter()
            .rev()
            .filter(|w| {
                !self.peeking
                    && w.state == WindowState::Mapped
                    && w.workspace == self.active
                    && w.output.is_some()
                    && !w.hidden
                    && !w.minimized
            })
            .map(|w| (w.id, w.geometry))
    }

    /// Frontmost first, including windows occluded by monocle, but never
    /// detached, unmapped, or on another workspace or output.
    pub fn tasks_on(&self, output: OutputId) -> impl Iterator<Item = WindowId> + '_ {
        self.windows
            .iter()
            .rev()
            .filter(move |w| {
                w.output == Some(output)
                    && w.workspace == self.active
                    && w.state == WindowState::Mapped
            })
            .map(|w| w.id)
    }
    /// Stable task membership on every workspace. Parked and unmapped roles
    /// have no actionable overview row. This iterator does not change focus.
    pub fn mapped_tasks(&self) -> impl Iterator<Item = (WorkspaceId, OutputId, WindowId)> + '_ {
        self.windows.iter().filter_map(|w| {
            let out = w.output?;
            (w.state == WindowState::Mapped).then_some((w.workspace, out, w.id))
        })
    }
    /// Update logical surface geometry without changing stacking order or focus.
    pub fn set_geometry(&mut self, id: WindowId, rect: Rect) -> Result<(), WindowError> {
        let index = self.index(id)?;
        self.windows[index].geometry = rect;
        Ok(())
    }

    /// Keep each surface reachable after a host output resize, without pretending its
    /// client-owned buffer shrank or changing the stack.
    pub fn constrain_origins(&mut self, output: (u32, u32)) {
        for window in &mut self.windows {
            if let Some(r) = window.floating.as_mut() {
                r.constrain_origin(output)
            }
            window.geometry.constrain_origin(output);
            window.placement.constrain_restore(output);
        }
    }

    /// Return the currently focused window, if any.
    #[must_use]
    pub fn focused(&self) -> Option<WindowId> {
        if self.peeking {
            return None;
        }
        self.windows
            .iter()
            .rev()
            .find(|w| {
                !w.minimized
                    && w.output.is_some()
                    && w.workspace == self.active
                    && w.state == WindowState::Mapped
            })
            .map(|w| w.id)
    }

    /// Return the state and geometry for an ID.
    pub fn get(&self, id: WindowId) -> Result<(WindowState, Rect), WindowError> {
        let window = &self.windows[self.index(id)?];
        Ok((window.state, window.geometry))
    }

    /// Requested and committed display modes for this mapping cycle.
    pub fn placement(&self, id: WindowId) -> Result<&Placement, WindowError> {
        Ok(&self.windows[self.index(id)?].placement)
    }
    pub fn placement_mut(&mut self, id: WindowId) -> Result<&mut Placement, WindowError> {
        let i = self.index(id)?;
        Ok(&mut self.windows[i].placement)
    }

    pub fn active(&self) -> WorkspaceId {
        self.active
    }
    pub fn workspace(&self, id: WorkspaceId) -> Result<&Workspace, WindowError> {
        self.spaces.get(&id).ok_or(WindowError::UnknownWorkspace)
    }
    pub fn owner(&self, id: WindowId) -> Result<WorkspaceId, WindowError> {
        Ok(self.windows[self.index(id)?].workspace)
    }
    pub fn create_workspace(&mut self, id: WorkspaceId) -> Result<(), WindowError> {
        if !(1..=9).contains(&id.0) {
            return Err(WindowError::UnknownWorkspace);
        }
        let s = self.spaces[&self.active].settings;
        self.spaces
            .entry(id)
            .or_insert_with(|| Workspace::new(id, s));
        Ok(())
    }
    pub fn rename(&mut self, id: WorkspaceId, name: String) -> Result<(), WindowError> {
        self.spaces
            .get_mut(&id)
            .ok_or(WindowError::UnknownWorkspace)?
            .name = name;
        Ok(())
    }
    pub fn remove_workspace(&mut self, id: WorkspaceId) -> Result<(), WindowError> {
        if !self.workspace(id)?.order.is_empty() || id == self.active {
            return Err(WindowError::WorkspaceInUse);
        }
        self.spaces.remove(&id);
        if self.previous == Some(id) {
            self.previous = None
        }
        Ok(())
    }
    pub fn switch(&mut self, id: WorkspaceId) -> Result<(), WindowError> {
        self.workspace(id)?;
        if id != self.active {
            self.peeking = false;
            self.previous = Some(self.active);
            self.active = id;
        }
        Ok(())
    }
    pub fn back(&mut self) {
        if let Some(id) = self.previous {
            let _ = self.switch(id);
        }
    }
    pub fn next_populated(&mut self) {
        let next = self
            .spaces
            .keys()
            .copied()
            .cycle()
            .skip_while(|i| *i != self.active)
            .skip(1)
            .take(self.spaces.len())
            .find(|i| {
                self.windows
                    .iter()
                    .any(|w| w.workspace == *i && w.state == WindowState::Mapped)
            });
        if let Some(i) = next {
            let _ = self.switch(i);
        }
    }
    pub fn transfer(
        &mut self,
        id: WindowId,
        dest: WorkspaceId,
        follow: bool,
    ) -> Result<(), WindowError> {
        self.workspace(dest)?;
        let i = self.index(id)?;
        let from = self.windows[i].workspace;
        if from != dest {
            self.spaces
                .get_mut(&from)
                .unwrap()
                .order
                .retain(|v| *v != id);
            self.spaces.get_mut(&dest).unwrap().order.push(id);
            if self.windows[i].batch_minimized {
                self.windows[i].batch_minimized = false;
                self.windows[i].minimized = false;
            }
            self.windows[i].workspace = dest;
            self.raise(id)?;
        }
        if follow {
            self.switch(dest)?;
            if self.get(id)?.0 == WindowState::Mapped {
                self.focus(id)?;
            }
        }
        Ok(())
    }
    pub fn configure_workspace(
        &mut self,
        id: WorkspaceId,
        layout: Layout,
        settings: Settings,
    ) -> Result<(), WindowError> {
        let ws = self
            .spaces
            .get_mut(&id)
            .ok_or(WindowError::UnknownWorkspace)?;
        if !settings.valid() {
            return Err(WindowError::InvalidSettings);
        }
        ws.settings = settings;
        ws.layout = layout;
        Ok(())
    }
    pub fn focus_position(&mut self, position: usize) -> Result<(), WindowError> {
        let id = self.spaces[&self.active]
            .order
            .iter()
            .copied()
            .filter(|id| self.get(*id).unwrap().0 == WindowState::Mapped)
            .nth(position)
            .ok_or(WindowError::InvalidTransition)?;
        self.focus(id)
    }
    pub fn cycle_layout(&mut self) {
        let ws = self.spaces.get_mut(&self.active).unwrap();
        ws.layout = ws.layout.next();
    }
    pub fn snap(&mut self, id: WindowId, cell: crate::snap::Snap) -> Result<(), WindowError> {
        let i = self.index(id)?;
        let w = &mut self.windows[i];
        if w.state != WindowState::Mapped || !w.placement.requested.floating() {
            return Err(WindowError::InvalidTransition);
        }
        w.snap = (w.snap != Some(cell)).then_some(cell);
        Ok(())
    }
    pub fn toggle_float(&mut self, id: WindowId) -> Result<(), WindowError> {
        let i = self.index(id)?;
        if self.windows[i].snap.take().is_some() {
            self.windows[i].exception = true;
        } else {
            self.windows[i].exception = !self.windows[i].exception;
        }
        Ok(())
    }
    /// Cycle in stable workspace order, not the stacking order changed by
    /// raise(). Detached outputs and destroyed or unmapped roles never qualify.
    pub fn cycle_task(&mut self, out: OutputId, forward: bool) {
        let ids: Vec<_> = self.spaces[&self.active]
            .order
            .iter()
            .copied()
            .filter(|id| {
                self.get(*id).is_ok_and(|(s, _)| s == WindowState::Mapped)
                    && self.output(*id) == Ok(Some(out))
            })
            .collect();
        if ids.is_empty() {
            return;
        }
        let next = self
            .focused()
            .and_then(|f| ids.iter().position(|i| *i == f))
            .map_or(0, |i| {
                (i + if forward { 1 } else { ids.len() - 1 }) % ids.len()
            });
        let _ = self.focus(ids[next]);
    }
    pub fn navigate(&mut self, forward: bool, reorder: bool) {
        let Some(id) = self.focused() else { return };
        let ws = &self.spaces[&self.active];
        let ordered: Vec<_> = ws
            .order
            .iter()
            .copied()
            .filter(|i| self.get(*i).unwrap().0 == WindowState::Mapped)
            .collect();
        let i = ordered.iter().position(|v| *v == id).unwrap();
        let n = ordered.len();
        let other = ordered[(i + if forward { 1 } else { n - 1 }) % n];
        if reorder {
            let ws = self.spaces.get_mut(&self.active).unwrap();
            let a = ws.order.iter().position(|v| *v == id).unwrap();
            let b = ws.order.iter().position(|v| *v == other).unwrap();
            ws.order.swap(a, b);
        } else {
            let _ = self.focus(other);
        }
    }
    /// Once a floating restore configure has reached a content commit, that
    /// content is the next floating snapshot. Older commits must not consume it.
    pub fn finish_restore(&mut self, id: WindowId) -> Result<(), WindowError> {
        let i = self.index(id)?;
        let w = &mut self.windows[i];
        if w.slot.is_none() && w.placement.committed.floating() && w.placement.requested.floating()
        {
            w.floating = None;
        }
        Ok(())
    }
    pub fn slot(&self, id: WindowId) -> Result<Option<Rect>, WindowError> {
        Ok(self.windows[self.index(id)?].slot)
    }
    /// Compute desired cells only on policy changes. Geometry dimensions always
    /// remain the committed dimensions. Return changed placement goals.
    pub fn reflow(&mut self, size: (i32, i32)) -> Vec<(WindowId, Rect)> {
        self.reflow_output(
            OutputId(1),
            Rect {
                x: 0,
                y: 0,
                width: size.0.max(1) as u32,
                height: size.1.max(1) as u32,
            },
        )
    }
    pub fn focused_on(&self, output: OutputId) -> Option<WindowId> {
        if self.peeking {
            return None;
        }
        self.windows
            .iter()
            .rev()
            .find(|w| {
                !w.minimized
                    && w.output == Some(output)
                    && w.workspace == self.active
                    && w.state == WindowState::Mapped
            })
            .map(|w| w.id)
    }
    /// Include inactive and unmapped roles in migration; a disconnected final
    /// output parks its members rather than closing their client resources.
    pub fn members_on(&self, output: Option<OutputId>) -> Vec<WindowId> {
        self.windows
            .iter()
            .filter(|w| w.output == output)
            .map(|w| w.id)
            .collect()
    }
    pub fn output(&self, id: WindowId) -> Result<Option<OutputId>, WindowError> {
        Ok(self.windows[self.index(id)?].output)
    }
    pub fn assign(
        &mut self,
        id: WindowId,
        to: Option<OutputId>,
        work: Rect,
    ) -> Result<(), WindowError> {
        let i = self.index(id)?;
        let w = &mut self.windows[i];
        w.output = to;
        if to.is_none() {
            return Ok(());
        }
        if let Some(r) = w.floating.as_mut() {
            *r = work.fit(*r)
        }
        if let Some(r) = w.placement.saved() {
            w.placement.set_restore(work.fit(r));
        }
        if w.placement.committed.floating() {
            if let Some(slot) = w.slot {
                w.geometry.x = slot.x;
                w.geometry.y = slot.y;
            } else {
                w.geometry = work.fit(w.geometry);
            }
        } else if !w.placement.committed.fullscreen {
            w.geometry.x = work.x;
            w.geometry.y = work.y;
        }
        Ok(())
    }
    pub fn reflow_output(&mut self, output: OutputId, area: Rect) -> Vec<(WindowId, Rect)> {
        let size = (area.width as i32, area.height as i32);
        let ws = &self.spaces[&self.active];
        let layout = ws.layout;
        let settings = ws.settings;
        let ids: Vec<_> = ws
            .order
            .iter()
            .copied()
            .filter(|id| {
                let w = &self.windows[self.index(*id).unwrap()];
                w.output == Some(output)
                    && !w.exception
                    && w.snap.is_none()
                    && w.state == WindowState::Mapped
                    && !w.minimized
            })
            .collect();
        let mono = layout == Layout::Monocle
            || layout == Layout::MasterStack
                && !ids.is_empty()
                && layout::cell(settings, size, ids.len(), 0).is_none();
        let front = self
            .windows
            .iter()
            .rev()
            .find(|w| {
                w.workspace == self.active
                    && w.output == Some(output)
                    && !w.exception
                    && w.snap.is_none()
                    && w.state == WindowState::Mapped
                    && !w.minimized
            })
            .map(|w| w.id);
        let mut changes = Vec::new();
        for w in self.windows.iter_mut().filter(|w| {
            w.workspace == self.active
                && w.output == Some(output)
                && w.state == WindowState::Mapped
                && !w.minimized
        }) {
            let slot = if let Some(snap) = w.snap {
                Some(snap.cell(area.width, area.height))
            } else if layout == Layout::Floating || w.exception {
                None
            } else if mono {
                layout::cell(settings, size, 1, 0)
            } else {
                layout::cell(
                    settings,
                    size,
                    ids.len(),
                    ids.iter().position(|v| *v == w.id).unwrap(),
                )
            };
            let slot = slot.map(|r| Rect {
                x: r.x + area.x,
                y: r.y + area.y,
                ..r
            });
            w.hidden = mono && !w.exception && w.snap.is_none() && Some(w.id) != front;
            if slot != w.slot {
                if w.floating.is_none() {
                    w.floating = Some(w.placement.saved().unwrap_or(w.geometry));
                }
                let r = slot.unwrap_or_else(|| w.floating.unwrap_or(w.geometry));
                w.slot = slot;
                if w.placement.committed.floating() {
                    w.geometry.x = r.x;
                    w.geometry.y = r.y;
                }
                changes.push((w.id, r));
            }
        }
        changes
    }
    fn index(&self, id: WindowId) -> Result<usize, WindowError> {
        self.windows
            .iter()
            .position(|window| window.id == id)
            .ok_or(WindowError::UnknownWindow)
    }
}

#[cfg(test)]
mod tests {
    use super::{Rect, WindowError, WindowManager, WindowState};

    #[test]
    fn task_cycle_is_output_scoped_and_skips_unmapped() {
        use crate::output::OutputId;
        let mut w = WindowManager::new(8);
        let mut ids = vec![];
        for o in [1, 2, 1, 1] {
            let id = w.create_on(Rect::default(), Some(OutputId(o))).unwrap();
            w.configure(id).unwrap();
            w.map(id).unwrap();
            ids.push(id)
        }
        w.unmap(ids[2]).unwrap();
        w.cycle_task(OutputId(1), true);
        assert_eq!(w.focused(), Some(ids[0]));
        w.cycle_task(OutputId(1), false);
        assert_eq!(w.focused(), Some(ids[3]));
        w.close(ids[3]).unwrap();
        w.cycle_task(OutputId(2), true);
        assert_eq!(w.focused(), Some(ids[1]));
    }
    #[test]
    fn floating_placement_cascades_and_clamps_to_output() {
        assert_eq!(
            Rect::floating(0, (400, 300), (800, 600)),
            Rect {
                x: 32,
                y: 32,
                width: 400,
                height: 300
            }
        );
        assert_eq!(
            Rect::floating(30, (900, 700), (800, 600)),
            Rect {
                x: 0,
                y: 0,
                width: 800,
                height: 600
            }
        );
    }

    #[test]
    fn peek_preserves_task_order_geometry_and_minimized_state() {
        use crate::output::OutputId;
        let mut m = WindowManager::new(4);
        let mut ids = Vec::new();
        for out in [1, 2, 2] {
            let id = m.create_on(Rect::default(), Some(OutputId(out))).unwrap();
            m.configure(id).unwrap();
            m.map(id).unwrap();
            ids.push(id);
        }
        m.minimize(ids[1]).unwrap();
        let before: Vec<_> = m.visible().collect();
        let tasks: Vec<_> = m.mapped_tasks().collect();
        m.toggle_peek();
        assert_eq!(m.focused(), None);
        assert_eq!(m.focused_on(OutputId(1)), None);
        assert_eq!(m.visible().count(), 0);
        assert_eq!(m.mapped_tasks().collect::<Vec<_>>(), tasks);
        m.map(ids[2]).unwrap(); // ordinary content commits are not new windows
        assert!(m.peeking());
        m.toggle_peek();
        assert_eq!(m.visible().collect::<Vec<_>>(), before);
        assert!(m.minimized(ids[1]));
        assert_eq!(m.focused(), Some(ids[2]));
        m.toggle_peek();
        m.close(ids[2]).unwrap();
        m.toggle_peek();
        assert_eq!(m.focused(), Some(ids[0]));
        m.toggle_peek();
        m.focus(ids[1]).unwrap();
        assert!(!m.peeking());
        assert_eq!(m.focused(), Some(ids[1]));
    }
    #[test]
    fn minimized_content_remains_mapped_and_restorable() {
        use crate::output::OutputId;
        let mut m = WindowManager::new(2);
        let id = m.create(Rect::default()).unwrap();
        m.configure(id).unwrap();
        m.map(id).unwrap();
        m.minimize(id).unwrap();
        m.map(id).unwrap();
        m.reflow((640, 480));
        assert_eq!(m.get(id).unwrap().0, WindowState::Mapped);
        assert!(m.visible().next().is_none());
        assert_eq!(m.focused(), None);
        assert_eq!(m.tasks_on(OutputId(1)).next(), Some(id));
        m.cycle_task(OutputId(1), true);
        assert!(!m.minimized(id));
        assert_eq!(m.focused(), Some(id));
        m.minimize(id).unwrap();
        m.unmap(id).unwrap();
        assert!(!m.minimized(id));
    }
    #[test]
    fn map_focus_unmap_and_close_preserve_single_focus() {
        let mut manager = WindowManager::new(2);
        let first = manager.create(Rect::default()).unwrap();
        let second = manager
            .create(Rect {
                x: 32,
                y: 32,
                width: 100,
                height: 100,
            })
            .unwrap();
        assert_eq!(
            manager.create(Rect::default()),
            Err(WindowError::LimitReached)
        );
        assert_eq!(manager.map(first), Err(WindowError::InvalidTransition));
        manager.configure(first).unwrap();
        manager.configure(second).unwrap();
        manager.map(first).unwrap();
        manager.map(second).unwrap();
        assert_eq!(manager.focused(), Some(second));
        assert_eq!(manager.get(first).unwrap().0, WindowState::Mapped);

        manager.map(first).unwrap();
        assert_eq!(manager.focused(), Some(second));
        manager.focus(first).unwrap();
        assert_eq!(manager.visible().next().unwrap().0, first);
        manager.focus(second).unwrap();
        manager.unmap(second).unwrap();
        assert_eq!(manager.map(second), Err(WindowError::InvalidTransition));
        assert_eq!(manager.focused(), Some(first));
        assert_eq!(manager.get(second).unwrap().0, WindowState::Unmapped);
        manager.close(first).unwrap();
        assert_eq!(manager.focused(), None);
        assert_eq!(manager.get(first), Err(WindowError::UnknownWindow));
    }

    #[test]
    fn remap_reuses_identity_but_replacement_does_not() {
        let mut manager = WindowManager::new(1);
        let id = manager.create(Rect::default()).unwrap();
        assert_eq!(manager.get(id).unwrap().0, WindowState::Created);
        manager.configure(id).unwrap();
        assert_eq!(manager.get(id).unwrap().0, WindowState::Configured);
        assert_eq!(manager.focus(id), Err(WindowError::InvalidTransition));
        manager.map(id).unwrap();
        manager.unmap(id).unwrap();
        assert!(manager.visible().next().is_none());
        manager.configure(id).unwrap();
        manager.map(id).unwrap();
        let geometry = Rect {
            x: 70,
            y: 80,
            width: 50,
            height: 120,
        };
        manager.set_geometry(id, geometry).unwrap();
        manager.constrain_origins((100, 100));
        assert_eq!(
            manager.get(id).unwrap().1,
            Rect {
                x: 50,
                y: 0,
                ..geometry
            }
        );
        manager.close(id).unwrap();
        let replacement = manager.create(geometry).unwrap();
        assert_ne!(id, replacement);
        assert_eq!(manager.close(id), Err(WindowError::UnknownWindow));
        assert_eq!(
            manager.set_geometry(id, geometry),
            Err(WindowError::UnknownWindow)
        );
    }

    #[test]
    fn unmapped_window_cannot_be_focused() {
        let mut manager = WindowManager::new(2);
        let id = manager.create(Rect::default()).unwrap();
        assert_eq!(manager.focus(id), Err(WindowError::InvalidTransition));
    }
}

#[cfg(test)]
mod workspace_tests {
    use super::*;
    fn add(w: &mut WindowManager) -> WindowId {
        let id = w.create(Rect::floating(0, (140, 90), (900, 700))).unwrap();
        w.configure(id).unwrap();
        w.map(id).unwrap();
        id
    }
    #[test]
    fn transfers_preserve_identity_focus_and_membership() {
        let mut w = WindowManager::new(3);
        let a = add(&mut w);
        let b = add(&mut w);
        for i in 2..=9 {
            w.switch(WorkspaceId(i)).unwrap();
            assert_eq!(w.focused(), None);
            assert_eq!(w.visible().count(), 0)
        }
        w.switch(WorkspaceId(1)).unwrap();
        assert_eq!(w.focused(), Some(b));
        w.transfer(b, WorkspaceId(3), false).unwrap();
        assert_eq!(w.focused(), Some(a));
        w.next_populated();
        assert_eq!(w.focused(), Some(b));
        w.back();
        w.transfer(a, WorkspaceId(3), true).unwrap();
        assert_eq!(w.focused(), Some(a));
        w.switch(WorkspaceId(9)).unwrap();
        w.unmap(b).unwrap();
        w.close(a).unwrap();
        assert!(w.workspace(WorkspaceId(3)).unwrap().members() == [b]);
        assert_eq!(
            w.remove_workspace(WorkspaceId(3)),
            Err(WindowError::WorkspaceInUse)
        );
        w.configure(b).unwrap();
        w.map(b).unwrap();
        assert!(w.visible().next().is_none());
        w.switch(WorkspaceId(3)).unwrap();
        assert_eq!(w.focused(), Some(b));
        w.remove_workspace(WorkspaceId(1)).unwrap();
        assert_eq!(w.switch(WorkspaceId(1)), Err(WindowError::UnknownWorkspace));
        w.create_workspace(WorkspaceId(1)).unwrap();
        w.rename(WorkspaceId(1), "code".into()).unwrap();
        assert_eq!(w.workspace(WorkspaceId(1)).unwrap().name, "code");
    }
    #[test]
    fn tiny_output_falls_back_and_multiple_masters_partition() {
        let mut w = WindowManager::new(5);
        let ids: Vec<_> = (0..5).map(|_| add(&mut w)).collect();
        let s = Settings {
            master_count: 2,
            ..Default::default()
        };
        w.configure_workspace(WorkspaceId(1), Layout::MasterStack, s)
            .unwrap();
        w.reflow((1, 1));
        assert_eq!(w.visible().count(), 1);
        w.focus_position(0).unwrap();
        w.reflow((1, 1));
        assert_eq!(w.visible().next().unwrap().0, ids[0]);
        w.reflow((901, 701));
        assert_eq!(w.visible().count(), 5);
        let rs: Vec<_> = ids.iter().map(|id| w.slot(*id).unwrap().unwrap()).collect();
        assert_eq!(rs[0].x, rs[1].x);
        assert!(rs[1].y > rs[0].y);
        assert_eq!(rs[2].y, rs[0].y);
        assert!(rs[2].x > rs[0].x);
    }
    #[test]
    fn rapid_layout_changes_do_not_snapshot_unrestored_tile_content() {
        let mut w = WindowManager::new(1);
        let id = add(&mut w);
        let original = w.get(id).unwrap().1;
        let size = (900, 700);
        w.cycle_layout();
        w.reflow(size);
        w.set_geometry(id, w.slot(id).unwrap().unwrap()).unwrap();
        for _ in 0..2 {
            w.cycle_layout();
            w.reflow(size);
        }
        w.cycle_layout();
        w.reflow(size);
        w.cycle_layout();
        w.reflow(size);
        w.cycle_layout();
        assert_eq!(w.reflow(size), vec![(id, original)]);
    }
    #[test]
    fn outputs_partition_and_retire_without_losing_members() {
        use crate::output::Topology;
        let area = Rect {
            x: 0,
            y: 0,
            width: 640,
            height: 480,
        };
        let mut t = Topology::default();
        let a = t.register("left".into(), area, 1).unwrap();
        let b = t
            .register("right".into(), Rect { x: 640, ..area }, 1)
            .unwrap();
        let mut w = WindowManager::new(4);
        let first = add(&mut w);
        let second = add(&mut w);
        w.assign(second, Some(b), area).unwrap();
        w.cycle_layout();
        let reserved = Rect {
            y: 30,
            height: 450,
            ..area
        };
        w.reflow_output(a, area);
        w.reflow_output(b, reserved);
        assert_eq!(w.focused_on(a), Some(first));
        assert_eq!(
            w.slot(first).unwrap().unwrap().width,
            w.slot(second).unwrap().unwrap().width
        );
        assert_eq!(w.slot(second).unwrap().unwrap().y, 42);
        w.transfer(second, WorkspaceId(2), false).unwrap();
        let fallback = t.remove(b).unwrap();
        for id in w.members_on(Some(b)) {
            w.assign(id, fallback, area).unwrap();
        }
        assert_eq!(w.owner(second).unwrap(), WorkspaceId(2));
        let fallback = t.remove(a).unwrap();
        for id in w.members_on(Some(a)) {
            w.assign(id, fallback, area).unwrap();
        }
        assert_eq!(w.focused(), None);
        assert_eq!(w.members_on(None).len(), 2);
    }
    #[test]
    fn stable_tiles_and_floating_restore() {
        let mut w = WindowManager::new(5);
        w.cycle_layout();
        let ids: Vec<_> = (0..5).map(|_| add(&mut w)).collect();
        let size = (900, 700);
        let initial = w.get(ids[0]).unwrap().1;
        assert_eq!(w.reflow(size).len(), 5);
        let master = w.slot(ids[0]).unwrap();
        w.focus(ids[0]).unwrap();
        assert!(w.reflow(size).is_empty());
        w.unmap(ids[2]).unwrap();
        w.reflow(size);
        assert_eq!(w.slot(ids[0]).unwrap(), master);
        w.close(ids[0]).unwrap();
        w.reflow(size);
        assert_eq!(w.slot(ids[1]).unwrap(), master);
        w.toggle_float(ids[4]).unwrap();
        w.reflow(size);
        assert!(w.slot(ids[4]).unwrap().is_none());
        assert_eq!(w.get(ids[4]).unwrap().1, initial);
        w.toggle_float(ids[4]).unwrap();
        w.cycle_layout();
        w.reflow(size);
        assert_eq!(w.visible().count(), 1);
        w.navigate(true, false);
        w.reflow(size);
        assert_eq!(w.visible().next().unwrap().0, w.focused().unwrap());
        w.cycle_layout();
        w.reflow(size);
        assert_eq!(w.visible().count(), 3);
        assert!(w.visible().all(|(_, r)| r == initial));
    }
}
