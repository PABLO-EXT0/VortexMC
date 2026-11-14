//! Phase 4a: ports of test_accounts_instances.py (accounts part), test_microsoft*.py, test_elyby.py,
//! test_local_skins.py and test_secrets/test_auth_redaction vault cases, against the Python fakes.

mod fake;

use base64::Engine;
use serde_json::{json, Map, Value};
use std::sync::Arc;
use std::time::{Duration, Instant};
use vx_core::testing::Oracle;
use vx_game::accounts::vault::{MemoryRing, Ring, TokenVault};
use vx_game::accounts::{msa, AccountServices, Wiring};

fn ctx(dir: &std::path::Path) -> Arc<vx_core::context::AppContext> {
    std::env::set_var("VORTEXMC_TOKEN_STORE", "memory");
    std::env::set_var("VORTEX_MS_LOGIN", "1"); // these tests are about sign-in; Wiring decides per test
    vx_core::context::AppContext::create(Some(dir.join("home"))).unwrap()
}

fn services(c: &Arc<vx_core::context::AppContext>, w: Wiring) -> Arc<AccountServices> {
    AccountServices::new(
        c,
        Arc::new(vx_core::audit::AuditLog::new(c.paths.audit_file())),
        w,
    )
}

fn png(w: u32, h: u32) -> String {
    let mut b = b"\x89PNG\r\n\x1a\n\x00\x00\x00\rIHDR".to_vec();
    b.extend_from_slice(&w.to_be_bytes());
    b.extend_from_slice(&h.to_be_bytes());
    b.extend_from_slice(b"rest-of-a-tiny-png-file");
    base64::engine::general_purpose::STANDARD.encode(b)
}

#[test]
fn offline_uuids_match_python_and_the_game() {
    let mut o = match Oracle::start() {
        Some(o) => o,
        None => return,
    };
    let names = ["Notch", "Steve", "a_b", "XxX_Pro_XxX", "jeb_"];
    let py = o.call(json!({"op": "offline_uuid", "names": names}));
    let rs: Vec<String> = names
        .iter()
        .map(|n| vx_game::accounts::store::offline_uuid(n))
        .collect();
    assert_eq!(json!(rs), py);
    assert_eq!(
        vx_game::accounts::store::offline_uuid("Notch"),
        "b50ad385829d3141a2167e7d7539ba7f"
    );
}

#[test]
fn offline_accounts_add_remove_and_switch() {
    let t = tempfile::tempdir().unwrap();
    let c = ctx(t.path());
    let s = services(
        &c,
        Wiring {
            microsoft: false,
            ..Default::default()
        },
    );
    let data = s.accounts.add_offline("Steve").unwrap();
    let first = data["accounts"][0]["id"].as_str().unwrap().to_string();
    assert_eq!(data["active"], json!(first));
    assert_eq!(
        s.accounts.add_offline("steve").unwrap_err().message,
        "steve already exists"
    );
    assert_eq!(
        s.accounts.add_offline("a b").unwrap_err().message,
        "Player names are 3 to 16 letters, digits or underscores"
    );
    let second = s.accounts.add_offline("Alex").unwrap()["accounts"][1]["id"]
        .as_str()
        .unwrap()
        .to_string();
    s.accounts.set_active(&second).unwrap();
    assert_eq!(s.sessions.view()["token_store"], "none");
    s.sessions.remove(&second).unwrap();
    assert_eq!(s.accounts.list()["active"], json!(first));
    assert_eq!(
        s.accounts.set_active("nope").unwrap_err().message,
        "That account no longer exists"
    );
    assert!(s
        .sessions
        .sign_out(&first)
        .unwrap_err()
        .message
        .contains("later update"));
    let auth = s
        .sessions
        .game_auth(&s.accounts.get(&first).unwrap())
        .unwrap();
    assert_eq!(
        (
            auth["token"].clone(),
            auth["user_type"].clone(),
            auth["online"].clone()
        ),
        (json!("0"), json!("legacy"), json!(false))
    );
    // the file is Python's shape, with a .bak of the last good copy
    let raw: Value =
        serde_json::from_str(&std::fs::read_to_string(c.paths.root.join("accounts.json")).unwrap())
            .unwrap();
    assert_eq!(
        raw["accounts"][0]
            .as_object()
            .unwrap()
            .keys()
            .collect::<Vec<_>>(),
        ["id", "type", "name", "uuid"]
    );
    assert!(c.paths.root.join("accounts.json.bak").exists());
}

