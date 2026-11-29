//! tests/test_local_skins.py and the file-level cases of tests/test_accounts_instances.py.

use base64::Engine;
use serde_json::{json, Value};
use std::sync::atomic::{AtomicUsize, Ordering::SeqCst};
use std::sync::Arc;
use vx_game::accounts::skins::{check_png_skin, LocalSkins, SkinRouter};
use vx_game::accounts::store::{offline_uuid, Accounts};
use vx_game::instances::{CreateSpec, Instances};
use vx_game::launch::command::split_args;

fn png(w: u32, h: u32) -> Vec<u8> {
    let mut b = b"\x89PNG\r\n\x1a\n\x00\x00\x00\rIHDR".to_vec();
    b.extend_from_slice(&w.to_be_bytes());
    b.extend_from_slice(&h.to_be_bytes());
    b.extend_from_slice(b"rest-of-a-tiny-png-file");
    b
}

fn b64(b: &[u8]) -> String {
    base64::engine::general_purpose::STANDARD.encode(b)
}

struct Env {
    t: tempfile::TempDir,
    accounts: Arc<Accounts>,
    local: Arc<LocalSkins>,
    offline: String,
    microsoft: String,
    published: Arc<AtomicUsize>,
}

fn env() -> Env {
    let t = tempfile::tempdir().unwrap();
    let accounts = Arc::new(Accounts::new(t.path().join("accounts.json")));
    let offline = accounts.add_offline("Steve_Test").unwrap()["accounts"][0]["id"]
        .as_str()
        .unwrap()
        .to_string();
    let row = accounts
        .save_signed_in(
            "microsoft",
            json!({"uuid": "u".repeat(32), "name": "Online"})
                .as_object()
                .unwrap(),
            false,
        )
        .unwrap();
    let published = Arc::new(AtomicUsize::new(0));
    let p = published.clone();
    let local = Arc::new(LocalSkins {
        folder: t.path().join("skins_local"),
        accounts: accounts.clone(),
        publish: Arc::new(move || {
            p.fetch_add(1, SeqCst);
        }),
    });
    Env {
        microsoft: row["id"].as_str().unwrap().into(),
        t,
        accounts,
        local,
        offline,
        published,
    }
}

impl Env {
    fn pictures(&self) -> usize {
        std::fs::read_dir(self.t.path().join("skins_local"))
            .map(|d| {
                d.flatten()
                    .filter(|e| e.path().extension().is_some_and(|x| x == "png"))
                    .count()
            })
            .unwrap_or(0)
    }
    fn url(&self) -> Value {
        self.accounts.get(&self.offline).unwrap()["skin_url"].clone()
    }
}

#[test]
fn skin_pictures_are_checked() {
    assert!(
        check_png_skin(&b64(&png(64, 64))).is_ok() && check_png_skin(&b64(&png(64, 32))).is_ok()
    );
    let mut huge = png(64, 64);
    huge.resize(300 * 1024, 0);
    let mut gif = b"GIF89a".to_vec();
    gif.resize(46, 0);
    for (bad, said) in [
        (b64(&png(128, 128)), "64x64"),
        (b64(&gif), "PNG"),
        ("not base64!!".into(), "read"),
        (b64(&huge), "too large"),
    ] {
        let e = check_png_skin(&bad).unwrap_err();
        assert!(
            e.code == "validation" && e.message.contains(said),
            "{said}: {}",
            e.message
        );
    }
}

#[test]
fn upload_view_variant_reset() {
    let e = env();
    let (local, id) = (&e.local, e.offline.as_str());
    assert!(local.profile(id).unwrap()["skin"].is_null() && local.head(id).unwrap().is_null());
    let p = local.upload(id, &b64(&png(64, 64)), "slim").unwrap();
    assert!(p["skin"].is_string());
    assert_eq!(
        (&p["variant"], &p["local"], &p["capes"]),
        (&json!("slim"), &json!(true), &json!([]))
    );
    let first = e.url();
    assert!(first.as_str().unwrap().starts_with("local:") && e.published.load(SeqCst) > 0);
    local.upload(id, &b64(&png(64, 32)), "classic").unwrap();
    assert_ne!(e.url(), first, "a new picture busts every cached face");
    assert_eq!(local.set_variant(id, "slim").unwrap()["variant"], "slim");
    assert_eq!(
        local.set_variant(id, "wide").unwrap_err().code,
        "validation"
    );
    assert!(local.reset(id).unwrap()["skin"].is_null());
    assert!(!vx_core::bridge::truthy(&e.url()));
    assert_eq!(e.pictures(), 0);
    assert_eq!(
        local.set_variant(id, "slim").unwrap_err().code,
        "validation",
        "nothing to restyle"
    );
}

#[test]
fn the_router_sends_by_account_type_and_forgets() {
    let e = env();
    let router = SkinRouter {
        accounts: e.accounts.clone(),
        local: e.local.clone(),
        remote: None,
        ely: None,
    };
    assert_eq!(router.profile(&e.offline).unwrap()["local"], true);
    // a Microsoft profile goes to the Microsoft side (absent here), never to the local store
    assert_eq!(
        router.profile(&e.microsoft).unwrap_err().code,
        "not_configured"
    );
    let up = b64(&png(64, 64));
    assert_eq!(
        e.local
            .upload(&e.microsoft, &up, "classic")
            .unwrap_err()
            .code,
        "validation"
    );
    assert_eq!(
        router.set_cape(&e.offline, Some("x")).unwrap_err().code,
        "validation"
    );
    assert_eq!(router.profile("gone").unwrap_err().code, "not_found");
    router.upload(&e.offline, &up, "classic").unwrap();
    router.forget(&e.offline);
    assert!(e.local.profile(&e.offline).unwrap()["skin"].is_null());
}

