//! The part of components/health.js the instance page needs: severity words and kinds, evidence text, the fix flow
//! and the Undo of a fix. (health.js itself belongs to U7; this is the same data, so one copy can replace it.)

use super::{call, s, Call};
use crate::i18n::t;
use serde_json::{json, Value};

/// red = will not launch, amber = likely problem, blue = tip: (label, badge kind, banner kind, icon).
pub fn sev(level: &str) -> Option<(String, &'static str)> {
    match level {
        "red" => Some((t("health.will_not_launch"), "bad")),
        "amber" => Some((t("health.likely_problem"), "warn")),
        "blue" => Some((t("health.tip"), "info")),
        _ => None,
    }
}

pub fn sev_banner(level: &str) -> &'static str {
    match level {
        "red" => "danger",
        "amber" => "warning",
        _ => "info",
    }
}

pub fn sev_icon(level: &str) -> &'static str {
    match level {
        "red" => "circle-x",
        "amber" => "triangle-alert",
        _ => "info",
    }
}

pub fn evidence(e: &str) -> String {
    match e {
        "declared" => t("health.declared_by_the_mod_or_by"),
        "heuristic" => t("health.our_own_guess_it_may_be"),
        _ => String::new(),
    }
}

pub fn fix_icon(kind: &str) -> &'static str {
    match kind {
        "disable" => "eye-off",
        "enable" => "eye",
        "remove" => "trash-2",
        "update" => "download",
        "find" => "search",
        "repair" => "hard-drive",
        "set_memory" => "cpu",
        _ => "",
    }
}

pub fn fix_health_issue(id: &str, finding: &str, index: usize) -> Call {
    call(
        "fix_health_issue",
        vec![id.into(), finding.into(), index.into()],
    )
}
pub fn launch_safe_mode(id: &str) -> Call {
    call("launch_safe_mode", vec![id.into()])
}

/// What running fix `index` does first: some fixes are navigation, not a call.
pub enum Fix {
    Go(String),
    Call(Call),
}

pub fn run_fix(instance: &str, finding: &Value, index: usize) -> Fix {
    let fix = &finding["fixes"][index];
    let enc = crate::router::percent_encode(instance);
    match s(fix, "type") {
        "find" => Fix::Go(format!(
            "#/discover?instance={enc}&q={}",
            crate::router::percent_encode(s(fix, "query"))
        )),
        "horizon_prepare" => Fix::Go(format!("#/instance?id={enc}&tab=mods")),
        _ => Fix::Call(fix_health_issue(instance, s(finding, "id"), index)),
    }
}

/// The calls that undo a finished fix (`res.undo`): the JS `undo()` as a list.
pub fn undo_calls(instance: &str, u: &Value) -> Vec<Call> {
    let strs = |k: &str| -> Vec<String> {
        u[k].as_array()
            .map(|a| {
                a.iter()
                    .filter_map(Value::as_str)
                    .map(String::from)
                    .collect()
            })
            .unwrap_or_default()
    };
    match s(u, "kind") {
        k @ ("enable" | "disable") => strs("paths")
            .iter()
            .map(|p| {
                call(
                    "set_mod_enabled",
                    vec![instance.into(), json!(p), (k == "enable").into()],
                )
            })
            .collect(),
        "change" => strs("change_ids")
            .iter()
            .rev()
            .map(|c| call("undo_mod_change", vec![instance.into(), json!(c)]))
            .collect(),
        "horizon_on" => strs("files")
            .iter()
            .map(|f| {
                call(
                    "horizon_native_toggle",
                    vec![instance.into(), json!(f), true.into()],
                )
            })
            .collect(),
        "trash" => strs("ids")
            .iter()
            .map(|i| call("restore_trash", vec![json!(i)]))
            .collect(),
        // an undo restores an earlier value, so no new question
        "patch" => vec![call(
            "update_instance",
            vec![instance.into(), u["patch"].clone(), true.into()],
        )],
        _ => vec![],
    }
}

/// The safe-mode confirmation (safemode.js).
pub fn safe_mode_dialog(name: &str, horizon: bool) -> (String, String, String) {
    (
        crate::i18n::t_with("safemode.start_name_in_safe_mode", &[("name", name)]),
        t(if horizon {
            "safemode.horizon_body"
        } else {
            "safemode.every_mod_is_turned_off_for"
        }),
        t("common.start_in_safe_mode"),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::u5::testing::{js, js_calls};

    #[test]
    fn severity_words() {
        crate::i18n::set_locale("en");
        assert_eq!(sev("red").unwrap().1, "bad");
        assert_eq!(sev("blue").unwrap().1, "info");
        assert!(sev("").is_none());
        assert_eq!(
            (sev_banner("red"), sev_banner("amber"), sev_banner("blue")),
            ("danger", "warning", "info")
        );
        assert_eq!(fix_icon("set_memory"), "cpu");
        assert!(evidence("heuristic") != evidence("declared"));
    }

    #[test]
    fn fixes_navigate_or_call() {
        let f = json!({"id":"f1","fixes":[{"type":"find","query":"a b"},{"type":"disable"},{"type":"horizon_prepare"}]});
        assert!(matches!(run_fix("i", &f, 0), Fix::Go(h) if h == "#/discover?instance=i&q=a%20b"));
        let Fix::Call(c) = run_fix("i", &f, 1) else {
            panic!()
        };
        assert_eq!(
            (c.name, c.args),
            ("fix_health_issue", vec![json!("i"), json!("f1"), json!(1)])
        );
        assert!(matches!(run_fix("i", &f, 2), Fix::Go(h) if h == "#/instance?id=i&tab=mods"));
        assert!(js_calls("components/health.js", "fix_health_issue"));
    }

    #[test]
    fn undo_matches_the_js_table() {
        let u = |v: Value| undo_calls("i", &v);
        let c = u(json!({"kind":"disable","paths":["a","b"]}));
        assert_eq!(c.len(), 2);
        assert_eq!(c[0].args, vec![json!("i"), json!("a"), json!(false)]);
        assert_eq!(
            u(json!({"kind":"enable","paths":["a"]}))[0].args[2],
            json!(true)
        );
        let c = u(json!({"kind":"change","change_ids":["1","2"]}));
        assert_eq!(c[0].args[1], json!("2")); // newest first
        assert_eq!(
            u(json!({"kind":"trash","ids":["t"]}))[0].name,
            "restore_trash"
        );
        assert_eq!(
            u(json!({"kind":"horizon_on","files":["f"]}))[0].name,
            "horizon_native_toggle"
        );
        let c = u(json!({"kind":"patch","patch":{"memory_mb":2048}}));
        assert_eq!(
            c[0].args,
            vec![json!("i"), json!({"memory_mb":2048}), json!(true)]
        );
        assert!(u(json!({"kind":"?"})).is_empty());
        for k in [
            "'enable'",
            "'change'",
            "'horizon_on'",
            "'trash'",
            "'patch'",
            "'history'",
        ] {
            assert!(js("components/health.js").contains(k));
        }
    }

    #[test]
    fn safe_mode_copy() {
        crate::i18n::set_locale("en");
        let (title, body, ok) = safe_mode_dialog("Pack", false);
        assert!(title.contains("Pack") && !body.is_empty() && ok == t("common.start_in_safe_mode"));
        assert_ne!(safe_mode_dialog("x", true).1, body);
        assert_eq!(launch_safe_mode("i").name, "launch_safe_mode");
        assert!(js_calls("components/safemode.js", "launch_safe_mode"));
    }
}
