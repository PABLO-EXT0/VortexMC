//! Phase U8: Horizon. The runtime page (setup track, builds, the dedicated server), the registry project page, and the
//! pieces of a Horizon instance (channel card, the Mods tab with its build panel, trust gate, sets, updates, packs,
//! configs, convert). Every flow runs over the three seams of `pages::port` (`Api`, `Tasks`, `Ui`) with the method names,
//! argument order and wording of the JS, so each one is tested headless against scripted answers shaped like
//! `mock_horizon.js` (the fakehorizon fixtures). A native build can never start without the trust dialog's token:
//! `trust::Token` is only made by `trust::confirm` after an explicit tick, and `prepare::build` takes one.

pub mod channel;
pub mod config;
pub mod discover;
pub mod gate;
pub mod mods;
pub mod overview;
pub mod pack;
pub mod prepare;
pub mod project;
pub mod runtime;
pub mod server;
pub mod sets;
pub mod trust;
pub mod updates;

use super::port::{ToastKind, Ui};
use crate::bridge::ApiError;
use serde_json::Value;

/// `fail = (e) => toast.error(e.message || String(e))`.
pub fn fail(ui: &dyn Ui, e: &ApiError) {
    ui.toast(ToastKind::Error, &e.message);
}

pub(crate) fn tr(key: &str) -> String {
    crate::i18n::t(key)
}
pub(crate) fn tw(key: &str, vars: &[(&str, &str)]) -> String {
    crate::i18n::t_with(key, vars)
}
pub(crate) fn tc(key: &str, n: i64, vars: &[(&str, &str)]) -> String {
    crate::i18n::t_count(key, n, vars)
}
pub(crate) fn st<'a>(v: &'a Value, k: &str) -> &'a str {
    super::port::s(v, k)
}
pub(crate) fn al<'a>(v: &'a Value, k: &str) -> &'a [Value] {
    super::port::arr(v, k)
}
pub(crate) fn bo(v: &Value, k: &str) -> bool {
    v.get(k).and_then(Value::as_bool).unwrap_or(false)
}
pub(crate) fn fmt_bytes(n: f64) -> String {
    crate::kit::format::format_bytes(n, true)
}

/// Markdown from the registry or a changelog, as plain lines (the dialogs show text: bold marks and list bullets go).
pub fn md_plain(text: &str) -> String {
    text.lines()
        .map(|l| {
            let l = l.trim_end();
            let l = l.trim_start_matches(['#', ' ']).to_string();
            let l = l
                .strip_prefix("- ")
                .or_else(|| l.strip_prefix("* "))
                .map(|r| format!("• {r}"))
                .unwrap_or(l);
            l.replace("**", "").replace('`', "")
        })
        .collect::<Vec<_>>()
        .join("\n")
}

#[cfg(test)]
pub mod fx {
    //! Scripted answers shaped like mock_horizon.js / mock_horizon_mods.js (invented names, the same fields).
    use serde_json::{json, Value};

    pub const A: &str = "a1b2c3d4e5f60718293a4b5c6d7e8f9012345678";
    pub const B: &str = "b7c8d9e0f1a2b3c4d5e6f7a8b9c0d1e2f3a4b5c6";

    pub fn sha(n: usize) -> String {
        n.to_string().repeat(64)[..64].to_string()
    }

    /// `row(kind, id, name, over)` of mock_horizon.js.
    pub fn row(kind: &str, id: &str, name: &str, over: Value) -> Value {
        let native = kind == "native";
        let mut r = json!({
            "author": "Someone", "description": "An invented mod for trying the screens.", "capabilities": [], "permissions": [],
            "side": "client", "api": "", "game": "26.3", "icon": "", "listed": true, "update": null,
            "compat": {"state": "ok", "text": "Fits this game"},
            "file": format!("{}/{id}.{}", if native { "horizon-native-mods" } else { "horizon-mods" }, if native { "hnmod" } else { "hmod" }),
            "kind": kind, "id": id, "name": name, "version": "1.2.0", "sha256": sha(id.len()), "size": 4096,
            "enabled": true, "toggle": true, "source": "registry", "horizon": if native { A } else { "" }, "mixins": "", "hooks": null,
            "error": null, "signature": "registry", "revoked": null
        });
        for (k, v) in over.as_object().cloned().unwrap_or_default() {
            r[k] = v;
        }
        r
    }

