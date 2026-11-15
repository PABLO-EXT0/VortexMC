//! pages/accounts.js, accounts/{rows,microsoft,elyby,dev}.js, components/accountmenu.js, avatar.js: what the Accounts page
//! shows for a given `accounts` view and `info`, and the calls its buttons make. Pure: the window draws it.

use super::login::account_type_name;
use crate::bridge::ApiError;
use crate::i18n::{t, t_with};
use serde_json::{json, Value};

/// A badge on an account: label, kind ("", ok, bad, warn), dot.
#[derive(Debug, Clone, PartialEq)]
pub struct Mark {
    pub label: String,
    pub kind: &'static str,
    pub dot: bool,
}

pub fn active_account(view: &Value) -> Option<&Value> {
    let id = view["active"].as_str()?;
    view["accounts"]
        .as_array()?
        .iter()
        .find(|a| a["id"].as_str() == Some(id))
}

fn ms_login_on(info: &Value) -> bool {
    info["features"]["microsoft_login"]
        .as_bool()
        .unwrap_or(false)
}

/// rows.js `accountBadges`.
pub fn badges(a: &Value, view: &Value) -> Vec<Mark> {
    let mut out = vec![Mark {
        label: account_type_name(a),
        kind: "",
        dot: false,
    }];
    if a["id"].as_str().is_some() && a["id"] == view["active"] {
        out.push(Mark {
            label: t("accounts.active"),
            kind: "ok",
            dot: true,
        });
    }
    if a["needs_login"].as_bool() == Some(true) {
        out.push(Mark {
            label: t("accounts.sign_in_expired"),
            kind: "bad",
            dot: false,
        });
    } else if a["type"] == "microsoft" && a["owner"].as_bool() != Some(true) {
        out.push(Mark {
            label: t("accounts.no_java_edition_licence_found"),
            kind: "warn",
            dot: false,
        });
    }
    out
}

/// Sign in again / Sign out work for an Ely.by account always, and for a Microsoft one while that sign-in is on.
pub fn can_sign_in_again(a: &Value, info: &Value) -> bool {
    a["needs_login"].as_bool() == Some(true)
        && (a["type"] == "elyby" || (a["type"] == "microsoft" && ms_login_on(info)))
}
pub fn can_sign_out(a: &Value, info: &Value) -> bool {
    a["needs_login"].as_bool() != Some(true)
        && (a["type"] == "elyby" || (a["type"] == "microsoft" && ms_login_on(info)))
}

/// The confirm dialog of a removal: (title, body, confirm label).
pub fn remove_dialog(a: &Value) -> (String, String, String) {
    let name = a["name"].as_str().unwrap_or("");
    let body = match a["type"].as_str() {
        Some("microsoft") => t("accounts.vortexmc_forgets_this_sign_in_your"),
        Some("elyby") => t("elyby.remove_body"),
        _ => t("accounts.worlds_stay_in_their_instances"),
    };
    (
        t_with("common.remove_name", &[("name", name)]),
        body,
        t("common.remove"),
    )
}

pub fn sign_out_dialog(a: &Value) -> (String, String, String) {
    let name = a["name"].as_str().unwrap_or("");
    let body = if a["type"] == "elyby" {
        t("elyby.sign_out_body")
    } else {
        t("accounts.sign_out_body")
    };
    (
        t_with("accounts.sign_out_name", &[("name", name)]),
        body,
        t("accounts.sign_out"),
    )
}

pub fn signed_out_toast(a: &Value) -> String {
    t_with(
        "accounts.signed_out",
        &[("name", a["name"].as_str().unwrap_or(""))],
    )
}

/// The backend calls of the buttons (name, args) so the UI and the tests name them once.
pub fn call_remove(a: &Value) -> (&'static str, Vec<Value>) {
    ("remove_account", vec![a["id"].clone()])
}
pub fn call_sign_out(a: &Value) -> (&'static str, Vec<Value>) {
    ("sign_out_account", vec![a["id"].clone()])
}
pub fn call_use(a: &Value) -> (&'static str, Vec<Value>) {
    ("set_active_account", vec![a["id"].clone()])
}
pub fn call_add_offline(name: &str) -> (&'static str, Vec<Value>) {
    ("add_offline_account", vec![json!(name.trim())])
}
/// `#/skin?id=...` (percent-encoded like encodeURIComponent).
pub fn skin_href(a: &Value) -> String {
    format!(
        "#/skin?id={}",
        encode_component(a["id"].as_str().unwrap_or(""))
    )
}

