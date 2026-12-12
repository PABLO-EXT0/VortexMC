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

}