#[test]
fn bridge_validation_matches_the_golden_recordings() {
    let t = tempfile::tempdir().unwrap();
    let c = ctx(t.path());
    let s = services(
        &c,
        Wiring {
            microsoft: false,
            ..Default::default()
        },
    );
    let mut reg = vx_core::bridge::Registry::new();
    vx_game::accounts::bridge::register(&mut reg, &s);
    let cat = std::sync::Arc::new(vx_game::accounts::skin_catalog::SkinCatalog::new(
        std::sync::Arc::new(vx_net::apicache::ApiCache::new(t.path().join("c.db"))),
    ));
    vx_game::accounts::bridge::register_catalog(&mut reg, &s, &cat);
    for m in vx_game::accounts::bridge::METHODS {
        let path = vx_core::testing::repo_root().join(format!("tests/golden_bridge/{m}.json"));
        let Ok(text) = std::fs::read_to_string(&path) else {
            continue;
        };
        let cases: Vec<Value> = serde_json::from_str(&text).unwrap();
        for case in cases {
            if !case["case"].as_str().unwrap().starts_with("validation") {
                continue;
            }
            let args: Vec<Value> = case["args"].as_array().unwrap().clone();
            let handler = reg.get(m).unwrap();
            let got = vx_core::envelope(handler(&vx_core::bridge::Args::new(pad(m, args))));
            assert_eq!(got, case["response"], "{m} {}", case["case"]);
        }
    }
}

/// The shell's dispatch fills Python defaults; this test calls handlers directly, so it pads with nulls.
fn pad(_m: &str, mut args: Vec<Value>) -> Vec<Value> {
    args.resize(5.max(args.len()), Value::Null);
    args
}

// --- vault ------------------------------------------------------------------------------------------------------------
#[test]
fn vault_items_are_byte_compatible_with_python() {
    let mut o = match Oracle::start() {
        Some(o) => o,
        None => return,
    };
    let secrets = json!({"refresh_token": "M.R3_BAY.xyz".repeat(30), "token": "eyJ".to_string() + &"a".repeat(2500), "expires_at": 1.5, "owns": true});
    for chunk in [1000usize, 1_000_000] {
        // Python writes, Rust reads
        let items = o.call(
            json!({"op": "vault_write", "account": "acc1", "secrets": secrets, "chunk": chunk}),
        );
        let ring = MemoryRing::default();
        for (k, v) in items.as_object().unwrap() {
            let (svc, user) = k.split_once('|').unwrap();
            ring.set_password(svc, user, v.as_str().unwrap()).unwrap();
        }
        let v = TokenVault::new(Some(Box::new(ring)), chunk);
        assert_eq!(Value::Object(v.get("acc1").unwrap().unwrap()), secrets);
        // Rust writes, Python reads
        let ring = Arc::new(MemoryRing::default());
        struct Shared(Arc<MemoryRing>);
        impl Ring for Shared {
            fn get_password(&self, s: &str, u: &str) -> Result<Option<String>, String> {
                self.0.get_password(s, u)
            }
            fn set_password(&self, s: &str, u: &str, v: &str) -> Result<(), String> {
                self.0.set_password(s, u, v)
            }
            fn delete_password(&self, s: &str, u: &str) -> Result<(), String> {
                self.0.delete_password(s, u)
            }
        }
        let v = TokenVault::new(Some(Box::new(Shared(ring.clone()))), chunk);
        assert!(v.put("acc2", secrets.as_object().unwrap()));
        let items: Map<String, Value> = ring
            .0
            .lock()
            .unwrap()
            .iter()
            .map(|((s, u), val)| (format!("{s}|{u}"), json!(val)))
            .collect();
        assert_eq!(
            o.call(json!({"op": "vault_read", "account": "acc2", "items": items})),
            secrets
        );
        if chunk == 1000 {
            assert!(items.len() > 3, "split into pieces plus the pointer");
        }
    }
}

