//! pages/instance/issues.js: what the pre-launch checker found, in plain words, with one-click fixes and a way to ignore
//! a warning (with a reason).

use super::health::{evidence, fix_icon, sev, sev_banner};
use super::{b, call, n, s, Call};
use crate::i18n::{t, t_count, t_with};
use crate::kit::format::time_ago;
use crate::kit::play::loader_name;
use serde_json::Value;

pub const REASON_MAX: usize = 200;

pub fn check_health(id: &str) -> Call {
    call("check_health", vec![id.into()])
}
pub fn ignore_health_issue(id: &str, finding: &str, reason: &str) -> Call {
    call(
        "ignore_health_issue",
        vec![id.into(), finding.into(), reason.into()],
    )
}
pub fn unignore_health_issue(id: &str, finding: &str) -> Call {
    call("unignore_health_issue", vec![id.into(), finding.into()])
}

pub struct Ask {
    pub title: String,
    pub body: String,
    pub placeholder: String,
    pub aria: String,
    pub ok: String,
    pub cancel: String,
}

pub fn ask_reason(finding: &Value) -> Ask {
    Ask {
        title: t("instance_issues.ignore_this_warning_2"),
        body: t_with(
            "instance_issues.title_will_stop_counting_for_this",
            &[("title", s(finding, "title"))],
        ),
        placeholder: t("instance_issues.for_example_this_pack_always_shows"),
        aria: t("instance_issues.why_are_you_ignoring_this"),
        ok: t("instance_issues.ignore_this_warning"),
        cancel: t("common.cancel"),
    }
}

/// Enter or the button: a blank reason refocuses the field; otherwise the trimmed reason, at most 200 characters.
pub fn reason(input: &str) -> Option<String> {
    let r = input.trim();
    (!r.is_empty()).then(|| r.chars().take(REASON_MAX).collect())
}

#[derive(Debug, PartialEq)]
pub struct FixButton {
    pub label: String,
    pub icon: &'static str,
    pub primary: bool,
    pub disabled: bool,
}

pub struct Finding {
    pub id: String,
    pub title: String,
    pub detail: String,
    pub banner: &'static str,
    pub mods: String,
    pub severity: String,
    pub severity_kind: &'static str,
    pub evidence: String,
    pub ignored_reason: Option<String>,
    pub fixes: Vec<FixButton>,
    pub ignore: Option<String>,
    pub unignore: Option<String>,
}

/// At most four mod names, then "and N more".
pub fn mod_names(f: &Value) -> String {
    let mods: Vec<&str> = f["mods_involved"]
        .as_array()
        .map_or(vec![], |a| a.iter().map(|m| s(m, "title")).collect());
    if mods.len() > 4 {
        t_count(
            "issues.and_more",
            (mods.len() - 4) as i64,
            &[("names", &mods[..4].join(", "))],
        )
    } else {
        mods.join(", ")
    }
}

/// `busy`: a fix or an ignore is running; `running`: the game is running (every fix except "find" waits for it to stop).
pub fn finding(f: &Value, ignored: bool, busy: bool, running: bool) -> Finding {
    let level = s(f, "severity");
    let (label, kind) = sev(level).unwrap_or_default();
    let off = busy || running;
    let fixes = if ignored {
        vec![]
    } else {
        f["fixes"]
            .as_array()
            .into_iter()
            .flatten()
            .enumerate()
            .map(|(i, fx)| FixButton {
                label: s(fx, "label").into(),
                icon: fix_icon(s(fx, "type")),
                primary: i == 0,
                disabled: s(fx, "type") != "find" && off,
            })
            .collect()
    };
    Finding {
        id: s(f, "id").into(),
        title: s(f, "title").into(),
        detail: s(f, "detail").into(),
        banner: sev_banner(level),
        mods: mod_names(f),
        severity: label,
        severity_kind: kind,
        evidence: evidence(s(f, "evidence")),
        ignored_reason: ignored.then(|| {
            t_with(
                "instance_issues.ignored_reason",
                &[("reason", s(f, "reason"))],
            )
        }),
        fixes,
        ignore: (!ignored).then(|| t("instance_issues.ignore")),
        unignore: ignored.then(|| t("instance_issues.stop_ignoring")),
    }
}

