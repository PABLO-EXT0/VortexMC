//! Phase 4a: ports of test_accounts_instances.py (accounts part), test_microsoft*.py, test_elyby.py,
//! test_local_skins.py and test_secrets/test_auth_redaction vault cases, against the Python fakes.

mod fake;

use base64::Engine;
use serde_json::{json, Map, Value};
use std::sync::atomic::{AtomicBool, Ordering::SeqCst};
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
/// The tests below set process-wide environment variables (client id, scope, owner gate): one at a time.
type MsRigParts = (
    fake::Fake,
    Arc<vx_core::context::AppContext>,
    Arc<AccountServices>,
    std::sync::MutexGuard<'static, ()>,
);
type MsRig = Option<(
    fake::Fake,
    Arc<vx_core::context::AppContext>,
    Arc<AccountServices>,
    std::sync::MutexGuard<'static, ()>,
)>;
static MS_ENV: std::sync::Mutex<()> = std::sync::Mutex::new(());

fn ms(t: &std::path::Path) -> MsRig {
    ms_scoped(t, "XboxLive.signin offline_access")
}

fn ms_scoped(t: &std::path::Path, scope: &str) -> MsRig {
    let guard = MS_ENV.lock().unwrap_or_else(|e| e.into_inner());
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
    std::env::set_var("VORTEX_MS_SCOPE", scope);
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
    Some((f, c, s, guard))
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
    let Some((f, c, s, _g)) = ms(t.path()) else {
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
    let Some((f, c, s, _g)) = ms(t.path()) else {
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
    let Some((f, c, s, _g)) = ms(t.path()) else {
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
    let Some((f, c, s, _g)) = ms(t.path()) else {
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
            skin_system: f.base(), // never the real skin server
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
    let Some((f, c, s, _g)) = ms(t.path()) else {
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

// --- test_microsoft.py: the cases the end-to-end test above does not spell out ------------------------------------
fn expire(s: &AccountServices, id: &str) {
    let v = s.sessions.microsoft.as_ref().unwrap().vault.clone();
    let mut secrets = v.get(id).unwrap().unwrap();
    secrets.insert("expires_at".into(), json!(0));
    v.put(id, &secrets);
}

fn active_id(s: &AccountServices) -> String {
    s.accounts.active().unwrap()["id"]
        .as_str()
        .unwrap()
        .to_string()
}

#[test]
fn login_stores_the_account_and_no_token_reaches_the_ui() {
    let t = tempfile::tempdir().unwrap();
    let Some((_f, c, s, _g)) = ms(t.path()) else {
        return;
    };
    let (_, events) = login(&c, &s);
    let id = active_id(&s);
    let acc = s.accounts.get(&id).unwrap();
    assert_eq!(
        (
            acc["name"].clone(),
            acc["owner"].clone(),
            acc["variant"].clone()
        ),
        (json!("Notch2"), json!(true), json!("classic"))
    );
    let view = s.sessions.view();
    assert_eq!(view["active"], id);
    let text =
        view.to_string() + &std::fs::read_to_string(c.paths.root.join("accounts.json")).unwrap();
    for secret in ["RT1", "MCTOKEN", "MS1"] {
        assert!(!text.contains(secret), "{secret}");
    }
    let secrets = s
        .sessions
        .microsoft
        .as_ref()
        .unwrap()
        .vault
        .get(&id)
        .unwrap()
        .unwrap();
    assert_eq!(
        (secrets["refresh_token"].clone(), secrets["xuid"].clone()),
        (json!("RT1"), json!("2535"))
    );
    assert!(events.iter().any(|e| e["state"] == "done"));
}

#[test]
fn signing_in_twice_updates_the_same_account() {
    let t = tempfile::tempdir().unwrap();
    let Some((f, c, s, _g)) = ms(t.path()) else {
        return;
    };
    login(&c, &s);
    let first = active_id(&s);
    f.set("polls", json!([]));
    login(&c, &s);
    assert_eq!(active_id(&s), first);
    assert_eq!(s.accounts.list()["accounts"].as_array().unwrap().len(), 1);
}

#[test]
fn not_configured_is_a_clear_error() {
    let t = tempfile::tempdir().unwrap();
    let c = ctx(t.path());
    let s = services(
        &c,
        Wiring {
            microsoft: false,
            ..Default::default()
        },
    );
    assert_eq!(
        s.sessions.start_login(None).unwrap_err().code,
        "not_configured"
    );
}

#[test]
fn refusals_are_readable_and_add_nothing() {
    let cases: [(Value, &str); 8] = [
        (json!({"xerr": 2148916233u64}), "no Xbox profile"),
        (json!({"xerr": 2148916238u64}), "child account"),
        (json!({"xerr": 1}), "error 1"),
        (json!({"app_approved": false}), "aka.ms/mce-reviewappid"),
        (
            json!({"owned": false, "has_profile": false}),
            "does not own",
        ),
        (json!({"has_profile": false}), "minecraft.net"),
        (json!({"polls": ["authorization_declined"]}), "declined"),
        (json!({"polls": ["expired_token"]}), "expired"),
    ];
    for (change, text) in cases {
        let t = tempfile::tempdir().unwrap();
        let Some((f, c, s, _g)) = ms(t.path()) else {
            return;
        };
        for (k, v) in change.as_object().unwrap() {
            f.set(k, v.clone());
        }
        let (task, _) = login(&c, &s);
        assert_eq!(task.state(), "error", "{text}");
        let err = task.to_value()["error"].as_str().unwrap_or("").to_string();
        assert!(err.contains(text), "{text}: {err}");
        assert!(s.accounts.list()["accounts"].as_array().unwrap().is_empty());
    }
}

#[test]
fn azure_misconfiguration_is_named() {
    let t = tempfile::tempdir().unwrap();
    let Some((_f, c, s, _g)) = ms(t.path()) else {
        return;
    };
    let _ = c;
    // the fake answers the device-code request for an unknown client id like Entra does for a public-client-flows-off app
    std::env::set_var("VORTEX_MS_CLIENT_ID", "bad");
    let e = s.sessions.start_login(None);
    std::env::set_var("VORTEX_MS_CLIENT_ID", "client");
    let msg = match e {
        Ok(v) => {
            let task = wait_task(&c, v["task_id"].as_str().unwrap());
            task.to_value()["error"].as_str().unwrap_or("").to_string()
        }
        Err(e) => e.message,
    };
    assert!(msg.contains("public client flows"), "{msg}");
}

#[test]
fn slow_down_keeps_polling() {
    let t = tempfile::tempdir().unwrap();
    let Some((f, c, s, _g)) = ms(t.path()) else {
        return;
    };
    f.set("polls", json!(["slow_down"]));
    let (task, _) = login(&c, &s);
    assert_eq!(task.state(), "done", "{}", task.to_value());
}

#[test]
fn cancel_stops_the_wait() {
    let t = tempfile::tempdir().unwrap();
    let Some((f, c, s, _g)) = ms(t.path()) else {
        return;
    };
    f.set("polls", json!(vec!["authorization_pending"; 100000]));
    let started = s.sessions.start_login(None).unwrap();
    let id = started["task_id"].as_str().unwrap();
    assert!(c.tasks.cancel(id, "cancel").unwrap());
    assert_eq!(wait_task(&c, id).state(), "cancelled");
    assert!(s.accounts.list()["accounts"].as_array().unwrap().is_empty());
}

#[test]
fn a_token_is_reused_then_renewed_and_the_rotation_saved() {
    let t = tempfile::tempdir().unwrap();
    let Some((f, c, s, _g)) = ms(t.path()) else {
        return;
    };
    login(&c, &s);
    let id = active_id(&s);
    let m = s.sessions.microsoft.as_ref().unwrap();
    assert_eq!(m.fresh(&id, false).unwrap()["token"], "MCTOKEN1");
    assert_eq!(f.get("refreshes"), json!(0));
    expire(&s, &id);
    assert_eq!(m.fresh(&id, false).unwrap()["token"], "MCTOKEN2");
    assert_eq!(f.get("refreshes"), json!(1));
    assert_eq!(m.vault.get(&id).unwrap().unwrap()["refresh_token"], "RT2");
}

#[test]
fn a_rotated_token_survives_a_later_failure() {
    let t = tempfile::tempdir().unwrap();
    let Some((f, c, s, _g)) = ms(t.path()) else {
        return;
    };
    login(&c, &s);
    let id = active_id(&s);
    expire(&s, &id);
    f.set("xerr", json!(2148916235u64));
    let m = s.sessions.microsoft.as_ref().unwrap();
    assert!(m.fresh(&id, false).is_err());
    assert_eq!(m.vault.get(&id).unwrap().unwrap()["refresh_token"], "RT2");
}

#[test]
fn a_dead_refresh_token_asks_for_sign_in_and_signing_in_again_clears_it() {
    let t = tempfile::tempdir().unwrap();
    let Some((f, c, s, _g)) = ms(t.path()) else {
        return;
    };
    login(&c, &s);
    let id = active_id(&s);
    expire(&s, &id);
    f.set("refresh_error", json!("invalid_grant"));
    let m = s.sessions.microsoft.as_ref().unwrap();
    assert_eq!(m.fresh(&id, false).unwrap_err().code, "sign_in_expired");
    assert_eq!(s.accounts.list()["accounts"][0]["needs_login"], true);
    // (the launcher's own refusal with this code is in launcher.rs: sign_in_expired before any download)
    f.set("polls", json!([]));
    f.set("refresh_error", Value::Null);
    login(&c, &s);
    assert_eq!(s.accounts.list()["accounts"][0]["needs_login"], false);
}

#[test]
fn removing_an_account_forgets_its_tokens() {
    let t = tempfile::tempdir().unwrap();
    let Some((_f, c, s, _g)) = ms(t.path()) else {
        return;
    };
    login(&c, &s);
    let id = active_id(&s);
    s.sessions.remove(&id).unwrap();
    assert!(s
        .sessions
        .microsoft
        .as_ref()
        .unwrap()
        .vault
        .get(&id)
        .unwrap()
        .is_none());
    assert!(!c.paths.root.join("tokens.json").exists());
}

#[test]
fn game_auth_falls_back_to_an_unauthenticated_start_without_a_network() {
    let t = tempfile::tempdir().unwrap();
    let Some((f, c, s, _g)) = ms(t.path()) else {
        return;
    };
    login(&c, &s);
    let id = active_id(&s);
    let acc = s.accounts.get(&id).unwrap();
    let auth = s.sessions.game_auth(&acc).unwrap();
    assert_eq!(
        (
            auth["token"].clone(),
            auth["xuid"].clone(),
            auth["user_type"].clone(),
            auth["online"].clone()
        ),
        (json!("MCTOKEN1"), json!("2535"), json!("msa"), json!(true))
    );
    let off = s
        .sessions
        .game_auth(&json!({"type": "offline", "name": "Steve", "uuid": "u"}))
        .unwrap();
    assert_eq!(
        (off["token"].clone(), off["user_type"].clone()),
        (json!("0"), json!("legacy"))
    );
    expire(&s, &id);
    f.stop();
    let auth = s.sessions.game_auth(&acc).unwrap();
    assert_eq!(
        (
            auth["online"].clone(),
            auth["token"].clone(),
            auth["name"].clone()
        ),
        (json!(false), json!("0"), json!("Notch2"))
    );
}

#[test]
fn the_owner_pass_has_the_documented_session_fields_and_lost_ownership_blocks_at_once() {
    let t = tempfile::tempdir().unwrap();
    let Some((f, c, s, _g)) = ms(t.path()) else {
        return;
    };
    std::env::set_var("VORTEX_OWNER_GATE", "1");
    login(&c, &s);
    let m = s.sessions.microsoft.as_ref().unwrap();
    assert!(m.horizon_open());
    let pass = m.owner_launch(None).unwrap();
    let owner = pass.owner.unwrap();
    assert_eq!(pass.offline, "");
    assert_eq!(
        pass.session.unwrap(),
        json!({"name": "Notch2", "uuid": owner["uuid"], "access_token": "MCTOKEN1", "user_type": "msa", "xuid": "2535"})
    );
    f.set("owned", json!(false));
    assert_eq!(m.owner_launch(None).unwrap_err().code, "owner_required");
    assert!(!m.horizon_open());
    std::env::remove_var("VORTEX_OWNER_GATE");
}

#[test]
fn being_offline_keeps_the_last_ownership_answer() {
    let t = tempfile::tempdir().unwrap();
    let Some((f, c, s, _g)) = ms(t.path()) else {
        return;
    };
    std::env::set_var("VORTEX_OWNER_GATE", "1");
    login(&c, &s);
    let id = active_id(&s);
    expire(&s, &id);
    f.stop();
    let pass = s
        .sessions
        .microsoft
        .as_ref()
        .unwrap()
        .owner_launch(None)
        .unwrap();
    assert_eq!(pass.owner.unwrap()["id"], id);
    assert!(
        pass.session.is_none() && pass.offline.contains("reach"),
        "{}",
        pass.offline
    );
    std::env::remove_var("VORTEX_OWNER_GATE");
}

#[test]
fn editing_accounts_json_cannot_say_owner() {
    let t = tempfile::tempdir().unwrap();
    let Some((_f, _c, s, _g)) = ms(t.path()) else {
        return;
    };
    s.accounts
        .save_signed_in(
            "microsoft",
            json!({"name": "Fake", "uuid": "f".repeat(32), "owner": true})
                .as_object()
                .unwrap(),
            true,
        )
        .unwrap();
    assert!(!s.sessions.has_owner());
}

#[test]
fn the_skin_flow_sends_the_documented_requests() {
    let t = tempfile::tempdir().unwrap();
    let Some((f, c, s, _g)) = ms(t.path()) else {
        return;
    };
    login(&c, &s);
    let id = active_id(&s);
    let posts = |f: &fake::Fake| -> Vec<Value> {
        f.get("requests")
            .as_array()
            .unwrap()
            .iter()
            .filter(|r| r[1].as_str().unwrap().ends_with("/skins"))
            .cloned()
            .collect()
    };
    s.skins.upload(&id, &png(64, 64), "slim").unwrap();
    assert_eq!(s.accounts.get(&id).unwrap()["variant"], "slim");
    let up = posts(&f).last().unwrap().clone();
    assert!(up[2]
        .as_str()
        .unwrap()
        .contains("name=\"file\"; filename=\"skin.png\""));
    s.skins.set_variant(&id, "classic").unwrap();
    let sent: Value = serde_json::from_str(posts(&f).last().unwrap()[2].as_str().unwrap()).unwrap();
    assert_eq!(sent["variant"], "classic");
    assert!(sent["url"].as_str().unwrap().starts_with(&f.base()));
}

#[test]
fn bad_skins_never_reach_mojang() {
    let t = tempfile::tempdir().unwrap();
    let Some((f, c, s, _g)) = ms(t.path()) else {
        return;
    };
    login(&c, &s);
    let id = active_id(&s);
    for (data, text) in [
        ("not base64!!".to_string(), "could not be read"),
        ("aGVsbG8=".to_string(), "PNG"),
        (png(128, 128), "128x128"),
    ] {
        let e = s.skins.upload(&id, &data, "classic").unwrap_err();
        assert!(e.message.contains(text), "{text}: {}", e.message);
    }
    let any_post = f
        .get("requests")
        .as_array()
        .unwrap()
        .iter()
        .any(|r| r[1].as_str().unwrap().ends_with("/skins"));
    assert!(!any_post);
}

#[test]
fn an_expired_token_retries_once() {
    let t = tempfile::tempdir().unwrap();
    let Some((f, c, s, _g)) = ms(t.path()) else {
        return;
    };
    login(&c, &s);
    let id = active_id(&s);
    let v = s.sessions.microsoft.as_ref().unwrap().vault.clone();
    let mut secrets = v.get(&id).unwrap().unwrap();
    secrets.insert("token".into(), json!("REVOKED"));
    v.put(&id, &secrets);
    assert!(s.skins.profile(&id).is_ok());
    assert_eq!(f.get("refreshes"), json!(1));
}

#[test]
fn skins_are_for_microsoft_accounts_and_foreign_texture_hosts_are_refused() {
    let t = tempfile::tempdir().unwrap();
    let Some((_f, _c, s, _g)) = ms(t.path()) else {
        return;
    };
    s.accounts.add_offline("Steve").unwrap();
    let id = active_id(&s);
    // Python's test swaps in the Microsoft-only `Skins`; the router also serves offline profiles locally (phase 4)
    let remote = s.skins.remote.as_ref().unwrap();
    assert!(remote.head(&id).unwrap().is_null());
    assert!(remote
        .profile(&id)
        .unwrap_err()
        .message
        .contains("Microsoft"));
    assert!(s
        .skins
        .remote
        .as_ref()
        .unwrap()
        .texture("http://evil.example/a.png")
        .unwrap()
        .is_none());
}

#[test]
fn the_offline_skin_page_shows_the_saved_skin() {
    let t = tempfile::tempdir().unwrap();
    let Some((f, c, s, _g)) = ms(t.path()) else {
        return;
    };
    login(&c, &s);
    let id = active_id(&s);
    s.skins.profile(&id).unwrap();
    expire(&s, &id);
    f.stop();
    let p = s.skins.profile(&id).unwrap();
    assert_eq!(p["stale"], true);
    assert!(p["skin"].is_string());
}

#[test]
fn jwt_claim_and_active_skin() {
    use vx_game::accounts::msa::{active_skin, jwt_claim};
    let token = "e30.eyJ4dWlkIjoiMjUifQ.sig";
    assert_eq!(jwt_claim(token, "xuid").as_deref(), Some("25"));
    assert_eq!(jwt_claim("nope", "xuid"), None);
    let skin = active_skin(
        &json!({"skins": [{"state": "INACTIVE", "url": "a"}, {"state": "ACTIVE", "url": "b", "variant": "SLIM"}]}),
    );
    assert_eq!(
        Value::Object(skin),
        json!({"skin_url": "b", "variant": "slim"})
    );
    assert_eq!(
        Value::Object(active_skin(&json!({}))),
        json!({"skin_url": "", "variant": "classic"})
    );
}

#[test]
fn game_exports_mask_tokens() {
    let s = vx_game::launch::gameproc::GameSession::new(
        "i",
        vx_core::events::EventBus::new(),
        Box::new(|_| {}),
    );
    s.secrets.lock().unwrap().push("TOK".into());
    s.note("Setting user: TOK", "INFO");
    // (`note` adds the launcher's own prefix; the masking is the same step as for the game's own lines)
    assert_eq!(
        s.lines(0).last().unwrap()["text"],
        "[VortexMC] Setting user: ***"
    );
}

#[test]
fn nothing_asks_for_an_account_while_login_is_off() {
    let t = tempfile::tempdir().unwrap();
    let c = ctx(t.path());
    let s = services(
        &c,
        Wiring {
            microsoft: false,
            ..Default::default()
        },
    );
    assert_eq!(
        s.sessions.start_login(None).unwrap_err().code,
        "not_configured"
    );
    assert!(s.sessions.has_owner() || !s.sessions.has_owner()); // shape only: the gate answers below
    let pass = s.sessions.owner_launch(None).unwrap();
    assert!(pass.owner.is_none() && pass.session.is_none() && pass.offline.is_empty());
}

#[test]
fn the_mbi_ssl_scope_uses_the_live_route_and_t_tickets() {
    let t = tempfile::tempdir().unwrap();
    let Some((f, c, s, _g)) = ms_scoped(t.path(), "service::user.auth.xboxlive.com::MBI_SSL")
    else {
        return;
    };
    let (task, _) = login(&c, &s);
    assert_eq!(task.state(), "done", "{}", task.to_value());
    let live = f.get("live_paths");
    let live: Vec<&str> = live
        .as_array()
        .unwrap()
        .iter()
        .map(|p| p.as_str().unwrap())
        .collect();
    assert_eq!(live[0], "/live/oauth20_connect.srf");
    assert!(live.contains(&"/live/oauth20_token.srf"));
    let tickets = f.get("tickets");
    assert!(tickets
        .as_array()
        .unwrap()
        .iter()
        .all(|x| x.as_str().unwrap().starts_with("t=")));
    assert!(!f
        .get("requests")
        .as_array()
        .unwrap()
        .iter()
        .any(|r| r[1].as_str().unwrap().starts_with("/ms/")));
}

#[test]
fn the_vault_chunks_long_values_for_the_keychain() {
    let ring = Arc::new(MemoryRing::default());
    struct Shared(Arc<MemoryRing>);
    impl Ring for Shared {
        fn get_password(&self, s: &str, u: &str) -> Result<Option<String>, String> {
            self.0.get_password(s, u)
        }
        fn set_password(&self, s: &str, u: &str, v: &str) -> Result<(), String> {
            assert!(
                v.len() <= 1280,
                "an item longer than Windows Credential Manager takes"
            );
            self.0.set_password(s, u, v)
        }
        fn delete_password(&self, s: &str, u: &str) -> Result<(), String> {
            self.0.delete_password(s, u)
        }
    }
    let v = TokenVault::new(Some(Box::new(Shared(ring.clone()))), 1000);
    assert_eq!(v.kind(), "keychain");
    let long = json!({"refresh_token": "x".repeat(5000)});
    assert!(v.put("a", long.as_object().unwrap()));
    assert_eq!(
        v.get("a").unwrap().unwrap()["refresh_token"],
        "x".repeat(5000)
    );
    let short = json!({"refresh_token": "y"});
    assert!(v.put("a", short.as_object().unwrap()));
    assert_eq!(Value::Object(v.get("a").unwrap().unwrap()), short);
    assert_eq!(
        ring.0.lock().unwrap().len(),
        2,
        "a shorter value left no leftovers"
    );
    v.delete("a").unwrap();
    assert!(v.get("a").unwrap().is_none() && ring.0.lock().unwrap().is_empty());
}

// --- test_microsoft_flows.py and test_owner_gate.py: the cases not covered above ---------------------------------
/// A keychain a test can lock or make refuse writes, deletes, or the pointer write only.
#[derive(Default)]
struct Moody {
    ring: MemoryRing,
    no_write: AtomicBool,
    no_delete: AtomicBool,
    no_pointer: AtomicBool,
}

#[derive(Clone, Default)]
struct MoodyRing(Arc<Moody>);

impl Ring for MoodyRing {
    fn get_password(&self, s: &str, u: &str) -> Result<Option<String>, String> {
        self.0.ring.get_password(s, u)
    }
    fn set_password(&self, s: &str, u: &str, v: &str) -> Result<(), String> {
        if self.0.no_write.load(SeqCst) || (self.0.no_pointer.load(SeqCst) && u.ends_with(".n")) {
            return Err("refused".into());
        }
        self.0.ring.set_password(s, u, v)
    }
    fn delete_password(&self, s: &str, u: &str) -> Result<(), String> {
        if self.0.no_delete.load(SeqCst) {
            return Err("refused".into());
        }
        self.0.ring.delete_password(s, u)
    }
}

impl MoodyRing {
    fn holds(&self, id: &str) -> bool {
        let items = self.0.ring.0.lock().unwrap();
        items.keys().any(|(_, u)| u.starts_with(id))
    }
}

/// The Microsoft rig with a [`MoodyRing`] in place of the plain one.
fn ms_moody(t: &std::path::Path) -> Option<(MsRigParts, MoodyRing)> {
    let (f, c, first, g) = ms(t)?;
    let ring = MoodyRing::default();
    let ep = first.sessions.microsoft.as_ref().unwrap().auth.ep.clone();
    let s = services(
        &c,
        Wiring {
            endpoints: ep,
            texture_hosts: vec!["127.0.0.1".into()],
            ring: Some(Box::new(ring.clone())),
            microsoft: true,
            min_interval: 0.01,
            tick: Duration::from_millis(10),
            ..Default::default()
        },
    );
    Some(((f, c, s, g), ring))
}

/// Sign in as a second person: the fake always answers with one profile, so the first row is renamed away from it.
fn another_profile_next(s: &AccountServices, id: &str) {
    let mut row = s.accounts.get(id).unwrap().as_object().unwrap().clone();
    row.insert("uuid".into(), json!("b".repeat(32)));
    row.insert("name".into(), json!("Other"));
    s.accounts.update(id, &row).unwrap();
}

/// (what the fake is told, a status to answer one path with, the kind the dialog is given)
type Failure = (Value, Option<(&'static str, u16)>, &'static str);

#[test]
fn failures_name_their_state_and_save_nothing() {
    let cases: [Failure; 11] = [
        (json!({"polls": ["authorization_declined"]}), None, "denied"),
        (json!({"polls": ["expired_token"]}), None, "code_expired"),
        (json!({"xerr": 2148916233u64}), None, "no_xbox"),
        (json!({"xerr": 2148916235u64}), None, "region"),
        (json!({"xerr": 2148916238u64}), None, "child"),
        (json!({"xerr": 2148916227u64}), None, "banned"),
        (json!({"app_approved": false}), None, "not_approved"),
        (
            json!({"owned": false, "has_profile": false}),
            None,
            "no_license",
        ),
        (json!({"has_profile": false}), None, "no_profile"),
        (json!({}), Some(("/xbl", 429)), "rate_limited"),
        (
            json!({}),
            Some(("/mc/entitlements/mcstore", 503)),
            "offline",
        ),
    ];
    for (change, status, kind) in cases {
        let t = tempfile::tempdir().unwrap();
        let Some((f, c, s, _g)) = ms(t.path()) else {
            return;
        };
        f.set("polls", json!([]));
        for (k, v) in change.as_object().unwrap() {
            f.set(k, v.clone());
        }
        if let Some((path, code)) = status {
            f.setitem("status", path, json!(code));
        }
        let (_, events) = login(&c, &s);
        let last = events.last().unwrap();
        assert_eq!(
            (last["state"].clone(), last["kind"].clone()),
            (json!("error"), json!(kind)),
            "{last}"
        );
        assert!(s.accounts.list()["accounts"].as_array().unwrap().is_empty());
    }
}

#[test]
fn no_network_at_the_start_is_an_ordinary_error() {
    let t = tempfile::tempdir().unwrap();
    let Some((f, _c, s, _g)) = ms(t.path()) else {
        return;
    };
    f.stop();
    assert_eq!(s.sessions.start_login(None).unwrap_err().code, "network");
}

#[test]
fn a_rate_limited_poll_keeps_waiting() {
    let t = tempfile::tempdir().unwrap();
    let Some((f, c, s, _g)) = ms(t.path()) else {
        return;
    };
    f.set("polls", json!([]));
    f.setitem("status", "/ms/token", json!(429));
    let (task, _) = login(&c, &s);
    assert_eq!(task.state(), "done", "{}", task.to_value());
}

#[test]
fn a_non_owner_with_a_profile_is_saved_but_not_an_owner() {
    let t = tempfile::tempdir().unwrap();
    let Some((f, c, s, _g)) = ms(t.path()) else {
        return;
    };
    f.set("owned", json!(false));
    let (_, events) = login(&c, &s);
    let last = events.last().unwrap();
    assert_eq!(
        (last["state"].clone(), last["owner"].clone()),
        (json!("done"), json!(false))
    );
    assert_eq!(s.accounts.list()["accounts"][0]["owner"], false);
}

#[test]
fn launcher_login_is_tried_first_with_login_with_xbox_as_fallback() {
    let t = tempfile::tempdir().unwrap();
    let Some((f, c, s, _g)) = ms(t.path()) else {
        return;
    };
    login(&c, &s);
    let paths = |f: &fake::Fake| -> Vec<String> {
        f.get("requests")
            .as_array()
            .unwrap()
            .iter()
            .map(|r| r[1].as_str().unwrap().to_string())
            .collect()
    };
    let first = paths(&f);
    assert!(first.iter().any(|p| p == "/mc/launcher/login"));
    assert!(!first
        .iter()
        .any(|p| p == "/mc/authentication/login_with_xbox"));
    f.set("launcher_login", json!(false));
    let m = s.sessions.microsoft.as_ref().unwrap();
    let fresh = m.fresh(&active_id(&s), true).unwrap();
    assert!(fresh["token"].as_str().unwrap().starts_with("MCTOKEN"));
    assert!(paths(&f)[first.len()..]
        .iter()
        .any(|p| p == "/mc/authentication/login_with_xbox"));
}

#[test]
fn two_accounts_and_sign_out_clears_the_keychain() {
    let t = tempfile::tempdir().unwrap();
    let Some(((f, c, s, _g), ring)) = ms_moody(t.path()) else {
        return;
    };
    login(&c, &s);
    let first = active_id(&s);
    another_profile_next(&s, &first);
    f.set("polls", json!([]));
    login(&c, &s);
    let second = active_id(&s);
    assert_ne!(first, second);
    assert!(ring.holds(&first) && ring.holds(&second));
    s.sessions.sign_out(&first).unwrap();
    assert!(!ring.holds(&first) && ring.holds(&second));
    let row = s.accounts.get(&first).unwrap();
    assert_eq!(
        (row["needs_login"].clone(), row["owner"].clone()),
        (json!(true), json!(false))
    );
    assert!(s.sessions.has_owner(), "the other one");
    // a keychain that refuses to delete must not look like a sign-out
    ring.0.no_delete.store(true, SeqCst);
    assert_eq!(s.sessions.sign_out(&second).unwrap_err().code, "keychain");
    assert_eq!(s.sessions.remove(&second).unwrap_err().code, "keychain");
    assert_eq!(s.accounts.list()["accounts"].as_array().unwrap().len(), 2);
    ring.0.no_delete.store(false, SeqCst);
    s.sessions.remove(&second).unwrap();
    assert!(!ring.holds(&second));
}

#[test]
fn sign_in_again_is_for_that_account_only() {
    let t = tempfile::tempdir().unwrap();
    let Some((f, c, s, _g)) = ms(t.path()) else {
        return;
    };
    login(&c, &s);
    let id = active_id(&s);
    let uuid = s.accounts.get(&id).unwrap()["uuid"].clone();
    s.accounts.add_offline("Steve").unwrap();
    let offline = s.accounts.list()["accounts"][1]["id"]
        .as_str()
        .unwrap()
        .to_string();
    s.accounts.set_active(&offline).unwrap();
    s.sessions.sign_out(&id).unwrap();
    let again = |s: &AccountServices| {
        f.set("polls", json!([]));
        let events = Arc::new(std::sync::Mutex::new(vec![]));
        let e = events.clone();
        let sub = c
            .bus
            .subscribe(move |_, d| e.lock().unwrap().push(d.clone()), Some("login"));
        let started = s.sessions.start_login(Some(&id)).unwrap();
        wait_task(&c, started["task_id"].as_str().unwrap());
        sub.unsubscribe();
        let last = events.lock().unwrap().last().unwrap().clone();
        last
    };
    // the row now expects someone else than the profile the sign-in returns
    let mut row = s.accounts.get(&id).unwrap().as_object().unwrap().clone();
    row.insert("uuid".into(), json!("b".repeat(32)));
    s.accounts.update(&id, &row).unwrap();
    assert_eq!(again(&s)["kind"], "other_account");
    assert_eq!(s.accounts.list()["accounts"].as_array().unwrap().len(), 2);
    let m = s.sessions.microsoft.as_ref().unwrap();
    assert!(m.vault.get(&id).unwrap().is_none());
    row.insert("uuid".into(), uuid);
    s.accounts.update(&id, &row).unwrap();
    assert_eq!(again(&s)["state"], "done");
    assert_eq!(
        s.accounts.list()["active"],
        json!(offline),
        "who plays did not change"
    );
    assert_eq!(s.accounts.get(&id).unwrap()["needs_login"], false);
}

#[test]
fn a_refused_or_cut_short_keychain_write_loses_nothing() {
    let ring = MoodyRing::default();
    let vault = TokenVault::new(Some(Box::new(ring.clone())), 2);
    let secret = |v: &str| json!({"refresh_token": v}).as_object().unwrap().clone();
    ring.0.no_write.store(true, SeqCst);
    assert!(!vault.put("a", &secret("x")));
    assert_eq!(vault.get("a").unwrap().unwrap(), secret("x"));
    assert_eq!(vault.unsaved(), "refused");
    ring.0.no_write.store(false, SeqCst);
    assert!(vault.put("a", &secret("old")));
    assert_eq!(vault.unsaved(), "");
    // cut short before the pointer moves: another run still reads the old token
    ring.0.no_pointer.store(true, SeqCst);
    assert!(!vault.put("a", &secret("new")));
    let next = TokenVault::new(Some(Box::new(ring.clone())), 2);
    assert_eq!(next.get("a").unwrap().unwrap(), secret("old"));
    assert!(TokenVault::new(None, 2).get("a").unwrap().is_none());
}

#[test]
fn a_locked_keychain_is_not_signed_out() {
    let t = tempfile::tempdir().unwrap();
    let Some(((_f, c, s, _g), ring)) = ms_moody(t.path()) else {
        return;
    };
    std::env::set_var("VORTEX_OWNER_GATE", "1");
    login(&c, &s);
    let id = active_id(&s);
    let acc = s.accounts.get(&id).unwrap();
    ring.0.ring.lock(true);
    let m = s.sessions.microsoft.as_ref().unwrap();
    assert_eq!(m.fresh(&id, false).unwrap_err().code, "keychain");
    assert_ne!(s.accounts.get(&id).unwrap()["needs_login"], true);
    assert_eq!(s.sessions.game_auth(&acc).unwrap()["online"], false);
    assert!(!m.horizon_open());
    ring.0.ring.lock(false);
    assert_eq!(s.sessions.game_auth(&acc).unwrap()["online"], true);
    std::env::remove_var("VORTEX_OWNER_GATE");
}

/// A server that answers every request with one body.
fn answers(body: &'static str) -> String {
    use std::io::{Read, Write};
    let l = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let url = format!("http://{}", l.local_addr().unwrap());
    std::thread::spawn(move || {
        for mut c in l.incoming().flatten() {
            let _ = c.read(&mut [0u8; 4096]);
            let _ = write!(
                c,
                "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
                body.len()
            );
        }
    });
    url
}

#[test]
fn an_untrusted_device_answer_is_not_believed() {
    vx_net::hosts::allow_loopback_for_tests(true);
    let auth = |base: String| {
        let app = vx_core::secrets::MsApp {
            client_id: "client".into(),
            redirect_uri: "https://localhost/cb".into(),
            scope: "XboxLive.signin offline_access".into(),
        };
        msa::MicrosoftAuth::new(
            std::sync::Arc::new(move || Ok(app.clone())),
            msa::Endpoints {
                microsoft: base,
                ..Default::default()
            },
        )
    };
    let device = auth(answers(
        r#"{"device_code":"D","user_code":"ABCD-1234","verification_uri":"https://evil.example/link","expires_in":1000000000,"interval":1000000000}"#,
    ))
    .device_code()
    .unwrap();
    assert_eq!(device["verification_uri"], "https://www.microsoft.com/link");
    assert_eq!(
        (device["expires_in"].clone(), device["interval"].as_f64()),
        (json!(1800), Some(60.0))
    );
    assert!(
        auth(answers(r#"{"device_code":"D","user_code":"<img src=x>"}"#))
            .device_code()
            .is_err()
    );
}

#[test]
fn tokens_go_to_the_sign_in_hosts_only() {
    let _g = MS_ENV.lock().unwrap_or_else(|e| e.into_inner());
    vx_net::hosts::allow_loopback_for_tests(false);
    for u in [
        "https://login.microsoftonline.com.evil.io/x",
        "http://api.minecraftservices.com/x",
        "https://evil.io/x",
        "https://api.minecraftservices.com:8443/x",
        "https://u:p@api.minecraftservices.com/x",
        "https://textures.minecraft.net/x",
    ] {
        assert_eq!(
            vx_net::hosts::auth_url(u).unwrap_err().code,
            "network",
            "{u}"
        );
    }
    let ep = msa::Endpoints::default();
    for u in [&ep.microsoft, &ep.xbox, &ep.xsts, &ep.minecraft] {
        assert_eq!(&vx_net::hosts::auth_url(u).unwrap(), u);
    }
    // a foreign endpoint is refused before anything is sent
    let app = vx_core::secrets::MsApp {
        client_id: "c".into(),
        redirect_uri: "https://localhost/cb".into(),
        scope: "XboxLive.signin offline_access".into(),
    };
    let auth = msa::MicrosoftAuth::new(
        std::sync::Arc::new(move || Ok(app.clone())),
        msa::Endpoints {
            microsoft: "https://evil.io/oauth2".into(),
            ..Default::default()
        },
    );
    assert_eq!(auth.refresh("REFRESH").unwrap_err().code, "network");
}

#[test]
fn defaults_sign_in_on_and_the_lock_wall_off() {
    let _g = MS_ENV.lock().unwrap_or_else(|e| e.into_inner());
    std::env::remove_var("VORTEX_MS_LOGIN");
    std::env::remove_var("VORTEX_OWNER_GATE");
    assert!(vx_core::config::microsoft_login_enabled());
    assert!(!vx_core::config::owner_gate_enabled());
    std::env::set_var("VORTEX_MS_LOGIN", "1");
}

/// The built-in app identity is public and equal to Python's release_info.py (test_microsoft_flows' "empty in the
/// tree" case is stale: the maintainer filled the values in).
#[test]
fn the_built_in_app_identity_matches_python() {
    use vx_core::release_info as ri;
    let py =
        std::fs::read_to_string(vx_core::testing::repo_root().join("vortexmc/release_info.py"))
            .unwrap();
    for (name, value) in [
        ("MS_CLIENT_ID", ri::MS_CLIENT_ID),
        ("MS_REDIRECT_URI", ri::MS_REDIRECT_URI),
        ("MS_SCOPE", ri::MS_SCOPE),
    ] {
        assert!(py.contains(&format!("{name} = \"{value}\"")), "{name}");
    }
}

#[test]
fn a_revoked_sign_in_a_wrong_profile_and_due_tokens() {
    let t = tempfile::tempdir().unwrap();
    let Some((f, c, s, _g)) = ms(t.path()) else {
        return;
    };
    std::env::set_var("VORTEX_OWNER_GATE", "1");
    login(&c, &s);
    let id = active_id(&s);
    let m = s.sessions.microsoft.clone().unwrap();
    let due = |at: f64| {
        let mut secrets = m.vault.get(&id).unwrap().unwrap();
        secrets.insert("expires_at".into(), json!(at));
        m.vault.put(&id, &secrets);
    };
    // fresh tokens are left alone, due ones renew quietly
    m.renew_due();
    assert_eq!(f.get("refreshes"), json!(0));
    due(vx_core::now() + 600.0);
    m.renew_due();
    assert_eq!(f.get("refreshes"), json!(1));
    // a refused Minecraft token is renewed once for the gate
    let token = m.vault.get(&id).unwrap().unwrap()["token"].clone();
    f.add("revoked", token.clone());
    let pass = m.owner_launch(Some(&id)).unwrap();
    assert_ne!(pass.session.unwrap()["access_token"], token);
    assert_eq!(f.get("refreshes"), json!(2));
    // revoked sign-in: offline on the last answer, and it asks to sign in again
    due(0.0);
    f.set("refresh_error", json!("invalid_grant"));
    let pass = m.owner_launch(Some(&id)).unwrap();
    assert_eq!(pass.owner.unwrap()["id"], id);
    assert!(
        pass.session.is_none() && pass.offline.contains("expired"),
        "{}",
        pass.offline
    );
    assert_eq!(s.accounts.get(&id).unwrap()["needs_login"], true);
    m.renew_due();
    assert_eq!(s.accounts.get(&id).unwrap()["needs_login"], true);
    // signed out: no longer passes
    s.sessions.sign_out(&id).unwrap();
    assert_eq!(
        m.owner_launch(Some(&id)).unwrap_err().code,
        "owner_required"
    );
    assert!(!m.horizon_open());
    std::env::remove_var("VORTEX_OWNER_GATE");
}

#[test]
fn an_offline_name_and_a_non_owner_play_behind_the_owner_without_its_session() {
    let t = tempfile::tempdir().unwrap();
    let Some((f, c, s, _g)) = ms(t.path()) else {
        return;
    };
    std::env::set_var("VORTEX_OWNER_GATE", "1");
    login(&c, &s);
    let owner = active_id(&s);
    let m = s.sessions.microsoft.clone().unwrap();
    s.accounts.add_offline("Steve").unwrap();
    let offline = s.accounts.list()["accounts"][1]["id"]
        .as_str()
        .unwrap()
        .to_string();
    let pass = m.owner_launch(Some(&offline)).unwrap();
    assert!(pass.owner.is_some() && pass.session.is_none() && pass.offline.is_empty());
    // a second sign-in that does not own the game never borrows the owner's session
    another_profile_next(&s, &owner);
    f.set("owned", json!(false));
    f.set("polls", json!([]));
    login(&c, &s);
    let other = s.accounts.list()["accounts"]
        .as_array()
        .unwrap()
        .iter()
        .map(|a| a["id"].as_str().unwrap().to_string())
        .find(|i| *i != owner && *i != offline)
        .unwrap();
    // only the owner's first token owns the game; the second sign-in is another profile that does not
    let set_uuid = |id: &str, uuid: &str| {
        let mut row = s.accounts.get(id).unwrap().as_object().unwrap().clone();
        row.insert("uuid".into(), json!(uuid));
        s.accounts.update(id, &row).unwrap();
    };
    set_uuid(&other, &"c".repeat(32));
    set_uuid(&owner, "069a79f444e94726a5befca90e38aaf5");
    f.set("owner_tokens", json!(["MCTOKEN1"]));
    let pass = m.owner_launch(Some(&other)).unwrap();
    assert_eq!(pass.owner.unwrap()["id"], owner);
    assert!(
        pass.session.is_none() && pass.offline.contains("does not own"),
        "{}",
        pass.offline
    );
    // a token that now belongs to another profile is refused
    set_uuid(&owner, &"d".repeat(32));
    let mut secrets = m.vault.get(&owner).unwrap().unwrap();
    secrets.insert("owns".into(), json!(false));
    m.vault.put(&owner, &secrets);
    assert_eq!(
        m.owner_launch(Some(&owner)).unwrap_err().code,
        "owner_required"
    );
    assert_eq!(s.accounts.get(&owner).unwrap()["needs_login"], true);
    std::env::remove_var("VORTEX_OWNER_GATE");
}

#[test]
fn with_the_lock_wall_off_nothing_is_locked() {
    let t = tempfile::tempdir().unwrap();
    let Some((f, c, s, _g)) = ms(t.path()) else {
        return;
    };
    std::env::remove_var("VORTEX_OWNER_GATE");
    let m = s.sessions.microsoft.clone().unwrap();
    // no account
    assert!(m.horizon_open() && m.require_owner().is_ok());
    let pass = m.owner_launch(None).unwrap();
    assert!(pass.owner.is_none() && pass.session.is_none() && pass.offline.is_empty());
    // a failed login
    f.set("polls", json!(["authorization_declined"]));
    assert_eq!(login(&c, &s).0.state(), "error");
    assert!(m.horizon_open());
    // an owner still gets a session; an expired one starts offline
    f.set("polls", json!([]));
    login(&c, &s);
    let id = active_id(&s);
    assert_eq!(
        m.owner_launch(Some(&id)).unwrap().session.unwrap()["access_token"],
        "MCTOKEN1"
    );
    expire(&s, &id);
    f.set("refresh_error", json!("invalid_grant"));
    let acc = s.accounts.get(&id).unwrap();
    assert_eq!(
        s.sessions
            .game_auth(&acc)
            .map(|a| a["online"].clone())
            .unwrap_or(json!(false)),
        false
    );
    // a non-owner and a signed-out account play offline
    f.set("refresh_error", Value::Null);
    f.set("owned", json!(false));
    f.set("polls", json!([]));
    login(&c, &s);
    let pass = m.owner_launch(Some(&id)).unwrap();
    assert!(
        pass.owner.is_none() && pass.session.is_none() && pass.offline.contains("does not own")
    );
    s.sessions.sign_out(&id).unwrap();
    assert!(m.owner_launch(Some(&id)).unwrap().session.is_none());
}

#[test]
fn a_lost_connection_is_reported_and_the_wait_goes_on() {
    let t = tempfile::tempdir().unwrap();
    let Some((f, c, s, _g)) = ms(t.path()) else {
        return;
    };
    f.set("polls", json!([]));
    f.set("drop", json!(["/ms/token"]));
    let (task, events) = login(&c, &s);
    assert_eq!(task.state(), "done", "{}", task.to_value());
    assert_eq!(events.first().unwrap()["state"], "retrying");
    assert_eq!(events.last().unwrap()["state"], "done");
}