#[test]
fn vault_put_get_delete_locked_and_memory_fallback() {
    let ring = Arc::new(MemoryRing::default());
    struct Shared(Arc<MemoryRing>);
    impl Ring for Shared {
        fn get_password(&self, s: &str, u: &str) -> Result<Option<String>, String> {
            self.0.get_password(s, u)
        }
        fn set_password(&self, s: &str, u: &str, v: &str) -> Result<(), String> {
            self.0.set_password(s, u, v)
        }
        fn delete_password(&self, s: &str, u: &str) -> Result<(), String> {
            self.0.delete_password(s, u)
        }
    }
    let v = TokenVault::new(Some(Box::new(Shared(ring.clone()))), 10);
    let s = json!({"refresh_token": "abcdefghijklmnopqrstuvwxyz", "token": "t0ken-value-long"})
        .as_object()
        .unwrap()
        .clone();
    assert!(v.put("a", &s));
    assert_eq!(v.get("a").unwrap().unwrap(), s);
    let n_items = ring.0.lock().unwrap().len();
    assert!(v.put("a", &s));
    assert_eq!(
        ring.0.lock().unwrap().len(),
        n_items,
        "the old generation is removed"
    );
    assert!(
        !vx_core::security::redact_text("abcdefghijklmnopqrstuvwxyz", &[]).contains("abcdefghij"),
        "the vault registers what it holds"
    );
    ring.lock(true);
    assert_eq!(v.get("a").unwrap_err().code, "keychain");
    assert!(!v.put("b", &s));
    assert_eq!(v.unsaved(), "refused");
    assert_eq!(v.get("b").unwrap().unwrap(), s, "kept in memory");
    assert_eq!(v.delete("a").unwrap_err().code, "keychain");
    ring.lock(false);
    v.delete("a").unwrap();
    assert!(v.get("a").unwrap().is_none());
    let mem = TokenVault::new(None, 10);
    assert_eq!(mem.kind(), "memory");
    assert!(!mem.put("x", &s));
    let t = tempfile::tempdir().unwrap();
    std::fs::write(
        t.path().join("tokens.json"),
        r#"{"x": {"token": "abc"}, "bad": 5}"#,
    )
    .unwrap();
    assert_eq!(mem.adopt_file(&t.path().join("tokens.json")), 1);
    assert!(!t.path().join("tokens.json").exists());
}

// --- Microsoft against fakemsa ------------------------------------------------------------------------------------
fn ms(
    t: &std::path::Path,
) -> Option<(
    fake::Fake,
    Arc<vx_core::context::AppContext>,
    Arc<AccountServices>,
)> {
    let f = fake::Fake::start("msa")?;
    let e = &f.first["endpoints"];
    let c = ctx(t);
    let endpoints = msa::Endpoints {
        microsoft: e["microsoft"].as_str().unwrap().into(),
        live: e["live"].as_str().unwrap().into(),
        xbox: e["xbox"].as_str().unwrap().into(),
        xsts: e["xsts"].as_str().unwrap().into(),
        minecraft: e["minecraft"].as_str().unwrap().into(),
    };
    std::env::set_var("VORTEX_MS_CLIENT_ID", "client");
    std::env::set_var(
        "VORTEX_MS_REDIRECT_URI",
        "https://login.microsoftonline.com/common/oauth2/nativeclient",
    );
    std::env::set_var("VORTEX_MS_SCOPE", "XboxLive.signin offline_access");
    let s = services(
        &c,
        Wiring {
            endpoints,
            texture_hosts: vec!["127.0.0.1".into()],
            ring: Some(Box::new(MemoryRing::default())),
            microsoft: true,
            min_interval: 0.01,
            tick: Duration::from_millis(10),
            ..Default::default()
        },
    );
    Some((f, c, s))
}

