//! Pure floating placement and lifecycle policy, independent of Wayland objects.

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
    /// Created but not yet mapped with client content.
    Unmapped,
    /// Mapped and visible but not focused.
    Mapped,
    /// The active keyboard-focused mapped window.
    Focused,
}

/// Invalid transition or a reference to an unknown window.
#[derive(Clone, Copy, Debug, Error, PartialEq, Eq)]
pub enum WindowError {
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
}

/// Basic focus and map/unmap policy used for unit-testable window transitions.
#[derive(Clone, Debug, Default)]
pub struct WindowManager {
    next_id: u64,
    windows: Vec<Window>,
    focused: Option<WindowId>,
}

impl WindowManager {
    /// Register a newly-created, initially unmapped application window.
    pub fn create(&mut self, geometry: Rect) -> WindowId {
        self.next_id = self.next_id.saturating_add(1);
        let id = WindowId(self.next_id);
        self.windows.push(Window {
            id,
            state: WindowState::Unmapped,
            geometry,
        });
        id
    }

    /// Map a created/unmapped window and give it focus.
    pub fn map(&mut self, id: WindowId) -> Result<(), WindowError> {
        let index = self.index(id)?;
        if self.windows[index].state == WindowState::Focused {
            return Ok(());
        }
        if self.windows[index].state == WindowState::Mapped {
            return self.focus(id);
        }
        self.windows[index].state = WindowState::Mapped;
        self.focus(id)
    }

    /// Focus a mapped window, moving focus away from the previous window.
    pub fn focus(&mut self, id: WindowId) -> Result<(), WindowError> {
        let index = self.index(id)?;
        if self.windows[index].state == WindowState::Unmapped {
            return Err(WindowError::InvalidTransition);
        }
        if let Some(previous) = self.focused.take() {
            if let Ok(previous_index) = self.index(previous) {
                self.windows[previous_index].state = WindowState::Mapped;
            }
        }
        self.windows[index].state = WindowState::Focused;
        self.focused = Some(id);
        Ok(())
    }

    /// Unmap a window. If it had focus, focus the most recently registered mapped window.
    pub fn unmap(&mut self, id: WindowId) -> Result<(), WindowError> {
        let index = self.index(id)?;
        if self.windows[index].state == WindowState::Unmapped {
            return Ok(());
        }
        let was_focused = self.focused == Some(id);
        self.windows[index].state = WindowState::Unmapped;
        if was_focused {
            self.focused = None;
            if let Some(next) = self
                .windows
                .iter()
                .rev()
                .find(|window| window.id != id && window.state == WindowState::Mapped)
                .map(|window| window.id)
            {
                self.focus(next)?;
            }
        }
        Ok(())
    }

    /// Close and remove a window from management.
    pub fn close(&mut self, id: WindowId) -> Result<(), WindowError> {
        let index = self.index(id)?;
        let was_focused = self.focused == Some(id);
        self.windows.remove(index);
        if was_focused {
            self.focused = None;
            if let Some(next) = self
                .windows
                .iter()
                .rev()
                .find(|window| window.state == WindowState::Mapped)
                .map(|window| window.id)
            {
                self.focus(next)?;
            }
        }
        Ok(())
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
        let mut manager = WindowManager::default();
        let first = manager.create(Rect::default());
        let second = manager.create(Rect {
            x: 32,
            y: 32,
            width: 100,
            height: 100,
        });
        manager.map(first).unwrap();
        manager.map(second).unwrap();
        assert_eq!(manager.focused(), Some(second));
        assert_eq!(manager.get(first).unwrap().0, WindowState::Mapped);

        manager.unmap(second).unwrap();
        assert_eq!(manager.focused(), Some(first));
        assert_eq!(manager.get(second).unwrap().0, WindowState::Unmapped);
        manager.close(first).unwrap();
        assert_eq!(manager.focused(), None);
        assert_eq!(manager.get(first), Err(WindowError::UnknownWindow));
    }

    #[test]
    fn unmapped_window_cannot_be_focused() {
        let mut manager = WindowManager::default();
        let id = manager.create(Rect::default());
        assert_eq!(manager.focus(id), Err(WindowError::InvalidTransition));
    }
}
