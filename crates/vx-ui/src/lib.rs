//! VortexMC native UI core (phase U1). The webview UI in `vortexmc/ui` is the spec; this crate ports its core:
//! bridge client, store, router, session, i18n, theme tokens, splash and start-up timing, and the window shell.
//! Everything except `shell` is plain Rust and tested headless.

pub mod bridge;
pub mod i18n;
pub mod router;
pub mod routes;
pub mod store;