fn wait_task(c: &vx_core::context::AppContext, id: &str) -> Arc<vx_core::tasks::Task> {
    let t = c.tasks.get(id).unwrap();
    let end = Instant::now() + Duration::from_secs(20);
    while !t.finished() && Instant::now() < end {
        std::thread::sleep(Duration::from_millis(20));
    }
    assert!(t.finished());
    t
}

fn login(
    c: &vx_core::context::AppContext,
    s: &AccountServices,
) -> (Arc<vx_core::tasks::Task>, Vec<Value>) {
    let events = Arc::new(std::sync::Mutex::new(vec![]));
    let e = events.clone();
    let sub = c
        .bus
        .subscribe(move |_, d| e.lock().unwrap().push(d.clone()), Some("login"));
    let started = s.sessions.start_login(None).unwrap();
    assert_eq!(started["user_code"], "ABCD-1234");
    assert_eq!(
        started["verification_uri"],
        "https://www.microsoft.com/link"
    );
    let t = wait_task(c, started["task_id"].as_str().unwrap());
    sub.unsubscribe();
    let ev = events.lock().unwrap().clone();
    (t, ev)
}

#[test]
fn microsoft_sign_in_end_to_end_tokens_only_in_the_vault() {
    let t = tempfile::tempdir().unwrap();
    let Some((f, c, s)) = ms(t.path()) else {
        return;
    };
    let (task, events) = login(&c, &s);
    assert_eq!(task.state(), "done", "{}", task.to_value());
    assert_eq!(events.last().unwrap()["state"], "done");
    assert_eq!(events.last().unwrap()["message"], "Notch2");
    let acc = s.accounts.active().unwrap();
    assert_eq!(
        (
            acc["type"].clone(),
            acc["name"].clone(),
            acc["uuid"].clone(),
            acc["owner"].clone()
        ),
        (
            json!("microsoft"),
            json!("Notch2"),
            json!("069a79f444e94726a5befca90e38aaf5"),
            json!(true)
        )
    );
    // the Entra route ran (XboxLive.signin scope), with a d= ticket
    assert!(f.get("live_paths").as_array().unwrap().is_empty());
    assert!(f.get("tickets")[0].as_str().unwrap().starts_with("d=MS"));
    // no token anywhere on disk or in the log
    let mut all = String::new();
    for e in walk(&c.paths.root) {
        all += &String::from_utf8_lossy(&std::fs::read(e).unwrap_or_default());
    }
    all += &c.logs.tail(1000).join("\n");
    for secret in ["MCTOKEN", "RT1", "MS1"] {
        assert!(!all.contains(secret), "{secret} leaked");
    }
    let id = acc["id"].as_str().unwrap();
    let ga = s.sessions.game_auth(&acc).unwrap();
    assert_eq!(
        (
            ga["token"].clone(),
            ga["xuid"].clone(),
            ga["user_type"].clone(),
            ga["online"].clone()
        ),
        (json!("MCTOKEN1"), json!("2535"), json!("msa"), json!(true))
    );
    // forced refresh: Microsoft rotates the refresh token
    let m = s.sessions.microsoft.as_ref().unwrap();
    let fresh = m.fresh(id, true).unwrap();
    assert_eq!(fresh["refresh_token"], "RT2");
    assert_eq!(fresh["token"], "MCTOKEN2");
    // revoked refresh: the row asks for a new sign-in
    f.set("refresh_error", json!("invalid_grant"));
    assert_eq!(m.fresh(id, true).unwrap_err().code, "sign_in_expired");
    assert_eq!(s.accounts.get(id).unwrap()["needs_login"], true);
    // sign out keeps the row and forgets the tokens
    s.sessions.sign_out(id).unwrap();
    assert!(m.vault.get(id).unwrap().is_none());
    assert_eq!(s.accounts.get(id).unwrap()["owner"], false);
}

