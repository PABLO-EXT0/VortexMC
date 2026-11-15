//! pages/instance/modpack.js: which pack this instance came from, updates and version switching, and export.

use super::{b, call, s, Call};
use crate::i18n::{t, t_with};
use serde_json::Value;

pub fn get_modpack_info(id: &str) -> Call {
    call("get_modpack_info", vec![id.into()])
}
pub fn check_modpack_update(id: &str) -> Call {
    call("check_modpack_update", vec![id.into()])
}
pub fn update_modpack(id: &str, version: &str) -> Call {
    call("update_modpack", vec![id.into(), version.into()])
}

pub fn source_label(src: &str) -> String {
    match src {
        "modrinth" => t("common.modrinth"),
        "curseforge" => t("common.curseforge"),
        "file" => t("instance_modpack.a_file"),
        o => o.into(),
    }
}

pub struct Card {
    pub title: String,
    pub sub: String,
    pub update_button: Option<String>,
    pub check_button: Option<(String, bool)>,
    pub versions: Option<String>,
    pub browse: Option<String>,
    pub export: String,
    pub from_file_note: Option<String>,
    pub update_badge: Option<(String, String)>,
    pub stop_note: Option<String>,
}

/// `info`: `get_modpack_info` (null when the instance is not from a pack); `update`: `check_modpack_update`.
pub fn card(
    info: Option<&Value>,
    update: Option<&Value>,
    checking: bool,
    busy: bool,
    running: bool,
) -> Card {
    let off = busy || running;
    let avail = update.filter(|u| b(u, "available"));
    let can_update = info.is_some_and(|i| b(i, "can_update"));
    let latest = |u: &Value| {
        let l = &u["latest"];
        if s(l, "number").is_empty() {
            s(l, "name")
        } else {
            s(l, "number")
        }
        .to_string()
    };
    Card {
        title: t("instance_modpack.modpack"),
        sub: match info {
            Some(i) => {
                let name = if s(i, "version").is_empty() {
                    s(i, "name").to_string()
                } else {
                    format!("{} {}", s(i, "name"), s(i, "version"))
                };
                t_with(
                    "modpack.from",
                    &[("name", &name), ("source", &source_label(s(i, "source")))],
                )
            }
            None => t("instance_modpack.this_instance_was_not_installed_from"),
        },
        update_button: avail.filter(|_| can_update).map(|u| {
            t_with(
                "instance_modpack.update_to_number",
                &[("number", &latest(u))],
            )
        }),
        check_button: (can_update && avail.is_none()).then(|| {
            (
                t(if checking {
                    "instance_modpack.checking"
                } else {
                    "instance_modpack.check_for_updates"
                }),
                off || checking,
            )
        }),
        versions: can_update.then(|| t("instance_modpack.versions")),
        browse: info
            .is_none()
            .then(|| t("instance_modpack.browse_modpacks")),
        export: t("common.export"),
        from_file_note: (info.is_some() && !can_update)
            .then(|| t("instance_modpack.installed_from_a_file_so_it")),
        update_badge: info.and(avail).map(|u| {
            (
                t("instance_modpack.update_available"),
                s(&u["latest"], "name").to_string(),
            )
        }),
        stop_note: (info.is_some() && running)
            .then(|| t("instance_modpack.stop_the_game_to_change_the")),
    }
}

/// After the first load a pack that can update is checked silently.
pub fn should_check(info: Option<&Value>, update: Option<&Value>) -> bool {
    info.is_some_and(|i| b(i, "can_update")) && update.is_none()
}

pub fn browse_hash() -> &'static str {
    "#/discover?kind=modpack"
}

pub fn up_to_date_toast() -> String {
    t("instance_modpack.this_modpack_is_up_to_date")
}
pub fn updating_toast(name: &str) -> String {
    t_with("instance_modpack.updating_name", &[("name", name)])
}
pub fn failed_toast() -> String {
    t("instance_modpack.the_update_failed")
}
pub fn done_toast(name: &str, version: &Value) -> String {
    let number = if s(version, "number").is_empty() {
        s(version, "name")
    } else {
        s(version, "number")
    };
    t_with(
        "instance_modpack.name_is_now_number",
        &[("name", name), ("number", number)],
    )
}
pub fn undone_toast() -> String {
    t("instance_modpack.update_undone")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::u5::testing::js_calls;
    use serde_json::json;

    #[test]
    fn card_for_each_kind_of_instance() {
        crate::i18n::set_locale("en");
        let none = card(None, None, false, false, false);
        assert!(none.browse.is_some() && none.versions.is_none() && none.update_button.is_none());
        let file = json!({"name":"Pack","source":"file","can_update":false});
        let c = card(Some(&file), None, false, false, false);
        assert!(c.from_file_note.is_some() && c.versions.is_none() && c.check_button.is_none());
        assert!(c.sub.contains("Pack"));
        let info = json!({"name":"Pack","version":"1.2","source":"modrinth","can_update":true});
        let c = card(Some(&info), None, false, false, false);
        assert!(c.sub.contains("Pack 1.2") && c.sub.contains("Modrinth"));
        assert_eq!(c.check_button.as_ref().unwrap().1, false);
        assert!(
            card(Some(&info), None, true, false, false)
                .check_button
                .unwrap()
                .1
        );
        assert!(
            card(Some(&info), None, false, false, true)
                .check_button
                .unwrap()
                .1
        );
        let up = json!({"available": true, "latest": {"number": "2.0", "name": "Two"}});
        let c = card(Some(&info), Some(&up), false, false, false);
        assert_eq!(c.update_button.unwrap(), "Update to 2.0");
        assert!(c.check_button.is_none() && c.update_badge.unwrap().1 == "Two");
        assert!(card(Some(&info), None, false, false, true)
            .stop_note
            .is_some());
        assert!(
            should_check(Some(&info), None)
                && !should_check(Some(&info), Some(&up))
                && !should_check(None, None)
        );
    }

    #[test]
    fn calls_and_toasts() {
        crate::i18n::set_locale("en");
        assert_eq!(update_modpack("i", "v").args, vec![json!("i"), json!("v")]);
        for c in [
            "check_modpack_update",
            "get_modpack_info",
            "update_modpack",
            "list_mods",
            "undo_mod_change",
        ] {
            assert!(js_calls("pages/instance/modpack.js", c), "{c}");
        }
        assert_eq!(
            (get_modpack_info("i").name, check_modpack_update("i").name),
            ("get_modpack_info", "check_modpack_update")
        );
        assert!(done_toast("P", &json!({"name":"Two"})).contains("Two"));
        assert!(
            done_toast("P", &json!({"number":"2","name":"Two"})).contains(" 2")
                || done_toast("P", &json!({"number":"2"})).contains('2')
        );
        assert!(
            !up_to_date_toast().is_empty()
                && !updating_toast("P").is_empty()
                && !failed_toast().is_empty()
                && !undone_toast().is_empty()
        );
        assert_eq!(browse_hash(), "#/discover?kind=modpack");
    }
}
