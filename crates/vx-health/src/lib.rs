//! VortexMC health (phase 7): the compatibility rules. See CONTRACT.md.

pub mod base;
pub mod bridge;
pub mod cache;
pub mod crash;
pub mod crash_reason;
pub mod diagnostics;
pub mod engine;
pub mod fast_mode;
pub mod fixes;
pub mod horizon_rules;
pub mod perf;
pub mod ranges;
pub mod remote;
pub mod repair;
pub mod rules;
pub mod safe_mode;
pub mod security_center;
pub mod services;
pub mod verify;

pub use base::{finding, Ctx, Mod, Rule};
pub use rules::{run_all, HORIZON_RULES_VERSION, RULES_VERSION};

/// Python's `str(value)`.
pub fn pys(v: &serde_json::Value) -> String {
    vx_content::pystr(v)
}
