//! The window model: stacking, focus, state transitions and workspace
//! membership.
//!
//! This is deliberately not a compositor. It knows nothing about Wayland
//! surfaces, buffers or seats; it answers questions like "which window is on
//! top here", "what rectangle should this window occupy when snapped", and
//! "which window gets focus when this one closes". The compositor drives it and
//! renders the result.

use std::fmt;

use crate::geometry::{Point, Rect, Size};
use crate::snap::{zone_rect, SnapZone};
use crate::workspace::{WorkspaceId, WorkspaceSet};

/// Identifier of a window, unique for the lifetime of a session.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct WindowId(u64);

impl WindowId {
    pub const fn new(value: u64) -> Self {
        WindowId(value)
    }

    pub const fn get(self) -> u64 {
        self.0
    }
}

impl fmt::Display for WindowId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.0)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WindowState {
    /// Floating, including snapped windows.
    Normal,
    /// Filling the output's usable area, with a remembered restore rectangle.
    Maximized,
    /// Filling the output, drawn above the shell's normal layer.
    Fullscreen,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Window {
    pub id: WindowId,
    pub title: String,
    pub rect: Rect,
    pub workspace: WorkspaceId,
    pub state: WindowState,
    /// Active snap zone, cleared whenever the window is moved or resized.
    pub snap: Option<SnapZone>,
    pub minimized: bool,
    pub min_size: Size,
    restore: Option<Rect>,
}

impl Window {
    pub fn is_visible(&self) -> bool {
        !self.minimized
    }

    /// The rectangle to return to when leaving maximized or fullscreen.
    pub fn restore_rect(&self) -> Option<Rect> {
        self.restore
    }
}

/// Owns every window, its stacking order and focus history.
#[derive(Debug, Clone)]
pub struct WindowManager {
    output: Rect,
    windows: Vec<Window>,
    /// Bottom to top.
    z_order: Vec<WindowId>,
    focus: Option<WindowId>,
    /// Most recently focused last, capped in length.
    focus_history: Vec<WindowId>,
    workspaces: WorkspaceSet,
    next_id: u64,
}

const FOCUS_HISTORY_LIMIT: usize = 32;
const CASCADE_STEP: i32 = 32;
const CASCADE_WRAP: usize = 8;
const CASCADE_ORIGIN: i32 = 64;

impl WindowManager {
    /// Creates a manager with a single workspace.
    pub fn new(output: Rect) -> Self {
        Self::with_workspaces(output, 1)
    }

    pub fn with_workspaces(output: Rect, count: usize) -> Self {
        WindowManager {
            output,
            windows: Vec::new(),
            z_order: Vec::new(),
            focus: None,
            focus_history: Vec::new(),
            workspaces: WorkspaceSet::new(count),
            next_id: 1,
        }
    }

    pub fn output(&self) -> Rect {
        self.output
    }

    pub fn set_output(&mut self, output: Rect) {
        self.output = output;
    }

    pub fn windows(&self) -> &[Window] {
        &self.windows
    }

    pub fn window(&self, id: WindowId) -> Option<&Window> {
        self.windows.iter().find(|w| w.id == id)
    }

    pub fn focused(&self) -> Option<&Window> {
        self.focus.and_then(|id| self.window(id))
    }

    pub fn focused_id(&self) -> Option<WindowId> {
        self.focus
    }

    pub fn workspaces(&self) -> &WorkspaceSet {
        &self.workspaces
    }

    /// Opens a floating window on the active workspace, cascaded from the last.
    pub fn open(&mut self, title: impl Into<String>, width: i32, height: i32) -> WindowId {
        let id = WindowId::new(self.next_id);
        self.next_id += 1;

        let workspace = self.workspaces.active_id();
        let count = self
            .windows
            .iter()
            .filter(|w| w.workspace == workspace)
            .count();
        let step = (count % CASCADE_WRAP) as i32 * CASCADE_STEP;
        let desired = Rect::new(
            self.output.left() + CASCADE_ORIGIN + step,
            self.output.top() + CASCADE_ORIGIN + step,
            width.max(200).min(self.output.width.max(200)),
            height.max(150).min(self.output.height.max(150)),
        );
        let rect = desired.clamp_inside(self.output);

        self.windows.push(Window {
            id,
            title: title.into(),
            rect,
            workspace,
            state: WindowState::Normal,
            snap: None,
            minimized: false,
            min_size: Size::new(200, 150),
            restore: None,
        });
        self.z_order.push(id);
        self.focus(id);
        id
    }

