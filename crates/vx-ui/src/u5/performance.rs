//! pages/instance/performance.js: memory (with a recommendation), JVM tuning presets and the Fast mode entry.

use super::{b, call, n, s, Call};
use crate::i18n::{t, t_count, t_with};
use crate::kit::format::format_memory;
use serde_json::{json, Value};

pub fn get_performance(id: &str) -> Call {
    call("get_performance", vec![id.into()])
}
pub fn set_memory(id: &str, mb: i64) -> Call {
    super::settings::update_instance(id, &json!({ "memory_mb": mb }), false)
}
pub fn apply_jvm_preset(id: &str, preset: &str) -> Call {
    call("apply_jvm_preset", vec![id.into(), preset.into()])
}

pub struct Memory {
    pub head: String,
    pub recommended: bool,
    pub use_label: String,
    pub min_gb: f64,
    pub max_gb: f64,
    pub step_gb: f64,
    pub value_gb: f64,
    pub note: String,
}

/// The slider is in GB with 0.5 steps: from 1 up to the system maximum (at least 2).
pub fn memory(view: &Value, mc: &str) -> Memory {
    let cur = n(view, "memory_mb");
    let max = n(view, "max_mb").max(cur);
    let rec = n(view, "recommended_mb");
    let mods = n(view, "mod_count");
    let sys = n(view, "system_mb");
    let key = format!(
        "performance.suits{}{}",
        if mods > 0.0 { "_mods" } else { "" },
        if sys > 0.0 { "_system" } else { "" }
    );
    let (rm, sysm) = (
        format_memory(rec),
        if sys > 0.0 {
            format_memory(sys)
        } else {
            String::new()
        },
    );
    let vars = [
        ("memory", rm.as_str()),
        ("mc", mc),
        ("system", sysm.as_str()),
    ];
    let note = if mods > 0.0 {
        t_count(&key, mods as i64, &vars)
    } else {
        t_with(&key, &vars)
    };
    Memory {
        head: t("common.memory"),
        recommended: cur == rec,
        use_label: t_with(
            "instance_performance.use_gb",
            &[("gb", &format_memory(rec))],
        ),
        min_gb: 1.0,
        max_gb: 2f64.max(((max / 1024.0) * 2.0).floor() / 2.0),
        step_gb: 0.5,
        value_gb: (cur / 1024.0).min(max / 1024.0),
        note,
    }
}

/// Slider commit: GB → MB, rounded.
pub fn gb_to_mb(v: f64) -> i64 {
    (v * 1024.0).round() as i64
}

pub struct PresetOption {
    pub id: String,
    pub title: String,
    pub hint: String,
    pub fits: Option<String>,
}

pub struct Presets {
    pub head: String,
    pub custom_badge: Option<String>,
    pub options: Vec<PresetOption>,
    pub value: String,
    pub note: String,
}

pub fn presets(view: &Value) -> Presets {
    let mut options = vec![PresetOption {
        id: "none".into(),
        title: t("instance_performance.version_defaults"),
        hint: t("instance_performance.whatever_this_minecraft_version_ships_with"),
        fits: None,
    }];
    for p in view["presets"].as_array().into_iter().flatten() {
        options.push(PresetOption {
            id: s(p, "id").into(),
            title: s(p, "label").into(),
            hint: s(p, "hint").into(),
            fits: (s(p, "id") == s(view, "recommended_preset"))
                .then(|| t("instance_performance.fits_your_memory")),
        });
    }
    let custom = s(view, "preset") == "custom";
    let extra = view["extra_args"].as_array().map_or(0, Vec::len);
    Presets {
        head: t("instance_performance.java_tuning"),
        custom_badge: custom.then(|| t("instance_performance.your_own_arguments")),
        options,
        value: if custom {
            String::new()
        } else {
            s(view, "preset").into()
        },
        note: if custom {
            t("instance_performance.jvm_arguments_are_set_by_hand")
        } else if extra > 0 {
            t_with(
                "instance_performance.your_other_options_length_are_kept",
                &[("length", &extra.to_string())],
            )
        } else {
            t("instance_performance.presets_only_change_garbage_collection_memory")
        },
    }
}

pub struct Fast {
    pub head: String,
    pub button: String,
    pub enabled_for: bool,
    pub note: String,
}

