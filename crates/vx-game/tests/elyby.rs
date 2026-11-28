//! tests/test_elyby.py: the API client, the sessions around it, where the password and tokens go, and what the
//! launcher gets. Against tests/fakeely.py.

mod fake;

use serde_json::{json, Value};
use std::sync::Arc;
use vx_core::context::AppContext;
use vx_game::accounts::elyby::{clean_code, ElyAuth, ElySessions};
use vx_game::accounts::vault::{MemoryRing, TokenVault};
use vx_game::accounts::{AccountServices, Wiring};

const LOGIN: (&str, &str) = ("steve@example.org", "hunter2");

struct Rig {
    f: fake::Fake,
    c: Arc<AppContext>,
    s: Arc<AccountServices>,
    _t: tempfile::TempDir,
}

impl Rig {
    fn ely(&self) -> &ElySessions {
        &self.s.sessions.ely
    }
    fn vault(&self) -> Arc<TokenVault> {
        self.ely().vault()
    }
    fn sign_in(&self) -> Value {
        self.ely()
            .sign_in(LOGIN.0, LOGIN.1, &Value::Null, None)
            .unwrap()
    }
    fn kind(&self, user: &str, pw: &str, code: Value) -> Value {
        self.ely()
            .sign_in(user, pw, &code, None)
            .unwrap_err()
            .details["kind"]
            .clone()
    }
    fn rows(&self) -> Vec<Value> {
        self.s.accounts.list()["accounts"]
            .as_array()
            .unwrap()
            .clone()
    }
    fn user(&self, extra: Value) {
        let mut u = json!({"password": "hunter2", "uuid": "e".repeat(32), "name": "ElySteve", "totp": null});
        for (k, v) in extra.as_object().unwrap() {
            u[k] = v.clone();
        }
        self.f.users(json!({ LOGIN.0: u }));
    }
    fn status(&self, path: &str, code: u16) {
        self.f.setitem("status", path, json!(code));
    }
    /// Paths of every request the fake saw.
    fn asked(&self) -> Vec<(String, Value)> {
        self.f
            .get("requests")
            .as_array()
            .unwrap()
            .iter()
            .map(|r| (r[1].as_str().unwrap().to_string(), r[2].clone()))
            .collect()
    }
    fn tokens(&self) -> usize {
        self.f.get("tokens").as_object().unwrap().len()
    }
    fn token(&self, id: &str) -> String {
        self.vault().get(id).unwrap().unwrap()["token"]
            .as_str()
            .unwrap()
            .to_string()
    }
}

fn rig() -> Option<Rig> {
    let f = fake::Fake::start("ely")?;
    std::env::set_var("VORTEXMC_TOKEN_STORE", "memory");
    let t = tempfile::tempdir().unwrap();
    let c = AppContext::create(Some(t.path().join("home"))).unwrap();
    let s = AccountServices::new(
        &c,
        Arc::new(vx_core::audit::AuditLog::new(c.paths.audit_file())),
        Wiring {
            ely_base: f.base(),
            skin_system: f.base(),
            ring: Some(Box::new(MemoryRing::default())),
            microsoft: false,
            ..Default::default()
        },
    );
    Some(Rig { f, c, s, _t: t })
}

fn id_of(account: &Value) -> String {
    account["id"].as_str().unwrap().to_string()
}

#[test]
fn only_ely_by_gets_a_password() {
    use vx_net::hosts::ely_auth_url;
    assert!(ely_auth_url("https://authserver.ely.by/auth/authenticate").is_ok());
    for bad in [
        "http://authserver.ely.by/auth/authenticate",
        "https://authserver.ely.by.evil.example/auth",
        "https://ely.by/auth",
        "https://login.live.com/oauth20_token.srf",
        "https://user@authserver.ely.by/auth",
        "https://authserver.ely.by:8443/auth",
    ] {
        assert_eq!(ely_auth_url(bad).unwrap_err().code, "network", "{bad}");
    }
}

#[test]
fn a_client_pointed_elsewhere_sends_nothing() {
    let auth = ElyAuth {
        base: "https://evil.example".into(),
    };
    let e = auth.authenticate(LOGIN.0, LOGIN.1, "c", None).unwrap_err();
    assert_eq!(e.code, "network");
    assert!(e.message.contains("not Ely.by"), "{}", e.message);
}

#[test]
fn codes_are_cleaned_and_odd_ones_refused() {
    assert_eq!(clean_code(&Value::Null).unwrap(), None);
    assert_eq!(clean_code(&json!("")).unwrap(), None);
    assert_eq!(
        clean_code(&json!(" 123 456 ")).unwrap().as_deref(),
        Some("123456")
    );
    for bad in ["12;34", "123", &"x".repeat(17)] {
        assert_eq!(
            clean_code(&json!(bad)).unwrap_err().details["kind"],
            "bad_totp"
        );
    }
}