    /// Raises a window to the top of the stack without changing focus.
    pub fn raise(&mut self, id: WindowId) -> bool {
        if !self.z_order.contains(&id) {
            return false;
        }
        self.z_order.retain(|w| *w != id);
        self.z_order.push(id);
        true
    }

    /// Focuses a window: raises it, unminimises it and records it in history.
    pub fn focus(&mut self, id: WindowId) -> bool {
        if !self.windows.iter().any(|w| w.id == id) {
            return false;
        }
        if let Some(window) = self.windows.iter_mut().find(|w| w.id == id) {
            window.minimized = false;
        }
        self.raise(id);
        self.focus_history.retain(|w| *w != id);
        self.focus_history.push(id);
        if self.focus_history.len() > FOCUS_HISTORY_LIMIT {
            self.focus_history.remove(0);
        }
        self.focus = Some(id);
        true
    }

    pub fn close(&mut self, id: WindowId) -> bool {
        let Some(index) = self.windows.iter().position(|w| w.id == id) else {
            return false;
        };
        let was_focused = self.focus == Some(id);
        self.windows.remove(index);
        self.z_order.retain(|w| *w != id);
        self.focus_history.retain(|w| *w != id);

        if was_focused {
            self.focus = None;
            self.focus_most_recent();
        }
        true
    }

    /// Focuses the most recent window in history that still exists.
    fn focus_most_recent(&mut self) -> Option<WindowId> {
        while let Some(candidate) = self.focus_history.pop() {
            // Minimised windows are in history but must not steal focus back.
            if let Some(window) = self.window(candidate).filter(|w| w.is_visible()) {
                let workspace = window.workspace;
                self.workspaces.activate(workspace);
                self.focus(candidate);
                return Some(candidate);
            }
        }
        None
    }

    /// Moves and resizes a window, enforcing its minimum size.
    ///
    /// Manual geometry always clears the snap zone and leaves maximized or
    /// fullscreen state, which is what a user dragging a decorated window
    /// expects.
    pub fn set_rect(&mut self, id: WindowId, rect: Rect) -> bool {
        let Some(window) = self.windows.iter_mut().find(|w| w.id == id) else {
            return false;
        };
        let width = rect.width.max(window.min_size.width).max(1);
        let height = rect.height.max(window.min_size.height).max(1);
        window.rect = Rect::new(rect.x, rect.y, width, height);
        window.snap = None;
        window.state = WindowState::Normal;
        window.restore = None;
        true
    }

    pub fn move_to(&mut self, id: WindowId, point: Point) -> bool {
        let Some(window) = self.window(id) else {
            return false;
        };
        let rect = Rect::new(point.x, point.y, window.rect.width, window.rect.height);
        self.set_rect(id, rect)
    }

    /// Snaps a window to a zone of the current output.
    pub fn snap(&mut self, id: WindowId, zone: SnapZone) -> bool {
        let target = zone_rect(zone, self.output);
        let Some(window) = self.windows.iter_mut().find(|w| w.id == id) else {
            return false;
        };
        match zone {
            SnapZone::Maximize => {
                window.restore = Some(window.rect);
                window.state = WindowState::Maximized;
                window.snap = None;
            }
            _ => {
                window.state = WindowState::Normal;
                window.snap = Some(zone);
                window.restore = None;
            }
        }
        window.rect = target;
        true
    }

