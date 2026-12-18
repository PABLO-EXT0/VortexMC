//! CPU software skin renderer. The source is split into same-module includes to keep each maintained source file below the size cap.
pub const ROUTE_ID: &str = "skin";
pub const ROUTE_TITLE: &str = "Skin";
pub mod content;
pub mod cover;
mod fixtures;
pub mod head;
pub mod motion;
pub mod page;
mod swap;
pub mod tour;
pub mod upload;
use crate::motion::{step_spring, Spring, SpringState};
include!("renderer_geometry.inc.rs");
include!("renderer_draw.inc.rs");
include!("renderer_figure.inc.rs");
#[cfg(test)]
include!("renderer_snapshot.inc.rs");
#[cfg(test)]
include!("renderer_tests.inc.rs");
pub mod wallpaper;
