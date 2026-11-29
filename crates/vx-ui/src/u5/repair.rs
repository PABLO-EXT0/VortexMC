//! pages/instance/repair.js: re-download only damaged game files, reinstall the loader, reset config (with a backup you
//! can restore). Nothing here changes a file except through the named calls.

use super::{b, call, n, s, Call};
use crate::i18n::{t, t_with};
use serde_json::Value;

pub fn get_verify_report(id: &str) -> Call {
    call("get_verify_report", vec![id.into()])
}
pub fn verify_instance_files(id: &str) -> Call {
    call("verify_instance_files", vec![id.into()])
}
pub fn repair_instance(id: &str) -> Call {
    call("repair_instance", vec![id.into()])
}
pub fn reinstall_loader(id: &str) -> Call {
    call("reinstall_loader", vec![id.into()])
}
pub fn reset_instance_config(id: &str) -> Call {
    call("reset_instance_config", vec![id.into()])
}
/// `backup` is what `reset_instance_config` returned.
pub fn restore_instance_config(id: &str, backup: &Value) -> Call {
    call("restore_instance_config", vec![id.into(), backup.clone()])
}

/// One line a person can read: what was checked and what was found.
pub fn verify_text(report: Option<&Value>) -> String {
    let Some(r) = report else {
        return t("instance_repair.compares_the_game_files_and_installed");
    };
    let (f, m) = (&r["files"], &r["mods"]);
    if !b(f, "installed") {
        return t("instance_repair.the_game_is_not_downloaded_yet");
    }
    let num = |v: &Value, k: &str| (n(v, k) as i64).to_string();
    let damaged = if n(f, "damaged_count") > 0.0 {
        format!("{} damaged", num(f, "damaged_count"))
    } else {
        t("instance_repair.none_damaged")
    };
    let modified = if n(m, "modified_count") > 0.0 {
        t_with(
            "instance_repair.modified_count_modified_since_install",
            &[("modified_count", &num(m, "modified_count"))],
        )
    } else {
        t("instance_repair.none_modified")
    };
    [
        t_with(
            "instance_repair.checked_game_files_checked",
            &[("checked", &num(f, "checked"))],
        ),
        damaged,
        t_with(
            "instance_repair.checked_mods_checked",
            &[("checked", &num(m, "checked"))],
        ),
        modified,
    ]
    .join(" · ")
}

/// Up to five damaged files and five modified mods, "name: reason".
pub fn verify_detail(report: Option<&Value>) -> Vec<String> {
    let Some(r) = report.filter(|r| !b(r, "ok")) else {
        return vec![];
    };
    let list = |v: &Value, name: &str| -> Vec<String> {
        v.as_array()
            .map(|a| {
                a.iter()
                    .take(5)
                    .map(|d| format!("{}: {}", s(d, name), s(d, "reason")))
                    .collect()
            })
            .unwrap_or_default()
    };
    let mut out = list(&r["files"]["damaged"], "name");
    out.extend(list(&r["mods"]["modified"], "title"));
    out
}