    pub fn maximize(&mut self, id: WindowId) -> bool {
        let Some(window) = self.windows.iter_mut().find(|w| w.id == id) else {
            return false;
        };
        if window.state == WindowState::Maximized {
            return true;
        }
        window.restore = Some(window.rect);
        window.rect = self.output;
        window.state = WindowState::Maximized;
        window.snap = None;
        true
    }

    pub fn unmaximize(&mut self, id: WindowId) -> bool {
        let Some(window) = self.windows.iter_mut().find(|w| w.id == id) else {
            return false;
        };
        if window.state != WindowState::Maximized {
            return false;
        }
        window.rect = window.restore.take().unwrap_or(window.rect);
        window.state = WindowState::Normal;
        window.snap = None;
        true
    }

    pub fn toggle_maximize(&mut self, id: WindowId) -> bool {
        match self.window(id).map(|w| w.state) {
            Some(WindowState::Maximized) => self.unmaximize(id),
            Some(_) => self.maximize(id),
            None => false,
        }
    }

    pub fn set_fullscreen(&mut self, id: WindowId, fullscreen: bool) -> bool {
        let Some(window) = self.windows.iter_mut().find(|w| w.id == id) else {
            return false;
        };
        if fullscreen {
            if window.state == WindowState::Fullscreen {
                return true;
            }
            window.restore = Some(window.rect);
            window.rect = self.output;
            window.state = WindowState::Fullscreen;
            window.snap = None;
        } else {
            if window.state != WindowState::Fullscreen {
                return false;
            }
            window.rect = window.restore.take().unwrap_or(window.rect);
            window.state = WindowState::Normal;
        }
        true
    }

    pub fn toggle_fullscreen(&mut self, id: WindowId) -> bool {
        let fullscreen = self.window(id).map(|w| w.state) != Some(WindowState::Fullscreen);
        self.set_fullscreen(id, fullscreen)
    }

    /// Minimises a window. Focus moves to the next most recent window.
    pub fn minimize(&mut self, id: WindowId) -> bool {
        let Some(window) = self.windows.iter_mut().find(|w| w.id == id) else {
            return false;
        };
        window.minimized = true;
        if self.focus == Some(id) {
            self.focus = None;
            self.focus_most_recent();
        }
        true
    }

    pub fn restore_window(&mut self, id: WindowId) -> bool {
        self.focus(id)
    }

    /// Moves a window to another workspace.
    pub fn move_to_workspace(&mut self, id: WindowId, workspace: WorkspaceId) -> bool {
        if !self.workspaces.contains(workspace) {
            return false;
        }
        let Some(window) = self.windows.iter_mut().find(|w| w.id == id) else {
            return false;
        };
        window.workspace = workspace;
        true
    }

    pub fn active_workspace(&self) -> WorkspaceId {
        self.workspaces.active_id()
    }

    pub fn activate_workspace(&mut self, id: WorkspaceId) -> bool {
        self.workspaces.activate(id)
    }

    pub fn next_workspace(&mut self) -> WorkspaceId {
        self.workspaces.next_workspace()
    }

    pub fn previous_workspace(&mut self) -> WorkspaceId {
        self.workspaces.previous_workspace()
    }

    pub fn create_workspace(&mut self, name: impl Into<String>) -> WorkspaceId {
        self.workspaces.create(name)
    }

    /// Removes a workspace, moving its windows to the workspace that becomes
    /// active. Refused for the last remaining workspace.
    pub fn remove_workspace(&mut self, id: WorkspaceId) -> bool {
        if self.workspaces.len() <= 1 || !self.workspaces.contains(id) {
            return false;
        }
        let fallback = if self.workspaces.active_id() != id {
            self.workspaces.active_id()
        } else {
            self.workspaces
                .ids()
                .into_iter()
                .find(|candidate| *candidate != id)
                .unwrap_or(id)
        };
        for window in self.windows.iter_mut() {
            if window.workspace == id {
                window.workspace = fallback;
            }
        }
        self.workspaces.remove(id);
        true
    }

