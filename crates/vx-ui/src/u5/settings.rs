//! pages/instance/settings.js: per-instance settings as a sheet. Each control saves on change; custom Java and raw JVM
//! arguments run code, so the backend asks first (`confirm_required`) and only an explicit yes saves them.

use super::{call, Call};
use crate::bridge::ApiError;
use crate::i18n::t;
use serde_json::{json, Value};

pub const WINDOW_MAX: f64 = 16384.0;
pub const MEMORY_MIN: f64 = 512.0;
pub const MEMORY_STEP: f64 = 256.0;
pub const MEMORY_MAX: f64 = 1_048_576.0;

/// `update_instance(id, patch)`, then `(id, patch, true)` once the risks were confirmed.
pub fn update_instance(id: &str, patch: &Value, confirmed: bool) -> Call {
    let mut a = vec![json!(id), patch.clone()];
    if confirmed {
        a.push(json!(true));
    }
    call("update_instance", a)
}

pub enum SaveStep {
    Saved,
    /// Ask the person: the risks the backend listed; on yes call `update_instance(.., true)`, on no restore the field.
    Confirm(Vec<Value>),
    /// A toast with the backend's message; the field is restored.
    Fail(String),
}

pub fn after_save(res: Result<Value, ApiError>, confirmed: bool) -> SaveStep {
    match res {
        Ok(_) => SaveStep::Saved,
        Err(e) if e.code == "confirm_required" && !confirmed => {
            SaveStep::Confirm(e.details["risks"].as_array().cloned().unwrap_or_default())
        }
        Err(e) => SaveStep::Fail(e.message),
    }
}

/// The risk dialog (risk.js): red risks can run code you did not write.
pub struct RiskDialog {
    pub title: String,
    pub footer: String,
    pub cancel: String,
    pub confirm: String,
    pub danger: bool,
    pub blocks: Vec<RiskBlock>,
}

pub struct RiskBlock {
    pub banner: &'static str,
    pub title: String,
    pub detail: String,
    pub value: String,
    pub args: Vec<(String, String)>,
}