    pub fn estimate() -> Value {
        json!({"minutes_low": 20, "minutes_high": 30, "bytes": 6u64 * 1024 * 1024 * 1024, "free_bytes": 92u64 * 1024 * 1024 * 1024})
    }

    pub fn review() -> Value {
        json!({
            "review_id": "review", "fingerprint": "print",
            "mods": [
                {"id": "lumen_hud", "version": "1.2.0", "sha256": sha(9), "signature": "minisign", "source": "registry"},
                {"id": "pocket_map", "version": "1.2.0", "sha256": sha(10), "signature": "unsigned", "source": "local"}],
            "sentence": "This compiles and runs code from these mods on your computer.",
            "commit": &A[..7], "case": "first", "estimate": estimate(), "base": "Nightly 2026-11-03",
            "profile": "performance", "strategy": "", "isolate": false, "foreign": [],
            "try_warning": "",
            "warning": "Some of these mods are unsigned and did not come from Horizon's registry. Nobody has reviewed them. Only continue if you trust their author and have read the source.",
            "note": "A listing is not an endorsement: the registry reviews a project once, and later releases are only machine-checked."
        })
    }

    pub fn native_view(status: Value) -> Value {
        json!({
            "mods": [
                row("native", "lumen_hud", "lumen_hud", json!({"signature": "minisign"})),
                row("native", "pocket_map", "pocket_map", json!({"source": "local", "signature": "unsigned"})),
                row("native", "fast_climb", "fast_climb", json!({"enabled": false, "hooks": 2})),
                row("content", "glow_blocks", "Glow Blocks", json!({"update": {"version": "0.4.0", "published": "2026-11-04", "changelog": "**New lamps** and a fix.\n\n- Two more colors", "blocked": null}, "capabilities": ["registries"], "permissions": ["May add blocks, items, mob effects and entity types to your worlds."]})),
                row("shader", "dusk", "Dusk", json!({"file": "shaderpacks/dusk.hshader", "toggle": false, "enabled": false}))],
            "status": status, "prerequisites": null, "channel": "native", "rust_ready": false, "profile": "performance",
            "base_title": "Nightly 2026-11-03", "java_mods": [], "building": false, "estimate": estimate(), "history": []
        })
    }
}

pub(crate) fn fmt_tps(v: f64) -> String {
    if v.fract() == 0.0 {
        format!("{}", v as i64)
    } else {
        format!("{v}")
    }
}

#[cfg(test)]
mod keys {
    /// Every i18n key a Horizon module names exists in the English dictionary (a missing key would show itself on screen).
    #[test]
    fn every_key_used_by_u8_exists() {
        crate::i18n::set_locale("en");
        const NS: [&str; 12] = [
            "horizon",
            "horizon_server",
            "horizon_native",
            "hmods",
            "channel",
            "instance_horizon",
            "common",
            "discover",
            "accounts",
            "packs",
            "discover_filters",
            "contentcard",
        ];
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src/pages/hz");
        let mut missing = vec![];
        let mut seen = 0;
        for e in std::fs::read_dir(dir).unwrap() {
            let path = e.unwrap().path();
            let text = std::fs::read_to_string(&path).unwrap();
            let body = text.split("#[cfg(test)]").next().unwrap();
            for piece in body.split('"').skip(1).step_by(2) {
                let Some((ns, rest)) = piece.split_once('.') else {
                    continue;
                };
                if !NS.contains(&ns)
                    || rest.is_empty()
                    || rest.contains(|c: char| {
                        !(c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_')
                    })
                {
                    continue;
                }
                seen += 1;
                let ok = crate::i18n::has_key(piece)
                    || crate::i18n::has_key(&format!("{piece}.other"))
                    || crate::i18n::has_key(&format!("{piece}.one"));
                if !ok {
                    missing.push(format!("{}: {piece}", path.display()));
                }
            }
        }
        assert!(seen > 100, "scanned {seen} keys");
        assert!(missing.is_empty(), "missing keys: {missing:#?}");
    }
}
