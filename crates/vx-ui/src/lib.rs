//! VortexMC native UI core (phase U1). The webview UI in `vortexmc/ui` is the spec; this crate ports its core:
//! bridge client, store, router, session, i18n, theme tokens, splash and start-up timing, and the window shell.
//! Everything except `shell` is plain Rust and tested headless.

mod block_art;
pub mod bridge;
pub mod color;
pub mod core;
pub mod fonts;
#[cfg(feature = "gui")]
pub mod gallery;
pub mod host;
pub mod i18n;
pub mod icons;
pub mod kit;
pub mod overlay;
pub mod prefetch;
pub mod router;
pub mod routes;
pub mod session;
#[cfg(feature = "gui")]
pub mod shell;
pub mod single;
pub mod splash;
pub mod startup;
pub mod store;
pub mod theme;
pub mod whatsnew;