#[test]
fn sign_in_saves_the_profile_and_keeps_only_tokens_and_twice_is_one_row() {
    let Some(r) = rig() else { return };
    let account = r.sign_in();
    assert_eq!(
        (&account["type"], &account["name"], &account["uuid"]),
        (&json!("elyby"), &json!("ElySteve"), &json!("e".repeat(32)))
    );
    assert_eq!(r.s.accounts.active().unwrap()["id"], account["id"]);
    let held = r.vault().get(&id_of(&account)).unwrap().unwrap();
    let (token, client) = (
        held["token"].as_str().unwrap(),
        held["client_token"].as_str().unwrap(),
    );
    assert!(token.starts_with("ELYTOKEN") && !client.is_empty());
    let on_disk = std::fs::read_to_string(r.c.paths.root.join("accounts.json")).unwrap();
    assert!(!on_disk.contains("hunter2") && !on_disk.contains(token) && !on_disk.contains(client));
    assert!(r
        .asked()
        .iter()
        .filter(|(p, _)| p != "/auth/authenticate")
        .all(|(_, b)| !b.to_string().contains("hunter2")));
    assert_eq!(r.sign_in()["id"], account["id"]);
    assert_eq!(r.rows().len(), 1);
}

#[test]
fn refusals_name_their_kind_and_save_nothing() {
    let Some(r) = rig() else { return };
    assert_eq!(r.kind(LOGIN.0, "nope", Value::Null), "bad_credentials");
    assert_eq!(
        r.kind("nobody@example.org", "x", Value::Null),
        "bad_credentials"
    );
    assert_eq!(r.tokens(), 0);
    r.user(json!({"suspended": true}));
    assert_eq!(r.kind(LOGIN.0, LOGIN.1, Value::Null), "banned");
    r.user(json!({"name": "Bad\nname"}));
    assert_eq!(r.kind(LOGIN.0, LOGIN.1, Value::Null), "no_profile");
    r.user(json!({}));
    for (status, code) in [(429, "rate_limited"), (503, "network")] {
        r.status("/auth/authenticate", status);
        let e = r.ely().sign_in(LOGIN.0, LOGIN.1, &Value::Null, None);
        assert_eq!(e.unwrap_err().code, code);
    }
    assert!(r.rows().is_empty());
    let before = r.asked().len();
    assert_eq!(
        r.ely()
            .sign_in("  ", "x", &Value::Null, None)
            .unwrap_err()
            .code,
        "validation"
    );
    assert_eq!(r.asked().len(), before, "refused before any request");
}

#[test]
fn two_factor_asks_then_accepts_the_code() {
    let Some(r) = rig() else { return };
    r.user(json!({"totp": "246810"}));
    assert_eq!(r.kind(LOGIN.0, LOGIN.1, Value::Null), "two_factor");
    assert!(r.rows().is_empty());
    assert_eq!(r.kind(LOGIN.0, LOGIN.1, json!("000000")), "bad_totp");
    let a = r
        .ely()
        .sign_in(LOGIN.0, LOGIN.1, &json!("246 810"), None)
        .unwrap();
    assert_eq!(a["name"], "ElySteve");
    let sent = r
        .asked()
        .into_iter()
        .rfind(|(p, _)| p == "/auth/authenticate")
        .unwrap()
        .1;
    assert_eq!(sent["password"], "hunter2:246810");
}

#[test]
fn sign_in_again_for_another_account_is_refused_and_ended() {
    let Some(r) = rig() else { return };
    r.f.users(json!({"other@example.org": {"password": "pw", "uuid": "f".repeat(32), "name": "Other", "totp": null}}));
    let mine = r.sign_in();
    let e = r
        .ely()
        .sign_in("other@example.org", "pw", &Value::Null, Some(&id_of(&mine)))
        .unwrap_err();
    assert_eq!(e.details["kind"], "other_account");
    assert_eq!(r.rows().len(), 1);
    assert_eq!(r.tokens(), 1, "the stray sign-in was ended on the server");
}

#[test]
fn fresh_leaves_a_valid_token_alone_and_renews_a_rejected_one() {
    let Some(r) = rig() else { return };
    let id = id_of(&r.sign_in());
    let old = r.token(&id);
    assert_eq!(r.ely().fresh(&id).unwrap()["token"], old.as_str());
    assert!(!r.asked().iter().any(|(p, _)| p == "/auth/refresh"));
    r.status("/auth/validate", 401);
    r.user(json!({"name": "ElyRenamed"})); // a rename on Ely.by reaches the game
    let got = r.ely().fresh(&id).unwrap();
    let new = got["token"].as_str().unwrap();
    assert!(new != old && r.token(&id) == new);
    let live = r.f.get("tokens");
    assert!(live.get(&old).is_none() && live.get(new).is_some());
    assert_eq!(r.s.accounts.get(&id).unwrap()["name"], "ElyRenamed");
}

