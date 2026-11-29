//! Bridge dispatch: Python's call semantics on top of the handler registry.
//!
//! pywebview calls `Api.<name>(*args)`; the `@bridge` wrapper turns any exception into an envelope. So: missing
//! optional arguments take their Python defaults, a wrong argument count is the TypeError text Python would put in
//! an "internal" error, and a panic is an "internal" error with redacted text.

use serde_json::{json, Value};
use vx_core::bridge::{Args, Registry};
use vx_core::error::{envelope, internal_envelope};

include!(concat!(env!("OUT_DIR"), "/signatures.rs"));

/// One bridge method as Python declared it (generated from docs/rust-rewrite/ledger/api.json).
#[derive(Debug)]
pub struct Sig {
    pub name: &'static str,
    pub class: &'static str,
    pub args: &'static [&'static str],
    /// JSON text of each argument's default, None when required.
    pub defaults: &'static [Option<&'static str>],
}

pub fn signature(name: &str) -> Option<&'static Sig> {
    SIGNATURES.iter().find(|s| s.name == name)
}

fn plural(n: usize, word: &str) -> String {
    if n == 1 {
        format!("{n} {word}")
    } else {
        format!("{n} {word}s")
    }
}

/// Python's own TypeError text for a bad argument count, or None when the count is fine.
pub fn arity_error(sig: &Sig, given: usize) -> Option<String> {
    let total = sig.args.len();
    let required = sig.defaults.iter().filter(|d| d.is_none()).count();
    let qual = format!("{}.{}()", sig.class, sig.name);
    if given > total {
        let takes = if required == total {
            plural(total + 1, "positional argument")
        } else {
            format!(
                "from {} to {} positional arguments",
                required + 1,
                total + 1
            )
        };
        let were = if given + 1 == 1 { "was" } else { "were" };
        return Some(format!(
            "{qual} takes {takes} but {} {were} given",
            given + 1
        ));
    }
    let missing: Vec<String> = sig.args[given..]
        .iter()
        .zip(&sig.defaults[given..])
        .filter(|(_, d)| d.is_none())
        .map(|(a, _)| format!("'{a}'"))
        .collect();
    if missing.is_empty() {
        return None;
    }
    let names = match missing.len() {
        1 => missing[0].clone(),
        2 => format!("{} and {}", missing[0], missing[1]),
        n => format!("{}, and {}", missing[..n - 1].join(", "), missing[n - 1]),
    };
    Some(format!(
        "{qual} missing {} required positional {}: {names}",
        missing.len(),
        if missing.len() == 1 {
            "argument"
        } else {
            "arguments"
        }
    ))
}

/// Run one bridge call and return its envelope. Never panics.
pub fn dispatch(reg: &Registry, name: &str, mut args: Vec<Value>) -> Value {
    tracing::debug!(target: "vortexmc.bridge", "call {name}");
    let Some(handler) = reg.get(name) else {
        return json!({"ok": false, "error": {"code": "missing", "message": format!("Backend method \"{name}\" is not available"), "details": {}}});
    };
    if let Some(sig) = signature(name) {
        if let Some(msg) = arity_error(sig, args.len()) {
            tracing::error!(target: "vortexmc.api", "{name} crashed");
            return internal_envelope(name, &msg);
        }
        for d in &sig.defaults[args.len()..] {
            args.push(
                d.map(|t| serde_json::from_str(t).expect("ledger default is JSON"))
                    .unwrap_or(Value::Null),
            );
        }
    }
    let args = Args::new(args);
    match std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| handler(&args))) {
        Ok(result) => {
            if let Err(e) = &result {
                tracing::warn!(target: "vortexmc.api", "{name} failed: {}", e.message);
            }
            envelope(result)
        }
        Err(p) => {
            let what = p
                .downcast_ref::<String>()
                .cloned()
                .or_else(|| p.downcast_ref::<&str>().map(|s| s.to_string()))
                .unwrap_or_else(|| "panic".into());
            tracing::error!(target: "vortexmc.api", "{name} crashed");
            internal_envelope(name, &what)
        }
    }
}
