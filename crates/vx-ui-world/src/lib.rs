//! The drawn world in the window. `vx-world` makes plain pixels; this crate runs it on workers, keeps the pictures and
//! answers the Slint `World` global.
mod glide;
mod islands;
mod scenery;

pub use islands::{attach, set_library};
pub use scenery::{color, paint, recolor, show, Scenery};
pub use vx_world::palette::bundled as known_palette;
pub use vx_world::pick::Row;
pub use vx_world::Rgba;