fn walk(dir: &std::path::Path) -> Vec<std::path::PathBuf> {
    let mut out = vec![];
    for e in std::fs::read_dir(dir).into_iter().flatten().flatten() {
        let p = e.path();
        if p.is_dir() {
            out.extend(walk(&p))
        } else {
            out.push(p)
        }
    }
    out
}

#[test]
fn microsoft_refusals_have_their_designed_kinds() {
    let t = tempfile::tempdir().unwrap();
    let Some((f, c, s)) = ms(t.path()) else {
        return;
    };
    for (attr, value, kind) in [
        ("xerr", json!(2148916233u64), "no_xbox"),
        ("app_approved", json!(false), "not_approved"),
        ("owned", json!(false), "no_license"),
    ] {
        f.set(attr, value.clone());
        if attr == "owned" {
            f.set("has_profile", json!(false));
        }
        let (task, events) = login(&c, &s);
        assert_eq!(task.state(), "error");
        assert_eq!(events.last().unwrap()["kind"], kind, "{attr}");
        f.set(
            attr,
            if attr == "xerr" {
                Value::Null
            } else {
                json!(true)
            },
        );
        f.set("has_profile", json!(true));
    }
    f.set("polls", json!(["authorization_declined"]));
    let (_, events) = login(&c, &s);
    assert_eq!(events.last().unwrap()["kind"], "denied");
}

#[test]
fn microsoft_skins_profile_upload_variant_cape() {
    let t = tempfile::tempdir().unwrap();
    let Some((f, c, s)) = ms(t.path()) else {
        return;
    };
    login(&c, &s);
    let id = s.accounts.active().unwrap()["id"]
        .as_str()
        .unwrap()
        .to_string();
    let p = s.skins.profile(&id).unwrap();
    assert_eq!(p["name"], "Notch2");
    assert!(p["skin"].is_string() && p["capes"][0]["alias"] == "Migrator" && p["stale"] == false);
    assert!(s.skins.head(&id).unwrap()["data"].is_string());
    let up = s.skins.upload(&id, &png(64, 64), "slim").unwrap();
    assert_eq!(up["variant"], "slim");
    assert_eq!(
        s.skins
            .upload(&id, &png(32, 32), "slim")
            .unwrap_err()
            .message,
        "A skin must be 64x64 or 64x32 pixels, this one is 32x32"
    );
    assert!(s.skins.set_cape(&id, Some("cape1")).unwrap()["capes"][0]["active"] == true);
    assert!(s.skins.set_cape(&id, None).unwrap()["capes"][0]["active"] == false);
    s.skins.reset(&id).unwrap();
    let _ = f;
}

#[test]
fn horizon_owner_gate() {
    let t = tempfile::tempdir().unwrap();
    let Some((f, c, s)) = ms(t.path()) else {
        return;
    };
    std::env::set_var("VORTEX_OWNER_GATE", "1");
    let m = s.sessions.microsoft.clone().unwrap();
    assert!(!m.horizon_open());
    assert_eq!(m.require_owner().unwrap_err().code, "owner_required");
    login(&c, &s);
    assert!(m.has_owner() && m.horizon_open());
    let pass = m.owner_launch(None).unwrap();
    assert_eq!(pass.owner.unwrap()["name"], "Notch2");
    assert_eq!(pass.session.unwrap()["user_type"], "msa");
    f.set("owned", json!(false));
    assert_eq!(m.owner_launch(None).unwrap_err().code, "owner_required");
    std::env::set_var("VORTEX_OWNER_GATE", "0");
    let pass = m.owner_launch(None).unwrap();
    assert!(
        pass.owner.is_none()
            && pass.offline == "This account does not own Minecraft: Java Edition."
    );
    std::env::remove_var("VORTEX_OWNER_GATE");
}

