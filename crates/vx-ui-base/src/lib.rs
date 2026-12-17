//! The leaf modules of the VortexMC native UI: bridge client, store, router, session, i18n, theme tokens, splash and
//! start-up timing, and the pure view logic. Split from vx-ui, which re-exports each module under its old path.

// Pixel and colour loops index channels by position on purpose (same shape as the JS they are tested against).
#![allow(
    clippy::needless_range_loop,
    clippy::chunks_exact_to_as_chunks,
    clippy::type_complexity
)]

pub mod accent;
pub mod appearance;
pub mod audit;
pub mod autotint;
mod block_art;
pub mod bridge;
pub mod chrome_parts;
pub mod color;
pub mod colorcore;
pub mod core;
pub mod fonts;
pub mod glass;
pub mod home_art;
pub mod host;
pub mod i18n;
pub mod icons;
pub mod imgcache;
pub mod layout_pages;
pub mod layouts;
pub mod motion;
pub mod overlay;
pub mod prefetch;
pub mod presets;
pub mod prism_bars;
pub mod router;
pub mod routes;
pub mod scenes;
pub mod session;
pub mod single;
pub mod skin;
pub mod skin_viewer;
pub mod splash;
pub mod startup;
pub mod store;
pub mod theme;
pub mod theme_editor;
pub mod tile_view;
pub mod tokens;
pub mod whatsnew;
