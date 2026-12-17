//! VortexMC native UI core (phase U1). The old webview UI (branch `python-archive`) was the spec; this crate ports its core:
//! bridge client, store, router, session, i18n, theme tokens, splash and start-up timing, and the window shell.
//! Everything except `shell` is plain Rust and tested headless.

// Pixel and colour loops index channels by position on purpose (same shape as the JS they are tested against).
#![allow(
    clippy::needless_range_loop,
    clippy::chunks_exact_to_as_chunks,
    clippy::type_complexity
)]

pub use vx_ui_base::accent;
pub use vx_ui_base::appearance;
pub use vx_ui_base::audit;
pub use vx_ui_base::autotint;
pub use vx_ui_base::bridge;
pub use vx_ui_base::chrome_parts;
pub use vx_ui_base::color;
pub use vx_ui_base::colorcore;
pub use vx_ui_base::core;
pub use vx_ui_base::fonts;
#[cfg(feature = "gui")]
pub mod gallery;
pub use vx_ui_base::glass;
pub mod hero_extra;
pub use vx_ui_base::home_art;
pub use vx_ui_base::host;
pub use vx_ui_base::i18n;
pub use vx_ui_base::icons;
pub use vx_ui_base::imgcache;
pub use vx_ui_kit::kit;
pub use vx_ui_kit::layout_calls;
#[cfg(feature = "gui")]
pub mod layout_crit;
pub use vx_ui_kit::layout_dialogs;
#[cfg(feature = "gui")]
pub mod layout_leather;
pub use vx_ui_base::layout_pages;
pub mod layout_xmcl;
pub use vx_ui_base::layouts;
#[cfg(feature = "gui")]
pub mod models;
pub use vx_ui_base::motion;
pub mod nav;
pub use vx_ui_base::overlay;
pub mod pages;
#[cfg(feature = "gui")]
pub mod pages_u5;
#[cfg(feature = "gui")]
pub mod pages_u7;
pub use vx_ui_base::prefetch;
pub use vx_ui_base::presets;
pub use vx_ui_base::prism_bars;
pub use vx_ui_base::router;
pub use vx_ui_base::routes;
pub use vx_ui_base::scenes;
pub use vx_ui_base::session;
#[cfg(feature = "gui")]
pub mod shell;
#[cfg(feature = "gui")]
pub mod shell_layout;
pub use vx_ui_base::single;
pub use vx_ui_base::skin;
pub use vx_ui_base::skin_viewer;
pub use vx_ui_base::splash;
pub use vx_ui_base::startup;
pub use vx_ui_base::store;
pub use vx_ui_base::theme;
pub use vx_ui_base::theme_editor;
pub use vx_ui_base::tile_view;
pub use vx_ui_base::tokens;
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
pub use vx_ui_base::whatsnew;