pub struct Head {
    pub title: String,
    pub sub: String,
    pub safe_mode: String,
    pub check_again: String,
    pub running_banner: Option<String>,
}

pub fn head(report: &Value, running: bool, now: i64, offset: i64) -> Head {
    let empty = report["findings"].as_array().is_none_or(Vec::is_empty);
    let checked = checked_text(report, now, offset);
    Head {
        title: t("instance_issues.issues"),
        sub: if empty {
            t("instance_issues.nothing_to_fix")
        } else {
            t_with(
                "instance_issues.length_to_look_at_checked",
                &[
                    (
                        "length",
                        &report["findings"]
                            .as_array()
                            .map_or(0, Vec::len)
                            .to_string(),
                    ),
                    ("checked", &checked),
                ],
            )
        },
        safe_mode: t("common.start_in_safe_mode"),
        check_again: t("instance_issues.check_again"),
        running_banner: running.then(|| t("instance_issues.stop_the_game_to_apply_fixes")),
    }
}

pub fn checked_text(report: &Value, now: i64, offset: i64) -> String {
    let c = n(&report["summary"], "checked");
    if c > 0.0 {
        t_with(
            "instance_issues.last_checked_ago",
            &[("ago", &time_ago(c as i64, now, offset))],
        )
    } else {
        String::new()
    }
}

/// The all-clear card.
pub fn empty_card(report: &Value, instance: &Value, now: i64, offset: i64) -> (String, String) {
    let checked = checked_text(report, now, offset);
    let line = if s(instance, "type") == "horizon" {
        format!("{checked}.")
    } else {
        let loader = if s(instance, "loader").is_empty() {
            "vanilla".to_string()
        } else {
            loader_name(s(instance, "loader"))
        };
        t_count(
            "issues.checked_loader",
            n(report, "mods") as i64,
            &[
                ("checked", &checked),
                ("loader", &loader),
                ("mc", s(instance, "mc_version")),
            ],
        )
    };
    (t("instance_issues.no_issues_found"), line)
}

pub fn ignored_toggle(count: usize, shown: bool) -> String {
    t_count(
        if shown {
            "issues.hide_ignored"
        } else {
            "issues.show_ignored"
        },
        count as i64,
        &[],
    )
}
pub fn ignored_toast() -> String {
    t("instance_issues.ignored_it_stays_listed_under_ignored")
}

/// The tab's alert dot: red or amber findings (anything but tips).
pub fn blocking(report: &Value) -> usize {
    report["findings"].as_array().map_or(0, |a| {
        a.iter().filter(|f| s(f, "severity") != "blue").count()
    })
}

pub fn count_badge(report: &Value) -> (usize, bool) {
    (
        report["findings"].as_array().map_or(0, Vec::len),
        blocking(report) > 0,
    )
}

pub fn can_ignore(busy: bool) -> bool {
    !busy
}

