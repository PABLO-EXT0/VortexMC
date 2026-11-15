//! pages/horizon/gate.js: why Horizon is locked for this player, and the one thing that opens it. Each case has its own
//! words: being told to sign in when you are signed in with the wrong account is worse than no message.

use super::{st, tr, tw};
use serde_json::Value;

#[derive(Debug, Clone, PartialEq)]
pub enum Run {
    None,
    /// Sign in again as this account (`signIn(expired)`): its id.
    Again(String),
    /// `signIn()`: the Microsoft sign-in dialog.
    SignIn,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Gate {
    pub id: &'static str,
    pub title: String,
    pub body: String,
    pub action: Option<String>,
    pub run: Run,
}

/// `gateCase()`: from `info` and the accounts the store holds.
pub fn gate_case(info: &Value, accounts: &Value) -> Gate {
    let gate = |id, title: String, body: String, action: Option<String>, run| Gate {
        id,
        title,
        body,
        action,
        run,
    };
    if !info["features"]["microsoft_login"]
        .as_bool()
        .unwrap_or(false)
    {
        return gate(
            "flag_off",
            tr("horizon.gate_flag_off"),
            tr("horizon.gate_flag_off_body"),
            None,
            Run::None,
        );
    }
    if info["configured"]["microsoft_client_id"].is_null()
        || info["configured"]["microsoft_client_id"] == false
        || info["configured"]["microsoft_client_id"] == ""
    {
        return gate(
            "unconfigured",
            tr("horizon.sign_in_to_use_horizon"),
            tr("horizon.microsoft_sign_in_is_not_configured"),
            None,
            Run::None,
        );
    }
    let ms: Vec<&Value> = accounts["accounts"]
        .as_array()
        .map(|a| a.iter().filter(|x| x["type"] == "microsoft").collect())
        .unwrap_or_default();
    if let Some(expired) = ms
        .iter()
        .find(|a| a["needs_login"].as_bool().unwrap_or(false))
    {
        return gate(
            "expired",
            tr("horizon.gate_expired"),
            tw(
                "horizon.gate_expired_body",
                &[("name", st(expired, "name"))],
            ),
            Some(tr("accounts.sign_in_again")),
            Run::Again(st(expired, "id").to_string()),
        );
    }
    if !ms.is_empty() {
        return gate(
            "no_license",
            tr("horizon.gate_no_license"),
            tr("horizon.gate_no_license_body"),
            Some(tr("horizon.gate_other_account")),
            Run::SignIn,
        );
    }
    gate(
        "signed_out",
        tr("horizon.sign_in_to_use_horizon"),
        tr("horizon.horizon_asks_launchers_to_set_it"),
        Some(tr("common.sign_in_with_microsoft")),
        Run::SignIn,
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn info(flag: bool, client: bool) -> Value {
        json!({"features": {"microsoft_login": flag}, "configured": {"microsoft_client_id": client}})
    }

    #[test]
    fn each_case_has_its_own_words_and_its_one_action() {
        crate::i18n::set_locale("en");
        let none = json!({"accounts": []});
        let g = gate_case(&info(false, true), &none);
        assert_eq!(
            (g.id, g.action.as_deref(), &g.run),
            ("flag_off", None, &Run::None)
        );
        assert_eq!(g.title, "Horizon needs Microsoft sign-in");
        let g = gate_case(&info(true, false), &none);
        assert_eq!((g.id, g.action.as_deref()), ("unconfigured", None));
        assert_eq!(g.title, "Sign in to use Horizon");
        let expired = json!({"accounts": [
            {"id": "1", "type": "microsoft", "name": "Steve", "needs_login": false},
            {"id": "2", "type": "microsoft", "name": "Alex", "needs_login": true},
            {"id": "3", "type": "offline", "name": "Bob"}]});
        let g = gate_case(&info(true, true), &expired);
        assert_eq!(g.id, "expired");
        assert_eq!(g.body, "Sign in as Alex again to use Horizon.");
        assert_eq!(
            (g.action.as_deref(), g.run),
            (Some("Sign in again"), Run::Again("2".into()))
        );
        let licensed = json!({"accounts": [{"id": "1", "type": "microsoft", "name": "Steve"}]});
        let g = gate_case(&info(true, true), &licensed);
        assert_eq!((g.id, g.run), ("no_license", Run::SignIn));
        let g = gate_case(
            &info(true, true),
            &json!({"accounts": [{"id": "3", "type": "offline", "name": "Bob"}]}),
        );
        assert_eq!((g.id, g.run), ("signed_out", Run::SignIn));
        assert_eq!(g.action.as_deref(), Some("Sign in with Microsoft"));
    }
}
