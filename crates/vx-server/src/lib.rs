//! VortexMC local server hosting (version 1.4). Phase A: server jar sources (Vanilla, Paper, Purpur, Fabric), server
//! folders with server.json, server.properties and eula.txt, and the bridge. Phase B (start, stop, console) will
//! attach at `lifecycle`. Phase C: mods and plugins (`addons`).

pub mod addons;
pub mod bridge;
pub mod create;
pub mod eula;
pub mod java;
pub mod kind;
pub mod lifecycle;
pub mod manifest;
pub mod props;
pub mod services;
pub mod sources;
pub mod store;
pub mod validate;

pub use kind::ServerKind;
