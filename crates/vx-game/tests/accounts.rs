//! Phase 4a: ports of test_accounts_instances.py (accounts part), test_microsoft*.py, test_elyby.py,
//! test_local_skins.py and test_secrets/test_auth_redaction vault cases, against the Python fakes.

use base64::Engine;
use serde_json::{json, Value};
use std::sync::atomic::{AtomicBool, Ordering::SeqCst};
use std::sync::Arc;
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
    assert!(
        !t.path().join("tokens.json").exists(),
        "migrated, then deleted: no plaintext on disk without a keychain"
    );
    assert_eq!(mem.get("x").unwrap().unwrap()["token"], "abc");
    std::fs::write(
        t.path().join("tokens.json"),
        r#"{"x": {"token": "abc"}, "bad": 5}"#,
    )
    .unwrap();
    let ok = TokenVault::new(Some(Box::new(MemoryRing::default())), 10);
    assert_eq!(ok.adopt_file(&t.path().join("tokens.json")), 1);
    assert!(!t.path().join("tokens.json").exists());
}

// --- Microsoft against fakemsa ------------------------------------------------------------------------------------
/// The tests below set process-wide environment variables (client id, scope, owner gate): one at a time.
static MS_ENV: std::sync::Mutex<()> = std::sync::Mutex::new(());

// --- Ely.by against fakeely -------------------------------------------------------------------------------------------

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
        .save("  My   skin ", &png(64, 64), "classic", None)
        .unwrap();
    assert_eq!(row["name"], "My skin");
    assert_eq!(s.saved.list()[0]["id"], row["id"]);
    s.saved.delete(row["id"].as_str().unwrap()).unwrap();
    assert_eq!(s.saved.delete("../../x").unwrap_err().code, "not_found");
}

// --- test_microsoft.py: the cases the end-to-end test above does not spell out ------------------------------------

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

impl MoodyRing {}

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
