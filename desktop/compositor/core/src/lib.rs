//! Window management model for the Rigel compositor.
//!
//! Everything here is policy without a display: rectangles, snapping,
//! workspaces, focus, stacking and animation curves. The compositor crate owns
//! the Wayland and DRM side and calls into this model, which keeps the parts
//! most likely to regress fully testable in CI without a GPU or a session.
//!
//! ```
//! use rigel_wm_core::{Rect, SnapZone, WindowManager};
//!
//! let mut wm = WindowManager::new(Rect::new(0, 0, 1920, 1080));
//! let id = wm.open("Rigel Files", 900, 600);
//! wm.snap(id, SnapZone::LeftHalf);
//! assert_eq!(wm.window(id).unwrap().rect, Rect::new(0, 0, 960, 1080));
//! ```

pub mod animation;
pub mod geometry;
pub mod snap;
pub mod window;
pub mod workspace;

pub use animation::{Animation, Easing};
pub use geometry::{lerp_rect, Point, Rect, Size};
pub use snap::{detect_snap, zone_rect, SnapZone};
pub use window::{Window, WindowId, WindowManager, WindowState};
pub use workspace::{Workspace, WorkspaceId, WorkspaceSet};
