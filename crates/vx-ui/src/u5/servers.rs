//! pages/instance/servers.js: the server list (servers.dat). Status is asked only when the player presses Check: a pack
//! can ship a list, and opening a page must not contact its hosts. MOTDs and names are text, never markup.

use super::{b, call, n, s, Call};
use crate::i18n::{t, t_with};
use crate::kit::signal;
use serde_json::{json, Value};
use std::collections::BTreeMap;

pub const NAME_MAX: usize = 64;
pub const ADDRESS_MAX: usize = 260;

pub fn list_servers(id: &str) -> Call {
    call("list_servers", vec![id.into()])
}
/// `indices` None checks every server.
pub fn ping_servers(id: &str, indices: Option<&[i64]>) -> Call {
    call(
        "ping_servers",
        vec![id.into(), indices.map_or(Value::Null, |i| json!(i))],
    )
}
pub fn add_server(id: &str, name: &str, address: &str) -> Call {
    call("add_server", vec![id.into(), name.into(), address.into()])
}
pub fn update_server(id: &str, index: i64, name: &str, address: &str) -> Call {
    call(
        "update_server",
        vec![id.into(), index.into(), name.into(), address.into()],
    )
}
pub fn remove_server(id: &str, index: i64) -> Call {
    call("remove_server", vec![id.into(), index.into()])
}

/// The Add / Edit dialog.
pub struct Dialog {
    pub title: String,
    pub save: String,
    pub name_label: String,
    pub address_label: String,
    pub address_placeholder: String,
    pub address_hint: String,
}

pub fn dialog(editing: bool) -> Dialog {
    Dialog {
        title: t(if editing {
            "instance_servers.edit_server"
        } else {
            "instance_servers.add_server"
        }),
        save: t(if editing {
            "instance_servers.save"
        } else {
            "instance_servers.add_server"
        }),
        name_label: t("common.name"),
        address_label: t("instance_servers.address"),
        address_placeholder: t("instance_servers.play_example_com_or_192_168"),
        address_hint: t("instance_servers.port_is_optional_and_defaults_to"),
    }
}

/// The save call; the backend validates and its message is shown under the field.
pub fn save_call(id: &str, existing: Option<&Value>, name: &str, address: &str) -> Call {
    match existing {
        Some(e) => update_server(id, n(e, "index") as i64, name, address),
        None => add_server(id, name, address),
    }
}

pub fn display_name(sv: &Value) -> String {
    let nm = s(sv, "name");
    if nm.is_empty() { s(sv, "address") } else { nm }.to_string()
}

pub fn remove_dialog(sv: &Value) -> (String, String, String) {
    (
        t_with("common.remove_name", &[("name", &display_name(sv))]),
        t("instance_servers.it_is_taken_out_of_this"),
        t("common.remove"),
    )
}

#[derive(Debug, PartialEq)]
pub enum Status {
    Checking,
    NotChecked,
    Offline {
        label: String,
        error: String,
    },
    Online {
        label: String,
        bars: Option<u8>,
        line: String,
    },
}

pub fn status(r: Option<&Value>, checking: bool) -> Status {
    let Some(r) = r else {
        return if checking {
            Status::Checking
        } else {
            Status::NotChecked
        };
    };
    if !b(r, "ok") {
        return Status::Offline {
            label: t("common.offline"),
            error: s(r, "error").into(),
        };
    }
    let mut bits: Vec<String> = vec![];
    if r.get("online").is_some_and(|v| !v.is_null()) && r.get("max").is_some_and(|v| !v.is_null()) {
        bits.push(t_with(
            "instance_servers.online_of_max_players",
            &[
                ("online", &n(r, "online").to_string()),
                ("max", &n(r, "max").to_string()),
            ],
        ));
    }
    let ms = n(r, "latency_ms");
    if ms > 0.0 {
        bits.push(format!("{ms} ms"));
    }
    if !s(r, "version").is_empty() {
        bits.push(s(r, "version").into());
    }
    Status::Online {
        label: t("instance_servers.online"),
        bars: (ms > 0.0).then(|| signal::level(ms)),
        line: bits.join(" · "),
    }
}

#[derive(Debug, PartialEq)]
pub struct Row {
    pub index: i64,
    pub name: String,
    pub address: String,
    pub motd: Option<String>,
    pub icon: String,
    pub status: Status,
    pub check_label: String,
    pub edit_label: String,
    pub remove_label: String,
    pub check_disabled: bool,
    pub edit_disabled: bool,
}

