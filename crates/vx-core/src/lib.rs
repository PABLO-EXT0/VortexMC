//! VortexMC core: everything later crates build on. See README.md for the API contract.

pub mod audit;
pub mod bridge;
pub mod config;
pub mod context;
pub mod error;
pub mod events;
pub mod fsutil;
pub mod imagecheck;
pub mod logging;
pub mod longpath;
pub mod nbt;
pub mod osutil;
pub mod paths;
pub mod proc;
pub mod pyjson;
pub mod release_info;
pub mod secrets;
pub mod security;
mod tar_links;
pub mod tasks;
pub mod testing;

pub use error::{envelope, VxError, VxResult};

/// `time.time()`
pub fn now() -> f64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs_f64())
        .unwrap_or(0.0)
}