pub fn has_ignored(report: &Value) -> bool {
    report["ignored"].as_array().is_some_and(|a| !a.is_empty()) && !b(report, "none")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::u5::testing::{js, js_calls};
    use serde_json::json;

    fn f() -> Value {
        json!({"id":"f1","severity":"amber","title":"Wrong loader","detail":"d","evidence":"declared",
            "mods_involved":[{"title":"A"},{"title":"B"},{"title":"C"},{"title":"D"},{"title":"E"},{"title":"F"}],
            "fixes":[{"type":"disable","label":"Turn off"},{"type":"find","label":"Find"}]})
    }

    #[test]
    fn names_cap_at_four() {
        crate::i18n::set_locale("en");
        assert_eq!(
            mod_names(&json!({"mods_involved":[{"title":"A"},{"title":"B"}]})),
            "A, B"
        );
        let n = mod_names(&f());
        assert!(n.starts_with("A, B, C, D") && n.contains('2'));
        assert_eq!(mod_names(&json!({})), "");
    }

    #[test]
    fn fix_buttons_wait_for_the_game_except_find() {
        crate::i18n::set_locale("en");
        let x = finding(&f(), false, false, true);
        assert_eq!(x.banner, "warning");
        assert_eq!(
            x.fixes[0],
            FixButton {
                label: "Turn off".into(),
                icon: "eye-off",
                primary: true,
                disabled: true
            }
        );
        assert!(!x.fixes[1].disabled && !x.fixes[1].primary); // Find still works while the game runs
        assert!(x.ignore.is_some() && x.unignore.is_none());
        let y = finding(
            &json!({"id":"f","severity":"blue","reason":"mine"}),
            true,
            false,
            false,
        );
        assert!(
            y.fixes.is_empty()
                && y.unignore.is_some()
                && y.ignored_reason.unwrap().contains("mine")
        );
    }

    #[test]
    fn reason_is_required_and_trimmed() {
        assert_eq!(reason("   "), None);
        assert_eq!(reason(" ok "), Some("ok".into()));
        assert_eq!(reason(&"x".repeat(300)).unwrap().len(), REASON_MAX);
        assert!(js("pages/instance/issues.js").contains(&format!("maxlength: '{REASON_MAX}'")));
        crate::i18n::set_locale("en");
        assert!(ask_reason(&f()).body.contains("Wrong loader"));
    }

    #[test]
    fn head_and_empty_card() {
        crate::i18n::set_locale("en");
        let r =
            json!({"findings": [f()], "ignored": [], "summary": {"checked": 100.0}, "mods": 12});
        let h = head(&r, true, 160, 0);
        assert!(h.sub.contains('1') && h.running_banner.is_some());
        let none =
            json!({"findings": [], "ignored": [{"id":"x"}], "summary": {"checked": 0}, "mods": 12});
        assert_eq!(
            head(&none, false, 0, 0).sub,
            t("instance_issues.nothing_to_fix")
        );
        let (title, line) =
            empty_card(&none, &json!({"loader":"fabric","mc_version":"1.21"}), 0, 0);
        assert_eq!(title, t("instance_issues.no_issues_found"));
        assert!(line.contains("Fabric") && line.contains("1.21"));
        assert!(empty_card(&none, &json!({"type":"horizon"}), 0, 0)
            .1
            .ends_with('.'));
        assert!(has_ignored(&none) && !has_ignored(&r));
        assert_ne!(ignored_toggle(2, true), ignored_toggle(2, false));
    }

    #[test]
    fn tab_badge_alerts_only_on_red_or_amber() {
        let tips = json!({"findings": [{"severity":"blue"},{"severity":"blue"}]});
        assert_eq!(count_badge(&tips), (2, false));
        assert_eq!(
            count_badge(&json!({"findings": [{"severity":"red"},{"severity":"blue"}]})),
            (2, true)
        );
        assert!(can_ignore(false) && !can_ignore(true));
    }

    #[test]
    fn calls_match_the_js() {
        for c in [
            "check_health",
            "ignore_health_issue",
            "unignore_health_issue",
        ] {
            assert!(js_calls("pages/instance/issues.js", c), "{c}");
        }
        assert_eq!(
            ignore_health_issue("i", "f", "why").args,
            vec![json!("i"), json!("f"), json!("why")]
        );
        assert_eq!(unignore_health_issue("i", "f").args.len(), 2);
        assert_eq!(check_health("i").name, "check_health");
        assert!(js("pages/instance/issues.js").contains("e.key === 'Enter'"));
    }
}