#[test]
fn a_refused_refresh_marks_the_row_and_an_outage_does_not() {
    let Some(r) = rig() else { return };
    let id = id_of(&r.sign_in());
    r.f.set("tokens", json!({}));
    r.status("/auth/validate", 503);
    assert_eq!(r.ely().fresh(&id).unwrap_err().code, "network");
    assert_ne!(r.s.accounts.get(&id).unwrap()["needs_login"], true);
    assert_eq!(r.ely().fresh(&id).unwrap_err().code, "sign_in_expired");
    assert_eq!(r.s.accounts.get(&id).unwrap()["needs_login"], true);
}

#[test]
fn game_auth_online_offline_and_expired() {
    let Some(r) = rig() else { return };
    let account = r.sign_in();
    let on = r.ely().game_auth(&account).unwrap();
    assert_eq!(
        (&on["online"], &on["injector"], &on["user_type"]),
        (&json!(true), &json!(true), &json!("mojang"))
    );
    assert!(on["token"].as_str().unwrap().starts_with("ELYTOKEN"));
    r.status("/auth/validate", 503);
    let down = r.ely().game_auth(&account).unwrap();
    assert_eq!(
        (&down["online"], &down["token"], &down["name"]),
        (&json!(false), &json!("0"), &json!("ElySteve"))
    );
    assert!(down.get("injector").is_none());
    r.f.set("tokens", json!({}));
    assert_eq!(r.ely().game_auth(&account).unwrap()["online"], false);
    assert_eq!(
        r.s.accounts.get(&id_of(&account)).unwrap()["needs_login"],
        true
    );
}

#[test]
fn sign_out_ends_it_on_ely_by_even_when_unreachable_and_remove_forgets_all() {
    let Some(r) = rig() else { return };
    let id = id_of(&r.sign_in());
    let token = r.token(&id);
    r.s.sessions.sign_out(&id).unwrap();
    assert!(r.f.get("tokens").get(&token).is_none() && r.vault().get(&id).unwrap().is_none());
    assert_eq!(r.s.accounts.get(&id).unwrap()["needs_login"], true);
    r.sign_in();
    r.status("/auth/invalidate", 503);
    r.s.sessions.sign_out(&id).unwrap();
    assert!(r.vault().get(&id).unwrap().is_none());
    r.f.set("tokens", json!({}));
    r.sign_in();
    r.s.sessions.remove(&id).unwrap();
    assert!(r.rows().is_empty() && r.vault().get(&id).unwrap().is_none() && r.tokens() == 0);
}

#[test]
fn the_bridge_signs_in_asks_for_the_code_and_never_logs_the_password() {
    let Some(r) = rig() else { return };
    let mut reg = vx_core::bridge::Registry::new();
    vx_game::accounts::bridge::register(&mut reg, &r.s);
    let call = |method: &str, mut args: Vec<Value>| {
        args.resize(5.max(args.len()), Value::Null);
        vx_core::envelope(reg.get(method).unwrap()(&vx_core::bridge::Args::new(args)))
    };
    let res = call("sign_in_elyby", vec![json!(LOGIN.0), json!(LOGIN.1)]);
    assert_eq!(res["ok"], true, "{res}");
    assert_eq!(res["data"]["accounts"][0]["type"], "elyby");
    let bad = call(
        "sign_in_elyby",
        vec![json!(LOGIN.0), json!("wrong-password-xyz")],
    );
    assert_eq!(bad["error"]["details"]["kind"], "bad_credentials");
    let said = bad.to_string() + &r.c.logs.tail(1000).join("\n");
    assert!(!said.contains("wrong-password-xyz") && !said.contains("hunter2"));
    r.user(json!({"totp": "135790"}));
    let asked = call("sign_in_elyby", vec![json!(LOGIN.0), json!(LOGIN.1)]);
    assert_eq!(asked["error"]["details"]["kind"], "two_factor");
    let ok = call(
        "sign_in_elyby",
        vec![json!(LOGIN.0), json!(LOGIN.1), json!("135790")],
    );
    assert_eq!(ok["ok"], true, "{ok}");
    for args in [vec![json!(""), json!("x")], vec![json!(5), json!("x")]] {
        assert_eq!(call("sign_in_elyby", args)["ok"], false);
    }
    let id = res["data"]["accounts"][0]["id"].clone();
    let out = call("sign_out_account", vec![id.clone()]);
    assert_eq!(out["data"]["accounts"][0]["needs_login"], true, "{out}");
    assert_eq!(
        call("remove_account", vec![id])["data"]["accounts"],
        json!([])
    );
}