#[test]
fn an_offline_cape_is_stored_checked_shown_and_removed_with_the_profile() {
    let e = env();
    let (local, id) = (&e.local, e.offline.as_str());
    let router = SkinRouter {
        accounts: e.accounts.clone(),
        local: e.local.clone(),
        remote: None,
        ely: None,
    };
    let look = || router.look(&e.accounts.get(id).unwrap());
    assert!(local.cape_path(id).unwrap().is_none());
    assert_eq!(look(), json!({}));
    let mut gif = b"GIF89a".to_vec();
    gif.resize(46, 0);
    for bad in [png(64, 64), png(63, 32), gif] {
        assert_eq!(
            local
                .set_cape_png(id, Some("x"), Some(&bad))
                .unwrap_err()
                .code,
            "validation"
        );
    }
    local
        .set_cape_png(id, Some("mojang"), Some(&png(64, 32)))
        .unwrap();
    assert_eq!(e.accounts.get(id).unwrap()["cape"], "mojang");
    assert_eq!(local.profile(id).unwrap()["cape_id"], "mojang");
    assert!(e.published.load(SeqCst) > 0);
    // a cape alone is a look: no skin, still handed to the game
    assert_eq!(look()["skin"], "");
    let file =
        e.t.path()
            .join("skins_local")
            .join(format!("{id}.cape.png"));
    assert_eq!(look()["cape"], file.to_string_lossy().as_ref());
    local.upload(id, &b64(&png(64, 64)), "slim").unwrap();
    assert_eq!(look()["model"], "slim");
    assert!(look()["cape"].is_string());
    assert!(local
        .set_cape_png(&e.microsoft, Some("mojang"), Some(&png(64, 32)))
        .is_err());
    local.set_cape_png(id, None, None).unwrap();
    assert!(
        local.cape_path(id).unwrap().is_none() && e.accounts.get(id).unwrap()["cape"].is_null()
    );
    local
        .set_cape_png(id, Some("mojang"), Some(&png(128, 64)))
        .unwrap();
    local.forget(id);
    assert_eq!(e.pictures(), 0);
}

#[test]
fn offline_uuid_matches_the_game_and_the_account_list_flow() {
    assert_eq!(offline_uuid("Steve"), "5627dd98e6be3c21b8a8e92344183641");
    let t = tempfile::tempdir().unwrap();
    let a = Accounts::new(t.path().join("accounts.json"));
    assert!(a.active().is_none());
    let first = a.add_offline("Steve").unwrap()["accounts"][0]["id"].clone();
    let second = a.add_offline("Alex_1").unwrap()["accounts"][1]["id"].clone();
    assert_eq!(a.active().unwrap()["id"], first);
    a.set_active(second.as_str().unwrap()).unwrap();
    a.remove(second.as_str().unwrap()).unwrap();
    assert_eq!(a.active().unwrap()["id"], first);
    for bad in ["ab", "has space", &"x".repeat(17), "Steve", "steve"] {
        assert_eq!(a.add_offline(bad).unwrap_err().code, "validation", "{bad}");
    }
    assert_eq!(a.set_active("nope").unwrap_err().code, "not_found");
    std::fs::write(t.path().join("accounts.json"), "{oops").unwrap();
    let _ = std::fs::remove_file(t.path().join("accounts.json.bak"));
    assert_eq!(a.list()["accounts"], json!([]));
}

fn make(i: &Instances, name: &str) -> Value {
    i.create(CreateSpec {
        name: &json!(name),
        mc_version: "1.20.1",
        memory_mb: &json!(4096),
        kind: "vanilla",
        loader: "",
        loader_version: "",
        channel: "nightly",
        fast: false,
    })
    .unwrap()
}

#[test]
fn instance_lifecycle_update_checks_ids_and_unreadable_folders() {
    let t = tempfile::tempdir().unwrap();
    let s = Instances::new(t.path().join("x"));
    let id = make(&s, "Survival: Ünï")["id"]
        .as_str()
        .unwrap()
        .to_string();
    assert!(id.starts_with("survival"), "{id}");
    assert!(s.game_dir(&id).unwrap().is_dir());
    let patch = |v: Value| s.update(&id, v.as_object().unwrap());
    patch(json!({"memory_mb": 2048, "width": 1280, "height": 720, "jvm_args": "-Da=1 -Db='x y'"}))
        .unwrap();
    s.record_play(&id, 90.0);
    let got = s.get(&id).unwrap();
    assert_eq!(
        (&got["playtime_s"], &got["memory_mb"]),
        (&json!(90), &json!(2048))
    );
    assert!(vx_core::bridge::truthy(&got["last_played"]));
    for bad in [
        json!({"memory_mb": 1}),
        json!({"memory_mb": "x"}),
        json!({"name": " "}),
        json!({"width": 5}),
        json!({"jvm_args": "unclosed 'quote"}),
        json!({"evil": 1}),
    ] {
        assert_eq!(patch(bad.clone()).unwrap_err().code, "validation", "{bad}");
    }
    for bad in ["../x", "A/b", ""] {
        assert_eq!(s.get(bad).unwrap_err().code, "validation", "{bad:?}");
    }
    std::fs::create_dir(t.path().join("x/broken-1")).unwrap();
    let (found, broken) = s.list();
    assert_eq!(found.len(), 1);
    assert_eq!(broken, ["broken-1"]);
    s.delete(&id).unwrap();
    assert_eq!(s.get(&id).unwrap_err().code, "not_found");
    assert_eq!(
        split_args("-Da=1  -Db='x y'").unwrap(),
        ["-Da=1", "-Db=x y"]
    );
}