/// Fast mode is Fabric's list: other loaders get the explanation.
pub fn fast(loader: &str) -> Fast {
    let ok = loader == "fabric";
    Fast {
        head: t("instance_performance.fast_mode"),
        button: t("instance_performance.add_performance_mods"),
        enabled_for: ok,
        note: t(if ok {
            "instance_performance.sodium_lithium_ferritecore_and_a_few"
        } else {
            "instance_performance.fast_mode_uses_fabric_switch_this"
        }),
    }
}

pub fn head() -> (String, String) {
    (
        t("instance_performance.performance"),
        t("instance_performance.memory_and_java_tuning_these_are"),
    )
}

/// Everything is disabled while saving or while the game runs.
pub fn locked(busy: bool, running: bool) -> bool {
    busy || running
}

pub fn recommended_badge() -> String {
    t("instance_performance.recommended")
}

pub fn dirty(view: &Value) -> bool {
    b(view, "custom")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::u5::testing::js_calls;

    fn view() -> Value {
        json!({"memory_mb": 4096, "max_mb": 16384, "recommended_mb": 6144, "mod_count": 120, "system_mb": 32768, "preset": "aikar", "recommended_preset": "g1",
            "presets": [{"id":"aikar","label":"Aikar","hint":"h"},{"id":"g1","label":"G1","hint":"h2"}], "extra_args": ["-Dx"]})
    }

    #[test]
    fn memory_slider_and_reason() {
        crate::i18n::set_locale("en");
        let m = memory(&view(), "1.21");
        assert!(!m.recommended);
        assert_eq!(
            (m.min_gb, m.max_gb, m.step_gb, m.value_gb),
            (1.0, 16.0, 0.5, 4.0)
        );
        assert!(m.use_label.contains("6 GB"));
        assert!(m.note.contains("6 GB") && m.note.contains("120") && m.note.contains("32 GB"));
        let mut v = view();
        v["memory_mb"] = json!(6144);
        assert!(memory(&v, "1.21").recommended);
        v["max_mb"] = json!(1024);
        v["memory_mb"] = json!(8192); // above what the machine reports: the slider still reaches it
        assert_eq!(memory(&v, "1.21").max_gb, 8.0);
        v["max_mb"] = json!(512);
        v["memory_mb"] = json!(512);
        assert_eq!(memory(&v, "1.21").max_gb, 2.0);
        assert_eq!(gb_to_mb(2.5), 2560);
    }

    #[test]
    fn reason_text_variants_exist() {
        crate::i18n::set_locale("en");
        let mut v = view();
        for (mods, sys) in [(0, 0), (5, 0), (0, 8192), (5, 8192)] {
            v["mod_count"] = json!(mods);
            v["system_mb"] = json!(sys);
            let note = memory(&v, "1.21").note;
            assert!(
                !note.contains('{') && !note.is_empty(),
                "{mods} {sys}: {note}"
            );
        }
    }

    #[test]
    fn presets_and_custom() {
        crate::i18n::set_locale("en");
        let p = presets(&view());
        assert_eq!(p.options.len(), 3);
        assert_eq!(p.options[0].id, "none");
        assert!(p.options[2].fits.is_some() && p.options[1].fits.is_none());
        assert_eq!(p.value, "aikar");
        assert!(p.note.contains('1'));
        let mut v = view();
        v["preset"] = json!("custom");
        let p = presets(&v);
        assert!(p.custom_badge.is_some() && p.value.is_empty());
        v["preset"] = json!("none");
        v["extra_args"] = json!([]);
        assert_eq!(
            presets(&v).note,
            t("instance_performance.presets_only_change_garbage_collection_memory")
        );
        assert!(dirty(&json!({"custom": true})));
    }

    #[test]
    fn fast_is_fabric_only() {
        crate::i18n::set_locale("en");
        assert!(fast("fabric").enabled_for && !fast("forge").enabled_for && !fast("").enabled_for);
        assert_ne!(fast("fabric").note, fast("forge").note);
        assert!(locked(true, false) && locked(false, true) && !locked(false, false));
    }

    #[test]
    fn calls_match_the_js() {
        assert_eq!(
            set_memory("i", 4096).args,
            vec![json!("i"), json!({"memory_mb": 4096})]
        );
        assert_eq!(
            apply_jvm_preset("i", "g1").args,
            vec![json!("i"), json!("g1")]
        );
        for c in ["update_instance", "get_performance", "apply_jvm_preset"] {
            assert!(js_calls("pages/instance/performance.js", c));
        }
        assert_eq!(get_performance("i").name, "get_performance");
        assert!(!head().0.is_empty() && !recommended_badge().is_empty());
    }
}