    /// Windows on the active workspace, bottom to top, excluding minimised.
    pub fn visible_windows(&self) -> Vec<&Window> {
        let active = self.workspaces.active_id();
        self.z_order
            .iter()
            .filter_map(|id| self.window(*id))
            .filter(|w| w.workspace == active && w.is_visible())
            .collect()
    }

    /// Every window on a workspace, bottom to top, including minimised.
    pub fn windows_on(&self, workspace: WorkspaceId) -> Vec<WindowId> {
        self.z_order
            .iter()
            .copied()
            .filter(|id| self.window(*id).is_some_and(|w| w.workspace == workspace))
            .collect()
    }

    /// The topmost visible window containing `point` on the active workspace.
    pub fn topmost_at(&self, point: Point) -> Option<WindowId> {
        self.visible_windows()
            .iter()
            .rev()
            .find(|w| w.rect.contains(point))
            .map(|w| w.id)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const OUTPUT: Rect = Rect::new(0, 0, 1920, 1080);

    fn manager() -> WindowManager {
        WindowManager::new(OUTPUT)
    }

    #[test]
    fn open_cascades_and_focuses() {
        let mut wm = manager();
        let first = wm.open("Files", 800, 600);
        let second = wm.open("Terminal", 800, 600);

        let a = wm.window(first).unwrap();
        let b = wm.window(second).unwrap();
        assert_eq!(a.rect.x, 64);
        assert_eq!(b.rect.x, 64 + 32);
        assert!(a.rect.is_inside(OUTPUT));
        assert_eq!(wm.focused_id(), Some(second));
        assert_eq!(wm.visible_windows().len(), 2);
    }

    #[test]
    fn cascade_wraps_within_output() {
        let mut wm = manager();
        let mut last = None;
        for i in 0..9 {
            last = Some(wm.open(format!("w{i}"), 300, 200));
        }
        let rect = wm.window(last.unwrap()).unwrap().rect;
        assert!(rect.is_inside(OUTPUT));
        // After wrapping, the ninth window sits at the same offset as the first.
        let first_rect = wm.window(WindowId::new(1)).unwrap().rect;
        assert_eq!(rect.x, first_rect.x);
    }

    #[test]
    fn focus_raises_and_updates_history() {
        let mut wm = manager();
        let a = wm.open("A", 400, 300);
        let b = wm.open("B", 400, 300);
        assert_eq!(wm.focused_id(), Some(b));
        wm.focus(a);
        assert_eq!(wm.focused_id(), Some(a));
        assert_eq!(wm.visible_windows().last().unwrap().id, a);
    }

    #[test]
    fn closing_focused_window_refocuses_previous() {
        let mut wm = manager();
        let a = wm.open("A", 400, 300);
        let b = wm.open("B", 400, 300);
        assert_eq!(wm.focused_id(), Some(b));
        wm.close(b);
        assert_eq!(wm.focused_id(), Some(a));
        assert_eq!(wm.visible_windows().len(), 1);
    }

    #[test]
    fn snap_sets_geometry_and_resets_on_manual_move() {
        let mut wm = manager();
        let id = wm.open("Editor", 900, 700);
        wm.snap(id, SnapZone::LeftHalf);
        assert_eq!(wm.window(id).unwrap().rect, Rect::new(0, 0, 960, 1080));
        assert_eq!(wm.window(id).unwrap().snap, Some(SnapZone::LeftHalf));

        wm.move_to(id, Point::new(300, 200));
        assert_eq!(wm.window(id).unwrap().snap, None);
        assert_eq!(wm.window(id).unwrap().rect.x, 300);
    }

    #[test]
    fn maximize_round_trip() {
        let mut wm = manager();
        let id = wm.open("Browser", 900, 700);
        let original = wm.window(id).unwrap().rect;
        wm.maximize(id);
        assert_eq!(wm.window(id).unwrap().rect, OUTPUT);
        assert_eq!(wm.window(id).unwrap().state, WindowState::Maximized);
        wm.unmaximize(id);
        assert_eq!(wm.window(id).unwrap().rect, original);
        assert_eq!(wm.window(id).unwrap().state, WindowState::Normal);
    }

    #[test]
    fn snap_to_maximize_restores_geometry() {
        let mut wm = manager();
        let id = wm.open("Notes", 600, 400);
        let original = wm.window(id).unwrap().rect;
        wm.snap(id, SnapZone::Maximize);
        assert_eq!(wm.window(id).unwrap().state, WindowState::Maximized);
        wm.unmaximize(id);
        assert_eq!(wm.window(id).unwrap().rect, original);
    }

    #[test]
    fn minimum_size_is_enforced() {
        let mut wm = manager();
        let id = wm.open("Small", 500, 400);
        wm.set_rect(id, Rect::new(10, 10, 20, 20));
        let rect = wm.window(id).unwrap().rect;
        assert_eq!(rect.width, 200);
        assert_eq!(rect.height, 150);
    }

    #[test]
    fn minimize_hides_and_moves_focus() {
        let mut wm = manager();
        let a = wm.open("A", 400, 300);
        let b = wm.open("B", 400, 300);
        wm.minimize(b);
        assert!(!wm.window(b).unwrap().is_visible());
        assert_eq!(wm.focused_id(), Some(a));
        assert_eq!(wm.visible_windows().len(), 1);

        wm.restore_window(b);
        assert!(wm.window(b).unwrap().is_visible());
        assert_eq!(wm.focused_id(), Some(b));
    }

    #[test]
    fn fullscreen_round_trip() {
        let mut wm = manager();
        let id = wm.open("Video", 800, 600);
        let original = wm.window(id).unwrap().rect;
        wm.toggle_fullscreen(id);
        assert_eq!(wm.window(id).unwrap().state, WindowState::Fullscreen);
        assert_eq!(wm.window(id).unwrap().rect, OUTPUT);
        wm.toggle_fullscreen(id);
        assert_eq!(wm.window(id).unwrap().rect, original);
    }

    #[test]
    fn workspaces_filter_visible_windows() {
        let mut wm = WindowManager::with_workspaces(OUTPUT, 2);
        let a = wm.open("A", 400, 300);
        let second = wm.workspaces().ids()[1];
        let b = wm.open("B", 400, 300);
        assert!(wm.move_to_workspace(b, second));
        assert_eq!(wm.visible_windows().len(), 1);
        assert_eq!(wm.visible_windows()[0].id, a);

        assert!(wm.activate_workspace(second));
        assert_eq!(wm.visible_windows().len(), 1);
        assert_eq!(wm.visible_windows()[0].id, b);
    }

    #[test]
    fn moving_to_unknown_workspace_fails() {
        let mut wm = manager();
        let id = wm.open("A", 400, 300);
        assert!(!wm.move_to_workspace(id, WorkspaceId::new(999)));
        assert_eq!(wm.window(id).unwrap().workspace, wm.active_workspace());
    }

    #[test]
    fn removing_workspace_moves_its_windows() {
        let mut wm = WindowManager::with_workspaces(OUTPUT, 2);
        let ids = wm.workspaces().ids();
        let id = wm.open("A", 400, 300);
        wm.move_to_workspace(id, ids[1]);
        wm.activate_workspace(ids[1]);

        assert!(wm.remove_workspace(ids[1]));
        assert_eq!(wm.workspaces().len(), 1);
        assert_eq!(wm.window(id).unwrap().workspace, ids[0]);
        assert_eq!(wm.visible_windows().len(), 1);
    }

    #[test]
    fn topmost_hit_testing_uses_z_order() {
        let mut wm = manager();
        let a = wm.open("A", 600, 400);
        let b = wm.open("B", 600, 400);
        // Cascade offsets differ, so a point inside both belongs to the raised one.
        let point = Point::new(100, 100);
        assert_eq!(wm.topmost_at(point), Some(b));
        wm.focus(a);
        assert_eq!(wm.topmost_at(point), Some(a));
        assert_eq!(wm.topmost_at(Point::new(1900, 1000)), None);
    }
}