pub fn rows(
    list: &[Value],
    results: &BTreeMap<i64, Value>,
    checking: bool,
    locked: bool,
) -> Vec<Row> {
    list.iter()
        .map(|sv| {
            let idx = n(sv, "index") as i64;
            let r = results.get(&idx);
            let nm = display_name(sv);
            let favicon = r.map(|r| s(r, "favicon")).filter(|f| !f.is_empty());
            Row {
                index: idx,
                address: s(sv, "address").into(),
                motd: r
                    .filter(|r| b(r, "ok") && !s(r, "motd").is_empty())
                    .map(|r| s(r, "motd").to_string()),
                icon: favicon.unwrap_or(s(sv, "icon")).into(),
                status: status(r, checking),
                check_label: t_with("instance_servers.check_name", &[("name", &nm)]),
                edit_label: t_with("instance_servers.edit_name", &[("name", &nm)]),
                remove_label: t_with("common.remove_name_2", &[("name", &nm)]),
                check_disabled: checking,
                edit_disabled: locked,
                name: nm,
            }
        })
        .collect()
}

pub struct Head {
    pub title: String,
    pub note: String,
    pub check: String,
    pub add: String,
}

pub fn head() -> Head {
    Head {
        title: t("instance_servers.servers"),
        note: t("instance_servers.status_is_checked_only_when_you"),
        check: t("instance_servers.check_status"),
        add: t("instance_servers.add_server"),
    }
}

pub fn empty() -> (String, String) {
    (
        t("instance_servers.no_servers_title"),
        t("instance_servers.no_servers_yet_add_one_to"),
    )
}
pub fn locked_note() -> String {
    t("instance_servers.stop_the_game_to_edit_the")
}

/// Check is disabled while checking or with an empty list; Add while the game runs.
pub fn check_enabled(checking: bool, count: usize) -> bool {
    !checking && count > 0
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::u5::testing::{js, js_calls};

    #[test]
    fn calls_have_the_js_order() {
        assert_eq!(ping_servers("i", None).args, vec![json!("i"), Value::Null]);
        assert_eq!(
            ping_servers("i", Some(&[2])).args,
            vec![json!("i"), json!([2])]
        );
        assert_eq!(
            add_server("i", "n", "a").args,
            vec![json!("i"), json!("n"), json!("a")]
        );
        assert_eq!(
            update_server("i", 3, "n", "a").args,
            vec![json!("i"), json!(3), json!("n"), json!("a")]
        );
        assert_eq!(remove_server("i", 1).args, vec![json!("i"), json!(1)]);
        let e = json!({"index": 4});
        assert_eq!(save_call("i", Some(&e), "n", "a").name, "update_server");
        assert_eq!(save_call("i", None, "n", "a").name, "add_server");
        for c in [
            "update_server",
            "add_server",
            "ping_servers",
            "remove_server",
            "list_servers",
        ] {
            assert!(js_calls("pages/instance/servers.js", c));
        }
        let src = js("pages/instance/servers.js");
        assert!(
            src.contains(&format!("maxlength: {NAME_MAX}"))
                && src.contains(&format!("maxlength: {ADDRESS_MAX}"))
        );
    }

    #[test]
    fn status_wording() {
        crate::i18n::set_locale("en");
        assert_eq!(status(None, true), Status::Checking);
        assert_eq!(status(None, false), Status::NotChecked);
        let Status::Offline { error, .. } =
            status(Some(&json!({"ok": false, "error": "timeout"})), false)
        else {
            panic!()
        };
        assert_eq!(error, "timeout");
        let Status::Online { line, bars, .. } = status(
            Some(&json!({"ok": true, "online": 3, "max": 20, "latency_ms": 40, "version": "1.21"})),
            false,
        ) else {
            panic!()
        };
        assert_eq!(line, "3 of 20 players · 40 ms · 1.21");
        assert!(bars.is_some());
        let Status::Online { line, bars, .. } = status(Some(&json!({"ok": true})), false) else {
            panic!()
        };
        assert_eq!((line.as_str(), bars), ("", None));
    }

    #[test]
    fn rows_use_the_favicon_and_never_markup() {
        crate::i18n::set_locale("en");
        let list = vec![
            json!({"index": 0, "name": "", "address": "play.example.com", "icon": "data:old"}),
            json!({"index": 1, "name": "<b>Hi</b>", "address": "x"}),
        ];
        let mut res = BTreeMap::new();
        res.insert(
            0,
            json!({"ok": true, "motd": "Welcome", "favicon": "data:new"}),
        );
        let r = rows(&list, &res, false, true);
        assert_eq!(r[0].name, "play.example.com");
        assert_eq!(r[0].icon, "data:new");
        assert_eq!(r[0].motd.as_deref(), Some("Welcome"));
        assert_eq!(r[1].name, "<b>Hi</b>"); // shown as text
        assert!(r[0].edit_disabled && !r[0].check_disabled);
        assert_eq!(r[0].check_label, "Check play.example.com");
        assert!(check_enabled(false, 1) && !check_enabled(true, 1) && !check_enabled(false, 0));
    }

    #[test]
    fn dialogs() {
        crate::i18n::set_locale("en");
        assert_ne!(dialog(true).title, dialog(false).title);
        let (title, _, ok) = remove_dialog(&json!({"name": "", "address": "a.b"}));
        assert!(title.contains("a.b") && ok == "Remove");
    }
}
