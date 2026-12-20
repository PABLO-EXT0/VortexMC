//! CPU software skin renderer (pure motion and pose code: `vx-ui-skin-motion`). Same-module includes keep each file below the size cap.
use std::sync::atomic::{AtomicBool, Ordering};
use vx_ui_skin_motion::look::*;
use vx_ui_skin_motion::matrix::*;
pub use vx_ui_skin_motion::motion;
use vx_ui_skin_motion::swap;

pub const ROUTE_ID: &str = "skin";
pub const ROUTE_TITLE: &str = "Skin";

/// Reduced motion for every skin figure, set from the settings: a still figure shows only what the player does.
static MOTION_STILL: AtomicBool = AtomicBool::new(false);

/// Turns reduced motion on or off for the skin figures (the settings call this on every refresh).
pub fn motion_still(on: bool) {
    MOTION_STILL.store(on, Ordering::Relaxed);
}

pub fn is_motion_still() -> bool {
    MOTION_STILL.load(Ordering::Relaxed)
}

pub mod content;
pub mod cover;
mod fixtures;
pub mod head;
pub mod page;
pub mod tour;
pub use vx_ui_skin_file as upload;
include!("renderer_geometry.inc.rs");
include!("renderer_draw.inc.rs");
include!("renderer_figure.inc.rs");
#[cfg(test)]
include!("renderer_snapshot.inc.rs");
#[cfg(test)]
include!("renderer_tests.inc.rs");
pub mod wallpaper;
