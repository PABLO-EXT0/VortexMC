//! VortexMC native UI core (phase U1). The old webview UI (branch `python-archive`) was the spec; this crate ports its core:
//! bridge client, store, router, session, i18n, theme tokens, splash and start-up timing, and the window shell.
//! Everything except `shell` is plain Rust and tested headless.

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
#[cfg(feature = "gui")]
pub mod gallery;
pub mod glass;
pub mod hero_extra;
pub mod home_art;
pub mod host;
pub mod i18n;
pub mod icons;
pub mod imgcache;
pub mod kit;
pub mod layout_calls;
#[cfg(feature = "gui")]
pub mod layout_crit;
pub mod layout_dialogs;
#[cfg(feature = "gui")]
pub mod layout_leather;
pub mod layout_pages;
pub mod layout_xmcl;
pub mod layouts;
#[cfg(feature = "gui")]
pub mod models;
pub mod motion;
pub mod nav;
pub mod overlay;
pub mod pages;
#[cfg(feature = "gui")]
pub mod pages_u5;
#[cfg(feature = "gui")]
pub mod pages_u7;
pub mod prefetch;
pub mod presets;
pub mod prism_bars;
pub mod router;
pub mod routes;
pub mod scenes;
pub mod session;
#[cfg(feature = "gui")]
pub mod shell;
#[cfg(feature = "gui")]
pub mod shell_layout;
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
pub mod u5;
#[cfg(feature = "gui")]
pub mod u6host;
#[cfg(feature = "gui")]
pub mod u6view;
pub mod u7;
#[cfg(feature = "gui")]
pub mod ui_u4;
#[cfg(feature = "uicheck")]
pub mod uicheck;
pub mod whatsnew;