pub fn verdict(report: Option<&Value>) -> Option<(String, &'static str)> {
    report.map(|r| {
        (
            t(if b(r, "ok") {
                "instance_repair.all_good"
            } else {
                "instance_repair.needs_a_look"
            }),
            if b(r, "ok") { "ok" } else { "warn" },
        )
    })
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Job {
    Verify,
    Files,
    Loader,
    Reset,
}

pub struct RepairRow {
    pub job: Job,
    pub title: String,
    pub text: String,
    pub button: String,
    pub icon: &'static str,
}

/// Rows in order; "Reinstall the loader" only for a modded instance.
pub fn rows(loader: &str, report: Option<&Value>) -> Vec<RepairRow> {
    let mut v = vec![
        RepairRow {
            job: Job::Verify,
            title: t("instance_repair.verify_files"),
            text: verify_text(report),
            button: t("instance_repair.verify_files"),
            icon: "shield-check",
        },
        RepairRow {
            job: Job::Files,
            title: t("instance_repair.repair_game_files"),
            text: t("instance_repair.checks_the_game_libraries_and_assets"),
            button: t("instance_repair.repair_files"),
            icon: "hard-drive",
        },
    ];
    if !loader.is_empty() {
        let mut name = loader.to_string();
        name[..1].make_ascii_uppercase();
        v.push(RepairRow {
            job: Job::Loader,
            title: t("instance_repair.reinstall_the_loader"),
            text: t_with(
                "instance_repair.downloads_value1_again_your_mods_and",
                &[("value1", &name)],
            ),
            button: t("instance_repair.reinstall_loader"),
            icon: "refresh-cw",
        });
    }
    v.push(RepairRow {
        job: Job::Reset,
        title: t("instance_repair.reset_config"),
        text: t("instance_repair.puts_every_mod_setting_back_to"),
        button: t("instance_repair.reset_config"),
        icon: "rotate-ccw",
    });
    v
}

pub fn reset_dialog() -> (String, String, String) {
    (
        t("instance_repair.reset_the_config_folder"),
        t("instance_repair.every_mod_setting_in_this_instance"),
        t("instance_repair.reset_config"),
    )
}

/// What a finished job says: the task's own message, or a fixed line.
pub fn done_text(job: Job, message: &str) -> String {
    match job {
        Job::Files if message.is_empty() => t("instance_repair.game_files_are_fine"),
        Job::Files => message.into(),
        Job::Loader => t("instance_repair.loader_reinstalled"),
        _ => message.into(),
    }
}

pub fn failed_text(job: Job, error: &str) -> String {
    if !error.is_empty() {
        return error.into();
    }
    match job {
        Job::Verify => t("instance_repair.the_check_did_not_finish"),
        _ => t("common.that_did_not_work"),
    }
}

pub fn config_reset_toast() -> String {
    t("instance_repair.config_reset")
}
pub fn config_restored_toast() -> String {
    t("instance_repair.config_restored")
}

/// Buttons are off while a job runs or the game is running.
pub fn off(busy: bool, running: bool) -> bool {
    busy || running
}

pub fn head() -> (String, String) {
    (
        t("common.repair"),
        t("instance_repair.fixes_for_an_instance_that_will"),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::u5::testing::js_calls;
    use serde_json::json;

    fn report(ok: bool) -> Value {
        json!({"ok": ok, "files": {"installed": true, "checked": 100, "damaged_count": if ok {0} else {2}, "damaged": [{"name":"a.jar","reason":"hash"},{"name":"b","reason":"size"}]},
            "mods": {"checked": 12, "modified_count": if ok {0} else {1}, "modified": [{"title":"Sodium","reason":"changed"}]}})
    }

    #[test]
    fn verify_lines() {
        crate::i18n::set_locale("en");
        assert_eq!(
            verify_text(None),
            t("instance_repair.compares_the_game_files_and_installed")
        );
        assert_eq!(
            verify_text(Some(&json!({"files":{"installed":false},"mods":{}}))),
            t("instance_repair.the_game_is_not_downloaded_yet")
        );
        let good = verify_text(Some(&report(true)));
        assert!(good.contains("100") && good.contains("12") && good.matches(" · ").count() == 3);
        assert!(verify_text(Some(&report(false))).contains("2 damaged"));
        assert_eq!(verify_detail(Some(&report(true))).len(), 0);
        assert_eq!(
            verify_detail(Some(&report(false))),
            ["a.jar: hash", "b: size", "Sodium: changed"]
        );
        assert_eq!(verdict(Some(&report(true))).unwrap().1, "ok");
        assert_eq!(verdict(Some(&report(false))).unwrap().1, "warn");
        assert!(verdict(None).is_none());
    }

    #[test]
    fn detail_is_capped_at_five_each() {
        let many: Vec<Value> = (0..9)
            .map(|i| json!({"name": format!("f{i}"), "reason": "x"}))
            .collect();
        let r = json!({"ok": false, "files": {"damaged": many}, "mods": {"modified": []}});
        assert_eq!(verify_detail(Some(&r)).len(), 5);
    }

    #[test]
    fn rows_depend_on_the_loader() {
        crate::i18n::set_locale("en");
        let r = rows("", None);
        assert_eq!(
            r.iter().map(|x| x.job).collect::<Vec<_>>(),
            [Job::Verify, Job::Files, Job::Reset]
        );
        let r = rows("fabric", None);
        assert_eq!(r.len(), 4);
        assert!(r[2].text.contains("Fabric"));
        assert!(off(true, false) && off(false, true) && !off(false, false));
    }

    #[test]
    fn texts_after_a_job() {
        crate::i18n::set_locale("en");
        assert_eq!(
            done_text(Job::Files, ""),
            t("instance_repair.game_files_are_fine")
        );
        assert_eq!(done_text(Job::Files, "3 files"), "3 files");
        assert_eq!(
            done_text(Job::Loader, ""),
            t("instance_repair.loader_reinstalled")
        );
        assert_eq!(
            failed_text(Job::Verify, ""),
            t("instance_repair.the_check_did_not_finish")
        );
        assert_eq!(failed_text(Job::Files, ""), t("common.that_did_not_work"));
        assert_eq!(failed_text(Job::Files, "boom"), "boom");
        assert!(
            !reset_dialog().0.is_empty()
                && !config_reset_toast().is_empty()
                && !config_restored_toast().is_empty()
                && !head().0.is_empty()
        );
    }

    #[test]
    fn calls_match_the_js() {
        for c in [
            "get_verify_report",
            "verify_instance_files",
            "reset_instance_config",
            "restore_instance_config",
            "repair_instance",
            "reinstall_loader",
        ] {
            assert!(js_calls("pages/instance/repair.js", c), "{c}");
        }
        let b = json!({"id": "bk"});
        assert_eq!(restore_instance_config("i", &b).args, vec![json!("i"), b]);
        assert_eq!(
            (
                get_verify_report("i").name,
                verify_instance_files("i").name,
                repair_instance("i").name,
                reinstall_loader("i").name,
                reset_instance_config("i").name
            ),
            (
                "get_verify_report",
                "verify_instance_files",
                "repair_instance",
                "reinstall_loader",
                "reset_instance_config"
            )
        );
    }
}