// --- Ely.by against fakeely -------------------------------------------------------------------------------------------
#[test]
fn elyby_sign_in_two_factor_renew_and_launch() {
    let Some(f) = fake::Fake::start("ely") else {
        return;
    };
    let t = tempfile::tempdir().unwrap();
    let c = ctx(t.path());
    let s = services(
        &c,
        Wiring {
            ely_base: f.base(),
            ring: Some(Box::new(MemoryRing::default())),
            microsoft: false,
            ..Default::default()
        },
    );
    let ely = &s.sessions.ely;
    let e = ely
        .sign_in("steve@example.org", "wrong", &Value::Null, None)
        .unwrap_err();
    assert_eq!(
        (e.code, e.details["kind"].clone()),
        ("auth", json!("bad_credentials"))
    );
    let a = ely
        .sign_in("steve@example.org", "hunter2", &Value::Null, None)
        .unwrap();
    assert_eq!(
        (a["type"].clone(), a["name"].clone(), a["uuid"].clone()),
        (json!("elyby"), json!("ElySteve"), json!("e".repeat(32)))
    );
    let id = a["id"].as_str().unwrap().to_string();
    assert_eq!(s.sessions.view()["token_store"], "keychain");
    let ga = s.sessions.game_auth(&s.accounts.get(&id).unwrap()).unwrap();
    assert_eq!(
        (
            ga["user_type"].clone(),
            ga["injector"].clone(),
            ga["online"].clone()
        ),
        (json!("mojang"), json!(true), json!(true))
    );
    // the server forgets the token: it is renewed with the client token
    f.set("tokens", json!({}));
    let fresh = ely.fresh(&id);
    assert_eq!(fresh.unwrap_err().code, "sign_in_expired"); // refresh needs the old token to be known: Ely.by says sign in again
    assert_eq!(s.accounts.get(&id).unwrap()["needs_login"], true);
    // two-factor
    f.users(json!({"tfa@example.org": {"password": "pw", "uuid": "f".repeat(32), "name": "Tfa", "totp": "123456"}}));
    assert_eq!(
        ely.sign_in("tfa@example.org", "pw", &Value::Null, None)
            .unwrap_err()
            .details["kind"],
        "two_factor"
    );
    assert_eq!(
        ely.sign_in("tfa@example.org", "pw", &json!("12 34"), None)
            .unwrap_err()
            .details["kind"],
        "bad_totp"
    );
    ely.sign_in("tfa@example.org", "pw", &json!("123 456"), None)
        .unwrap();
    // the password is never stored or logged
    let mut all = String::new();
    for p in walk(&c.paths.root) {
        all += &String::from_utf8_lossy(&std::fs::read(p).unwrap_or_default());
    }
    assert!(!all.contains("hunter2") && !all.contains("ELYTOKEN"));
    // sign out ends the sign-in on the server
    s.sessions.sign_out(&id).unwrap();
    let reqs = f.get("requests");
    assert!(reqs
        .as_array()
        .unwrap()
        .iter()
        .any(|r| r[1] == "/auth/invalidate"));
}