/// encodeURIComponent.
pub fn encode_component(s: &str) -> String {
    let mut out = String::new();
    for b in s.bytes() {
        if b.is_ascii_alphanumeric() || b"-_.!~*'()".contains(&b) {
            out.push(b as char);
        } else {
            out.push_str(&format!("%{b:02X}"));
        }
    }
    out
}

/// microsoft.js `storageNote` (shared with the Ely.by panel).
pub fn storage_note(view: &Value) -> String {
    match (view["token_unsaved"].as_str(), view["token_store"].as_str()) {
        (Some("full"), _) => t("accounts.tokens_full"),
        (Some(s), _) if !s.is_empty() => t("accounts.tokens_unsaved"),
        (_, Some("memory")) => t("accounts.tokens_in_memory"),
        _ => String::new(),
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum MsPanel {
    /// "Microsoft sign-in is coming in …": quiet card, no button.
    Later { title: String, body: String },
    /// Not configured: quiet card with the problem and the hint.
    Unconfigured { title: String, body: String },
    Ready {
        title: String,
        body: String,
        button: String,
        primary: bool,
        note: String,
    },
}

pub fn microsoft_panel(view: &Value, info: &Value) -> MsPanel {
    if !ms_login_on(info) {
        return MsPanel::Later {
            title: t("accounts.microsoft_accounts"),
            body: t("accounts.microsoft_sign_in_is_coming_in"),
        };
    }
    if !info["configured"]["microsoft_client_id"]
        .as_bool()
        .unwrap_or(false)
    {
        let body = [
            info["microsoft_problem"].as_str().unwrap_or(""),
            &t("accounts.ms_client_id_hint"),
        ]
        .iter()
        .filter(|s| !s.is_empty())
        .cloned()
        .collect::<Vec<_>>()
        .join(" ");
        return MsPanel::Unconfigured {
            title: t("accounts.microsoft_sign_in_is_not_configured"),
            body,
        };
    }
    let has = view["accounts"]
        .as_array()
        .is_some_and(|l| l.iter().any(|a| a["type"] == "microsoft"));
    MsPanel::Ready {
        title: t("accounts.microsoft_accounts"),
        body: t("accounts.signing_in_unlocks_online_servers_skins"),
        button: t("common.sign_in_with_microsoft"),
        primary: !has,
        note: storage_note(view),
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct ElyPanel {
    pub title: String,
    pub body: String,
    pub button: String,
    pub primary: bool,
    pub note: String,
}

pub fn elyby_panel(view: &Value) -> ElyPanel {
    let has = view["accounts"]
        .as_array()
        .is_some_and(|l| l.iter().any(|a| a["type"] == "elyby"));
    ElyPanel {
        title: t("elyby.accounts"),
        body: t("elyby.panel_body"),
        button: t("elyby.sign_in_with"),
        primary: !has,
        note: if has {
            storage_note(view)
        } else {
            String::new()
        },
    }
}

/// The banner under the active player's plate: expired sign-in, or a Microsoft account with no licence.
pub fn note_banner(a: Option<&Value>) -> Option<(String, String)> {
    let a = a?;
    if a["needs_login"].as_bool() == Some(true) {
        return Some((t("accounts.expired_title"), t("accounts.expired_body")));
    }
    if a["type"] == "microsoft" && a["owner"].as_bool() != Some(true) {
        return Some((t("login.fail_no_license"), t("accounts.no_license_body")));
    }
    None
}

/// The whole page for one `accounts` view.
#[derive(Debug, Clone, PartialEq)]
pub struct Page {
    pub active: Option<Value>,
    pub others: Vec<Value>,
    pub empty: Option<(String, String)>,
}

pub fn page(view: &Value) -> Page {
    let active = active_account(view).cloned();
    let others: Vec<Value> = view["accounts"]
        .as_array()
        .map(|l| {
            l.iter()
                .filter(|a| Some(&a["id"]) != active.as_ref().map(|x| &x["id"]))
                .cloned()
                .collect()
        })
        .unwrap_or_default();
    Page {
        empty: active
            .is_none()
            .then(|| (t("accounts.no_player_yet"), t("accounts.no_player_body"))),
        active,
        others,
    }
}

/// The offline-profile form: the name goes to the backend trimmed; an error toast carries the backend's words.
pub fn add_offline_error(e: &ApiError) -> String {
    e.message.clone()
}

// avatar.js
pub const AVATAR_STATUS: [(&str, &str); 4] = [
    ("online", "avatar.online"),
    ("busy", "avatar.playing"),
    ("error", "avatar.signed_out"),
    ("offline", "avatar.offline"),
];
pub fn avatar_status_label(status: &str) -> String {
    let key = AVATAR_STATUS
        .iter()
        .find(|(s, _)| *s == status)
        .map(|(_, k)| *k)
        .unwrap_or("avatar.offline");
    t(key)
}

/// The avatar's status for the active player's plate (a signed-out account is an error dot).
pub fn plate_status(a: &Value) -> Option<&'static str> {
    (a["needs_login"].as_bool() == Some(true)).then_some("error")
}

// accountmenu.js: rows of the top-bar switcher. (label, meta, checked, set_active id) plus the manage entry.
#[derive(Debug, Clone, PartialEq)]
pub struct MenuItem {
    pub label: String,
    pub meta: String,
    pub checked: bool,
    pub id: Option<String>,
    pub separator: bool,
    pub icon: Option<&'static str>,
}

pub fn menu_items(view: &Value) -> Vec<MenuItem> {
    let list = view["accounts"].as_array().cloned().unwrap_or_default();
    let mut out: Vec<MenuItem> = list
        .iter()
        .map(|a| MenuItem {
            label: a["name"].as_str().unwrap_or("").into(),
            meta: account_type_name(a),
            checked: a["id"] == view["active"],
            id: a["id"].as_str().map(String::from),
            separator: false,
            icon: None,
        })
        .collect();
    if !list.is_empty() {
        out.push(MenuItem {
            label: String::new(),
            meta: String::new(),
            checked: false,
            id: None,
            separator: true,
            icon: None,
        });
    }
    out.push(MenuItem {
        label: t("accountmenu.manage_accounts"),
        meta: String::new(),
        checked: false,
        id: None,
        separator: false,
        icon: Some("settings"),
    });
    out
}

/// The chip's label: the active name, or "No account".
pub fn chip_label(view: &Value) -> String {
    active_account(view)
        .and_then(|a| a["name"].as_str().map(String::from))
        .unwrap_or_else(|| t("accountmenu.no_account"))
}

// dev.js: Mock mode only (?mock=1) walks Accounts through every Microsoft state without a real sign-in. The native app
// has no mock backend, so the panel is a documented N/A (ledger).

#[cfg(test)]
mod tests {
    use super::*;

    fn ms(owner: bool, expired: bool) -> Value {
        json!({"id": "ms1", "type": "microsoft", "name": "Quillfeather", "owner": owner, "needs_login": expired})
    }
    fn view(list: Vec<Value>, active: &str) -> Value {
        json!({"accounts": list, "active": active})
    }
    fn info(on: bool, cfg: bool) -> Value {
        json!({"features": {"microsoft_login": on}, "configured": {"microsoft_client_id": cfg}, "microsoft_problem": "Client id missing."})
    }

    #[test]
    fn badges_follow_rows_js() {
        let off = json!({"id": "o", "type": "offline", "name": "Marrow"});
        let v = view(vec![ms(true, false), off.clone()], "ms1");
        let b = badges(&ms(true, false), &v);
        assert_eq!(
            b.iter().map(|m| m.label.as_str()).collect::<Vec<_>>(),
            ["Microsoft", "Active"]
        );
        assert_eq!(
            b[1],
            Mark {
                label: "Active".into(),
                kind: "ok",
                dot: true
            }
        );
        let b = badges(&ms(false, false), &v);
        assert_eq!(b.last().unwrap().kind, "warn");
        let b = badges(&ms(false, true), &v);
        assert_eq!(b.last().unwrap().kind, "bad"); // expired wins over no licence
        assert_eq!(badges(&off, &v)[0].label, "Offline");
    }

    #[test]
    fn sign_in_again_and_out_gate() {
        let ely = json!({"type": "elyby", "needs_login": true});
        let ely_ok = json!({"type": "elyby", "needs_login": false});
        assert!(
            can_sign_in_again(&ely, &info(false, false))
                && can_sign_out(&ely_ok, &info(false, false))
        );
        assert!(!can_sign_in_again(&ms(true, true), &info(false, true)));
        assert!(
            can_sign_in_again(&ms(true, true), &info(true, true))
                && can_sign_out(&ms(true, false), &info(true, true))
        );
        assert!(!can_sign_out(&ms(true, true), &info(true, true)));
        assert!(!can_sign_out(
            &json!({"type": "offline"}),
            &info(true, true)
        ));
    }

    #[test]
    fn dialogs_and_calls() {
        let (title, body, ok) = remove_dialog(&ms(true, false));
        assert_eq!(
            (title.as_str(), ok.as_str()),
            ("Remove Quillfeather?", "Remove")
        );
        assert_eq!(body, t("accounts.vortexmc_forgets_this_sign_in_your"));
        assert_eq!(
            remove_dialog(&json!({"type": "elyby", "name": "E"})).1,
            t("elyby.remove_body")
        );
        assert_eq!(
            remove_dialog(&json!({"type": "offline", "name": "O"})).1,
            t("accounts.worlds_stay_in_their_instances")
        );
        assert_eq!(
            sign_out_dialog(&json!({"type": "elyby", "name": "E"})).1,
            t("elyby.sign_out_body")
        );
        assert_eq!(
            call_remove(&ms(true, false)),
            ("remove_account", vec![json!("ms1")])
        );
        assert_eq!(
            call_add_offline("  Steve "),
            ("add_offline_account", vec![json!("Steve")])
        );
        assert_eq!(skin_href(&json!({"id": "a b&c"})), "#/skin?id=a%20b%26c");
        assert_eq!(
            signed_out_toast(&ms(true, false)),
            "Signed out of Quillfeather"
        );
    }

    #[test]
    fn microsoft_panel_states() {
        let v = view(vec![], "");
        assert!(matches!(
            microsoft_panel(&v, &info(false, false)),
            MsPanel::Later { .. }
        ));
        match microsoft_panel(&v, &info(true, false)) {
            MsPanel::Unconfigured { body, .. } => assert!(body.starts_with("Client id missing. ")),
            p => panic!("{p:?}"),
        }
        match microsoft_panel(&v, &info(true, true)) {
            MsPanel::Ready { primary, note, .. } => assert!(primary && note.is_empty()),
            p => panic!("{p:?}"),
        }
        let has = view(vec![ms(true, false)], "ms1");
        assert!(matches!(
            microsoft_panel(&has, &info(true, true)),
            MsPanel::Ready { primary: false, .. }
        ));
    }

    #[test]
    fn storage_notes_and_ely_panel() {
        assert_eq!(
            storage_note(&json!({"token_unsaved": "full"})),
            t("accounts.tokens_full")
        );
        assert_eq!(
            storage_note(&json!({"token_unsaved": "yes"})),
            t("accounts.tokens_unsaved")
        );
        assert_eq!(
            storage_note(&json!({"token_store": "memory"})),
            t("accounts.tokens_in_memory")
        );
        assert_eq!(storage_note(&json!({"token_store": "keychain"})), "");
        let ely = json!({"id": "e", "type": "elyby"});
        let p = elyby_panel(&json!({"accounts": [ely], "token_store": "memory"}));
        assert!(!p.primary && p.note == t("accounts.tokens_in_memory"));
        assert!(elyby_panel(&json!({"accounts": []})).primary);
    }

    #[test]
    fn page_split_and_banners() {
        let off = json!({"id": "o", "type": "offline", "name": "Marrow"});
        let p = page(&view(vec![off.clone(), ms(false, false)], "ms1"));
        assert_eq!(p.others, vec![off]);
        assert!(p.empty.is_none());
        assert_eq!(
            note_banner(p.active.as_ref()).unwrap().0,
            "No Minecraft licence on this account"
        );
        assert!(note_banner(Some(&ms(false, true))).unwrap().0 == t("accounts.expired_title"));
        assert!(note_banner(Some(&ms(true, false))).is_none());
        let empty = page(&view(vec![], ""));
        assert!(empty.empty.is_some() && empty.active.is_none());
    }

    #[test]
    fn menu_and_chip() {
        let v = view(
            vec![
                ms(true, false),
                json!({"id": "o", "type": "offline", "name": "M"}),
            ],
            "o",
        );
        let m = menu_items(&v);
        assert_eq!(m.len(), 4);
        assert!(m[1].checked && !m[0].checked && m[2].separator && m[3].icon == Some("settings"));
        assert_eq!(chip_label(&v), "M");
        assert_eq!(chip_label(&view(vec![], "")), t("accountmenu.no_account"));
        assert_eq!(menu_items(&view(vec![], "")).len(), 1);
        assert_eq!(avatar_status_label("busy"), t("avatar.playing"));
        assert_eq!(avatar_status_label("zzz"), t("avatar.offline"));
        assert_eq!(plate_status(&ms(true, true)), Some("error"));
    }
}
