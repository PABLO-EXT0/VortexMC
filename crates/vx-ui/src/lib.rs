//! VortexMC native UI core (phase U1). The webview UI in `vortexmc/ui` is the spec; this crate ports its core:
//! bridge client, store, router, session, i18n, theme tokens, splash and start-up timing, and the window shell.
//! Everything except `shell` is plain Rust and tested headless.

pub mod bridge;
mod block_art;
pub mod color;
pub mod core;
pub mod single;
#[cfg(feature = "gui")]
pub mod shell;
pub mod i18n;
pub mod fonts;
pub mod host;
pub mod icons;
pub mod router;
pub mod routes;
pub mod overlay;
pub mod prefetch;
pub mod session;
pub mod splash;
pub mod startup;
pub mod whatsnew;
pub mod store;
pub mod theme;