// --- local and saved skins (test_local_skins.py) ------------------------------------------------------------------------
#[test]
fn local_skins_for_offline_profiles_and_saved_skins() {
    let t = tempfile::tempdir().unwrap();
    let c = ctx(t.path());
    let s = services(
        &c,
        Wiring {
            microsoft: false,
            ring: Some(Box::new(MemoryRing::default())),
            ..Default::default()
        },
    );
    let id = s.accounts.add_offline("Steve").unwrap()["active"]
        .as_str()
        .unwrap()
        .to_string();
    assert_eq!(s.skins.head(&id).unwrap(), Value::Null);
    let p = s.skins.upload(&id, &png(64, 64), "slim").unwrap();
    assert_eq!(
        (p["variant"].clone(), p["local"].clone()),
        (json!("slim"), json!(true))
    );
    assert!(s.accounts.get(&id).unwrap()["skin_url"]
        .as_str()
        .unwrap()
        .starts_with("local:"));
    assert_eq!(s.skins.look(&s.accounts.get(&id).unwrap())["model"], "slim");
    assert_eq!(
        s.skins.upload(&id, "%%%", "slim").unwrap_err().message,
        "That file could not be read"
    );
    assert_eq!(
        s.skins
            .upload(&id, &png(10, 10), "slim")
            .unwrap_err()
            .message,
        "A skin must be 64x64 or 64x32 pixels; this one is 10x10"
    );
    assert_eq!(
        s.skins.set_variant(&id, "wide").unwrap_err().message,
        "The arm style must be classic or slim"
    );
    assert_eq!(
        s.skins.set_cape(&id, Some("x")).unwrap_err().message,
        "Capes need a Microsoft account"
    );
    s.skins.reset(&id).unwrap();
    assert_eq!(s.skins.head(&id).unwrap(), Value::Null);
    // a swapped file is re-checked on every read
    std::fs::write(
        c.paths.root.join(format!("skins_local/{id}.png")),
        b"not a png",
    )
    .unwrap();
    assert_eq!(s.skins.head(&id).unwrap(), Value::Null);
    let row = s
        .saved
        .save("  My   skin ", &png(64, 64), "classic")
        .unwrap();
    assert_eq!(row["name"], "My skin");
    assert_eq!(s.saved.list()[0]["id"], row["id"]);
    s.saved.delete(row["id"].as_str().unwrap()).unwrap();
    assert_eq!(s.saved.delete("../../x").unwrap_err().code, "not_found");
}

/// `open_microsoft_login` (test_microsoft.py has no case for it: Python's handler is three lines). The sign-in page of
/// the running login goes to the system opener (a fake `xdg-open` here, never a real browser); before a login starts
/// it says so.
#[cfg(target_os = "linux")]
#[test]
fn open_microsoft_login_opens_the_running_logins_page_only() {
    use std::os::unix::fs::PermissionsExt;
    let t = tempfile::tempdir().unwrap();
    let Some((f, c, s)) = ms(t.path()) else {
        return;
    };
    let mut reg = vx_core::bridge::Registry::new();
    vx_game::accounts::bridge::register(&mut reg, &s);
    let call = || {
        vx_core::envelope(reg.get("open_microsoft_login").unwrap()(
            &vx_core::bridge::Args::new(vec![]),
        ))
    };
    let before = call();
    assert_eq!(before["ok"], false);
    assert_eq!(before["error"]["message"], "Start signing in first");
    let bin = tempfile::tempdir().unwrap();
    let log = bin.path().join("opened.txt");
    let script = bin.path().join("xdg-open");
    std::fs::write(
        &script,
        format!("#!/bin/sh\nprintf '%s' \"$1\" > {}\n", log.display()),
    )
    .unwrap();
    std::fs::set_permissions(&script, std::fs::Permissions::from_mode(0o755)).unwrap();
    let old = std::env::var("PATH").unwrap_or_default();
    std::env::set_var("PATH", format!("{}:{old}", bin.path().display()));
    let started = s.sessions.start_login(None).unwrap();
    let got = call();
    std::env::set_var("PATH", old);
    assert_eq!(got, json!({"ok": true, "data": true}));
    assert_eq!(
        std::fs::read_to_string(&log).unwrap(),
        "https://www.microsoft.com/link"
    );
    wait_task(&c, started["task_id"].as_str().unwrap());
    drop(f);
}
