//! VortexMC health (phase 7): the compatibility rules. See CONTRACT.md.

pub mod base;
pub mod cache;
pub mod diagnostics;
pub mod fast_mode;
pub mod safe_mode;
pub mod services;
pub mod security_center;
pub mod crash;
pub mod bridge;
pub mod engine;
pub mod fixes;
pub mod perf;
pub mod ranges;
pub mod remote;
pub mod repair;
pub mod rules;
pub mod verify;

pub use base::{finding, Ctx, Mod, Rule};
pub use rules::{run_all, HORIZON_RULES_VERSION, RULES_VERSION};

/// Python's `str(value)`.
pub fn pys(v: &serde_json::Value) -> String {
    vx_content::pystr(v)
}
