//! Phase U5: the Instances page and the Instance page (pages/instances/**, pages/instance/** without Horizon,
//! console_feed.js, console_store.js). Headless view models and bridge call plans first, each with tests ported from
//! the JS behaviour; the Slint drawing is `ui/instances.slint` and the glue `pages_u5.rs`.

pub mod appearance;
pub mod backups;
pub mod card;
pub mod console;
pub mod content;
pub mod export;
pub mod fastmods;
pub mod header;
pub mod health;
pub mod instances;
pub mod issues;
pub mod loader;
pub mod modpack;
pub mod mods;
pub mod new_instance;
pub mod overview;
pub mod performance;
pub mod pics;
pub mod query;
pub mod removal;
pub mod repair;
pub mod screenshots;
pub mod servers;
pub mod settings;
pub mod views;
pub mod worlds;

pub use crate::kit::calls::Call;
use serde_json::Value;

pub(crate) fn call(name: &'static str, args: Vec<Value>) -> Call {
    Call { name, args }
}

/// Reads a string field, empty when absent.
pub(crate) fn s<'a>(v: &'a Value, k: &str) -> &'a str {
    v.get(k).and_then(Value::as_str).unwrap_or("")
}
pub(crate) fn n(v: &Value, k: &str) -> f64 {
    v.get(k).and_then(Value::as_f64).unwrap_or(0.0)
}
pub(crate) fn b(v: &Value, k: &str) -> bool {
    v.get(k).and_then(Value::as_bool).unwrap_or(false)
}

/// `formatNumber(v, { minimumFractionDigits: 1, maximumFractionDigits: 1 })`: always one decimal ("2.0 h").
pub(crate) fn fixed1(v: f64) -> String {
    let loc = crate::i18n::locale();
    let out = crate::kit::format::number_in(&loc, v, 1);
    if (v.abs() * 10.0).round() % 10.0 == 0.0 {
        let sep = crate::kit::format::number_in(&loc, 0.5, 1)
            .chars()
            .nth(1)
            .unwrap_or('.');
        format!("{out}{sep}0")
    } else {
        out
    }
}

#[cfg(test)]
pub(crate) mod testing {
    use std::path::Path;
    pub fn js(rel: &str) -> String {
        std::fs::read_to_string(
            Path::new(env!("CARGO_MANIFEST_DIR"))
                .join("../../vortexmc/ui/js")
                .join(rel),
        )
        .unwrap()
    }
    /// `api.<name>(` appears in the JS file.
    pub fn js_calls(rel: &str, name: &str) -> bool {
        js(rel).contains(&format!("api.{name}("))
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn one_decimal_always() {
        crate::i18n::set_locale("en");
        assert_eq!(super::fixed1(2.0), "2.0");
        assert_eq!(super::fixed1(1.5), "1.5");
        assert_eq!(super::fixed1(1234.04), "1,234.0");
    }

    /// Every i18n key a U5 module asks for exists in the dictionary (or as a plural form of it).
    #[test]
    fn every_key_used_by_u5_exists() {
        crate::i18n::set_locale("en");
        let mut files = vec![];
        for d in ["src/u5", "src/pages_u5"] {
            for e in
                std::fs::read_dir(std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join(d)).unwrap()
            {
                files.push(e.unwrap().path());
            }
        }
        let mut missing = vec![];
        for path in files {
            let text = std::fs::read_to_string(&path).unwrap();
            let body = text.split("#[cfg(test)]").next().unwrap();
            for pat in ["t(\"", "t_with(\"", "t_count(\""] {
                let mut rest = body;
                while let Some(at) = rest.find(pat) {
                    let before = rest[..at].chars().last();
                    rest = &rest[at + pat.len()..];
                    if before.is_some_and(|c| c.is_alphanumeric() || c == '_') && pat == "t(\"" {
                        continue;
                    }
                    let key = &rest[..rest.find('"').unwrap()];
                    let ok = crate::i18n::has_key(key)
                        || crate::i18n::has_key(&format!("{key}.other"))
                        || crate::i18n::has_key(&format!("{key}.one"));
                    if !ok && key.contains('.') {
                        missing.push(format!("{}: {key}", path.display()));
                    }
                }
            }
        }
        assert!(missing.is_empty(), "missing keys: {missing:#?}");
    }
}
