//! VortexMC local server hosting (version 1.4). Server jar sources (Vanilla, Paper, Purpur, Fabric), server folders
//! with server.json, server.properties and eula.txt, the bridge, and (phase B) the process lifecycle: start, stop,
//! kill, the console and the player list. Phase C: mods and plugins (`addons`).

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
