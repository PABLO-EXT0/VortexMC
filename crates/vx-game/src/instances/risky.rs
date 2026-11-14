//! risky_settings.py: a custom Java program or raw JVM arguments need a yes first.

use crate::launch::command::split_args;
use serde_json::{json, Value};
use std::path::Path;
use vx_core::security::risky_jvm_args;
use vx_core::{VxError, VxResult};

fn text(v: &Value) -> Option<&str> {
    v.as_str()
}

fn head(s: &str, n: usize) -> String {
    s.chars().take(n).collect()
}

/// `[{field, level, title, detail, value, args?}]` for the parts of `patch` that need confirming.
pub fn assess(patch: &serde_json::Map<String, Value>, current: &Value) -> Vec<Value> {
    let mut risks = Vec::new();
    let cur = |k: &str| current[k].as_str().unwrap_or("").to_string();
    if let Some(java) = patch.get("java_path").and_then(text) {
        let java = java.trim();
        if !java.is_empty() && java != cur("java_path") {
            let name: String = Path::new(java)
                .file_name()
                .map(|n| n.to_string_lossy().chars().take(60).collect())
                .unwrap_or_default();
            let name = if name.is_empty() {
                "that file".to_string()
            } else {
                name
            };
            risks.push(json!({"field": "java_path", "level": "amber", "title": "Use a custom Java program",
                "detail": format!("Every start of this instance will run {name} with your user rights. Only choose a Java you installed yourself."),
                "value": head(java, 300)}));
        }
    }
    if let Some(args) = patch.get("jvm_args").and_then(text) {
        let args = args.trim();
        if !args.is_empty() && args != cur("jvm_args") {
            let found = split_args(args)
                .map(|w| risky_jvm_args(w.iter().map(String::as_str)))
                .unwrap_or_default();
            let worst = if found.iter().any(|f| f["level"] == "red") {
                "red"
            } else {
                "amber"
            };
            risks.push(json!({"field": "jvm_args", "level": worst, "title": "Replace the JVM arguments",
                "detail": "These replace the tuning flags the game version asks for and are passed to Java as written. A wrong flag can stop the game from starting; some flags run code.",
                "value": head(args, 300), "args": found}));
        }
    }
    risks
}

pub fn require_confirmed(
    patch: &serde_json::Map<String, Value>,
    current: &Value,
    confirmed: bool,
) -> VxResult<Vec<Value>> {
    let risks = assess(patch, current);
    if !risks.is_empty() && !confirmed {
        return Err(
            VxError::confirm_required("This change needs your confirmation first.")
                .with_details(json!({"risks": risks})),
        );
    }
    Ok(risks)
}