pub fn risk_dialog(risks: &[Value]) -> RiskDialog {
    let s = |v: &Value, k: &str| v[k].as_str().unwrap_or("").to_string();
    let red = risks.iter().any(|r| r["level"] == "red");
    RiskDialog {
        title: t(if red {
            "risk.this_can_run_code_you_did"
        } else {
            "risk.change_a_launch_setting"
        }),
        footer: t("risk.only_continue_if_you_know_where"),
        cancel: t("common.cancel"),
        confirm: t(if red {
            "risk.use_it_anyway"
        } else {
            "risk.save_the_change"
        }),
        danger: red,
        blocks: risks
            .iter()
            .map(|r| RiskBlock {
                banner: if r["level"] == "red" {
                    "danger"
                } else {
                    "warning"
                },
                title: s(r, "title"),
                detail: s(r, "detail"),
                value: s(r, "value"),
                args: r["args"].as_array().map_or(vec![], |a| {
                    a.iter().map(|x| (s(x, "arg"), s(x, "reason"))).collect()
                }),
            })
            .collect(),
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Stepper {
    pub min: f64,
    pub max: f64,
    pub step: f64,
    pub blank: bool,
}

pub const WIDTH: Stepper = Stepper {
    min: 0.0,
    max: WINDOW_MAX,
    step: 10.0,
    blank: true,
};
pub const HEIGHT: Stepper = WIDTH;
pub const MEMORY: Stepper = Stepper {
    min: MEMORY_MIN,
    max: MEMORY_MAX,
    step: MEMORY_STEP,
    blank: false,
};

/// A number change is saved rounded: `{ key: round(v) }`.
pub fn number_patch(key: &str, v: f64) -> Value {
    json!({ key: v.round() })
}
pub fn text_patch(key: &str, v: &str) -> Value {
    json!({ key: v })
}

pub struct Sheet {
    pub title: String,
    pub rows: Vec<SheetRow>,
}

pub struct SheetRow {
    pub key: &'static str,
    pub label: String,
    pub hint: String,
}

/// The sheets of the settings card: General for everyone; Java only for non-Horizon instances (a native game has no
/// heap, Java or JVM flags).
pub fn sheets(horizon: bool) -> Vec<Sheet> {
    let r = |key, label: String, hint: String| SheetRow { key, label, hint };
    let mut v = vec![Sheet {
        title: t("instance_settings.general"),
        rows: vec![
            r("name", t("common.name"), String::new()),
            r(
                "window",
                t("instance_settings.window_size"),
                t("instance_settings.leave_empty_for_the_game_default"),
            ),
            r(
                "preset",
                t("appearance.instance_preset"),
                t("appearance.instance_preset_hint"),
            ),
        ],
    }];
    if !horizon {
        v.push(Sheet {
            title: t("instance_settings.java"),
            rows: vec![
                r(
                    "memory_mb",
                    t("instance_settings.memory_mb"),
                    t("instance_settings.upper_limit_of_the_java_heap"),
                ),
                r(
                    "java_path",
                    t("instance_settings.java_path"),
                    t("instance_settings.leave_empty_to_use_the_java"),
                ),
                r(
                    "jvm_args",
                    t("instance_settings.jvm_arguments"),
                    t("instance_settings.replace_the_version_s_default_tuning"),
                ),
            ],
        });
    }
    v
}

pub fn placeholder(key: &str) -> String {
    match key {
        "java_path" => t("instance_settings.automatic"),
        "jvm_args" => t("instance_settings.use_the_version_defaults"),
        _ => String::new(),
    }
}

pub fn danger() -> (String, String, String) {
    (
        t("instance_settings.delete_title"),
        t("instance_settings.delete_text"),
        t("instance_settings.delete_action"),
    )
}

pub fn window_unit_labels() -> (String, String, String) {
    (
        t("instance_settings.window_width"),
        t("instance_settings.by"),
        t("instance_settings.window_height"),
    )
}

/// The instance preset select: "Current look" removes the binding. Options: current, then presets (built-in then saved,
/// instance looks excluded) and the instance's own look when it is the bound one.
pub fn preset_options(ui: &Value, instance_id: &str) -> (Vec<(String, String)>, String) {
    let tr = |k: &str| t(k);
    let key = crate::presets::binding_key(ui, instance_id);
    let bound = ui["instance_presets"][&key]
        .as_str()
        .unwrap_or("")
        .to_string();
    let mut o = vec![(String::new(), t("appearance.current_look"))];
    o.extend(
        crate::presets::all_presets(ui, &tr)
            .into_iter()
            .map(|p| (p.id, p.name)),
    );
    if let Some(p) = ui["presets"].as_array().and_then(|a| {
        a.iter().find(|p| {
            p["id"]
                .as_str()
                .is_some_and(|id| crate::presets::is_instance_look(id) && id == bound)
        })
    }) {
        o.push((
            p["id"].as_str().unwrap_or("").into(),
            p["name"].as_str().unwrap_or("").into(),
        ));
    }
    (o, bound)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::u5::testing::{js, js_calls};

    #[test]
    fn limits_match_the_js() {
        let src = js("pages/instance/settings.js");
        for (name, v) in [
            ("WINDOW_MAX", WINDOW_MAX),
            ("MEMORY_MIN", MEMORY_MIN),
            ("MEMORY_STEP", MEMORY_STEP),
            ("MEMORY_MAX", MEMORY_MAX),
        ] {
            let n = format!("{}", v as i64);
            let want = if n.len() > 4 && v >= 1_000_000.0 {
                "1048576".into()
            } else {
                n
            };
            assert!(src.contains(&format!("{name} = {want}")), "{name}");
        }
        assert!(js_calls("pages/instance/settings.js", "update_instance"));
    }

    #[test]
    fn confirm_flow() {
        let risk = ApiError {
            code: "confirm_required".into(),
            message: "m".into(),
            details: json!({"risks": [{"level":"red","title":"Java","detail":"d","value":"/x/java"}]}),
        };
        match after_save(Err(risk.clone()), false) {
            SaveStep::Confirm(r) => assert_eq!(r.len(), 1),
            _ => panic!(),
        }
        // asked twice is an error, not a loop
        assert!(matches!(after_save(Err(risk), true), SaveStep::Fail(_)));
        let other = ApiError {
            code: "bad".into(),
            message: "Nope".into(),
            details: json!({}),
        };
        assert!(matches!(after_save(Err(other), false), SaveStep::Fail(m) if m == "Nope"));
        assert!(matches!(after_save(Ok(json!({})), false), SaveStep::Saved));
        assert_eq!(
            update_instance("i", &json!({"jvm_args":"x"}), false)
                .args
                .len(),
            2
        );
        assert_eq!(update_instance("i", &json!({}), true).args[2], json!(true));
    }

    #[test]
    fn risk_dialog_words() {
        crate::i18n::set_locale("en");
        let d = risk_dialog(&[
            json!({"level":"red","title":"T","detail":"D","args":[{"arg":"-javaagent","reason":"runs code"}]}),
            json!({"level":"amber","title":"A"}),
        ]);
        assert!(
            d.danger
                && d.title == t("risk.this_can_run_code_you_did")
                && d.confirm == t("risk.use_it_anyway")
        );
        assert_eq!(d.blocks[0].banner, "danger");
        assert_eq!(d.blocks[0].args[0].0, "-javaagent");
        assert_eq!(d.blocks[1].banner, "warning");
        let q = risk_dialog(&[json!({"level":"amber","title":"A"})]);
        assert!(!q.danger && q.confirm == t("risk.save_the_change"));
    }

    #[test]
    fn sheets_and_steppers() {
        crate::i18n::set_locale("en");
        assert_eq!(sheets(false).len(), 2);
        assert_eq!(sheets(true).len(), 1); // a native game: no heap, Java or JVM flags
        assert_eq!(
            number_patch("memory_mb", 2047.6),
            json!({"memory_mb": 2048.0})
        );
        assert_eq!(text_patch("name", "x"), json!({"name": "x"}));
        let (w, m) = (WIDTH, MEMORY);
        assert!(w.blank && !m.blank);
        assert_eq!(placeholder("java_path"), "Automatic");
        assert_eq!(placeholder("name"), "");
        assert!(!danger().0.is_empty() && !window_unit_labels().1.is_empty());
    }

    #[test]
    fn preset_row_lists_current_look_first_and_the_bound_instance_look() {
        crate::i18n::set_locale("en");
        let ui = json!({"layout":"vortex","presets":[{"id":"u-1","name":"Mine","values":{}},{"id":"i-abc","name":"Look","values":{}}],"instance_presets":{"inst":"i-abc"}});
        let (o, bound) = preset_options(&ui, "inst");
        assert_eq!(bound, "i-abc");
        assert_eq!(o[0].0, "");
        assert!(o.iter().any(|(id, _)| id == "u-1"));
        assert_eq!(o.last().unwrap().0, "i-abc"); // the instance's own look is offered only while bound
        let (o, _) = preset_options(&ui, "other");
        assert!(!o.iter().any(|(id, _)| id == "i-abc"));
        let ui = json!({"layout":"crit","presets":[],"instance_presets":{"crit_inst":"midnight"}});
        assert_eq!(preset_options(&ui, "inst").1, "midnight"); // other layouts bind under <layout>_<id>
    }
}
