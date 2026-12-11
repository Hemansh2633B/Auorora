//! Pure floating placement and lifecycle policy, independent of Wayland objects.

use crate::floating::Placement;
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
    /// Mapped and visible; focus is tracked independently.
    Mapped,
}

/// Invalid transition or a reference to an unknown window.
#[derive(Clone, Copy, Debug, Error, PartialEq, Eq)]
pub enum WindowError {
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
    id: WindowId,
    state: WindowState,
    geometry: Rect,
    placement: Placement,
}

/// Basic focus and map/unmap policy used for unit-testable window transitions.
#[derive(Clone, Debug)]
pub struct WindowManager {
    limit: usize,
    next_id: u64,
    windows: Vec<Window>,
    focused: Option<WindowId>,
}

impl WindowManager {
    /// Create an empty stack with a hard limit on registered roles (including unmapped ones).
    pub fn new(limit: usize) -> Self {
        Self {
            limit,
            next_id: 0,
            windows: Vec::new(),
            focused: None,
        }
    }

    /// Register a role without making it visible.
    pub fn create(&mut self, geometry: Rect) -> Result<WindowId, WindowError> {
        if self.windows.len() >= self.limit {
            return Err(WindowError::LimitReached);
        }
        self.next_id = self
            .next_id
            .checked_add(1)
            .ok_or(WindowError::LimitReached)?;
        let id = WindowId(self.next_id);
        self.windows.push(Window {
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
                self.windows[index].state = WindowState::Mapped;
                self.focus(id)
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
        let window = self.windows.remove(index);
        self.windows.push(window);
        self.focused = Some(id);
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
        self.restore_focus(id);
        Ok(())
    }

    /// Destruction is terminal: remove the entry rather than retaining tombstones.
    pub fn close(&mut self, id: WindowId) -> Result<(), WindowError> {
        let index = self.index(id)?;
        self.windows.remove(index);
        self.restore_focus(id);
        Ok(())
    }

    fn restore_focus(&mut self, removed: WindowId) {
        if self.focused == Some(removed) {
            let next = self.visible().next().map(|(id, _)| id);
            self.focused = next;
        }
    }

    /// Mapped windows from front to back, for rendering and input.
    pub fn visible(&self) -> impl Iterator<Item = (WindowId, Rect)> + '_ {
        self.windows
            .iter()
            .rev()
            .filter(|w| w.state == WindowState::Mapped)
            .map(|w| (w.id, w.geometry))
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
            window.geometry.constrain_origin(output);
            window.placement.constrain_restore(output);
        }
    }

    /// Return the currently focused window, if any.
    #[must_use]
    pub const fn focused(&self) -> Option<WindowId> {
        self.focused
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
