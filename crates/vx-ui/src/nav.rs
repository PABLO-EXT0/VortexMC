//! Page-to-shell navigation as a hook table. The shell registers its handlers at the start of `shell::run`; code below the
//! shell (pages, the layout painters) calls through here instead of importing it. A call before registration logs and does
//! nothing.

use serde_json::Value;
use std::sync::OnceLock;

pub struct Hooks {
    pub go: OnceLock<fn(&str)>,
    pub go_to: OnceLock<fn(&str)>,
    pub remember_discover: OnceLock<fn(&Value)>,
    pub repaint_chrome: OnceLock<fn()>,
}

pub static HOOKS: Hooks = Hooks {
    go: OnceLock::new(),
    go_to: OnceLock::new(),
    remember_discover: OnceLock::new(),
    repaint_chrome: OnceLock::new(),
};

/// Navigate from a page, deferred to the event loop.
pub fn go(hash: &str) {
    match HOOKS.go.get() {
        Some(f) => f(hash),
        None => tracing::warn!("nav::go({hash}) before the shell registered its hooks"),
    }
}

/// Navigate to a hash now (a page asked for it: a card, a back link, a finished install).
pub fn go_to(hash: &str) {
    match HOOKS.go_to.get() {
        Some(f) => f(hash),
        None => tracing::warn!("nav::go_to({hash}) before the shell registered its hooks"),
    }
}

/// Discover reports what it wants remembered between visits.
pub fn remember_discover(v: &Value) {
    match HOOKS.remember_discover.get() {
        Some(f) => f(v),
        None => tracing::warn!("nav::remember_discover before the shell registered its hooks"),
    }
}

/// Repaint the rail, bars and glass.
pub fn repaint_chrome() {
    match HOOKS.repaint_chrome.get() {
        Some(f) => f(),
        None => tracing::warn!("nav::repaint_chrome before the shell registered its hooks"),
    }
}
