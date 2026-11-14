//! Port of the skin-copy and routing tests of test_elyby_launch.py (against tests/fakeely.py).
mod fake;
use serde_json::{json, Value};
use std::sync::{
    atomic::{AtomicUsize, Ordering},
    Arc,
};
use vx_game::accounts::ely_skins::{ElySkins, MANAGED};
use vx_game::accounts::skins::{LocalSkins, SkinRouter};
use vx_game::accounts::store::Accounts;

struct Rig {
    f: fake::Fake,
    sk: Arc<ElySkins>,
    accounts: Arc<Accounts>,
    id: String,
    published: Arc<AtomicUsize>,
    d: tempfile::TempDir,
}

fn rig() -> Option<Rig> {
    let f = fake::Fake::start("ely")?;
    let d = tempfile::tempdir().unwrap();
    let accounts = Arc::new(Accounts::new(d.path().join("accounts.json")));
    let a = accounts
        .save_signed_in(
            "elyby",
            json!({"name": "ElySteve", "uuid": "e".repeat(32)})
                .as_object()
                .unwrap(),
            false,
        )
        .unwrap();
    let published = Arc::new(AtomicUsize::new(0));
    let p2 = published.clone();
    let mut sk = ElySkins::new(
        d.path().join("skins_ely"),
        accounts.clone(),
        Arc::new(move || {
            p2.fetch_add(1, Ordering::SeqCst);
        }),
    );
    sk.skin_system = f.base();
    Some(Rig {
        id: a["id"].as_str().unwrap().to_string(),
        f,
        sk: Arc::new(sk),
        accounts,
        published,
        d,
    })
}

#[test]
fn refresh_keeps_a_checked_copy_and_the_arm_style() {
    let Some(r) = rig() else { return };
    r.f.setitem("skin", "model", json!("slim"));
    let png = r.sk.refresh(&r.id).unwrap().unwrap();
    assert_eq!(&png[..8], b"\x89PNG\r\n\x1a\n");
    let a = r.accounts.get(&r.id).unwrap();
    assert!(a["skin_url"].as_str().unwrap().starts_with("ely:") && a["variant"] == "slim");
    assert!(r.published.load(Ordering::SeqCst) > 0);
    assert_eq!(r.f.get("texture_name"), "ElySteve");
    assert_eq!(r.sk.head(&r.id).unwrap()["variant"], "slim");
    let p = r.sk.profile(&r.id).unwrap();
    assert_eq!(p["managed"], "elyby");
    assert_eq!(p["stale"], false);
}

#[test]
fn no_skin_means_the_default_skin() {
    let Some(r) = rig() else { return };
    r.sk.refresh(&r.id).unwrap();
    r.f.set("skin", Value::Null);
    assert!(r.sk.refresh(&r.id).unwrap().is_none());
    assert!(r.accounts.get(&r.id).unwrap()["skin_url"].is_null());
    assert!(r.sk.head(&r.id).unwrap().is_null());
}

#[test]
fn a_swapped_copy_is_not_trusted_and_stale_means_missing_or_old() {
    let Some(r) = rig() else { return };
    assert!(r.sk.is_stale(&r.id));
    r.sk.refresh(&r.id).unwrap();
    assert!(!r.sk.is_stale(&r.id));
    assert!(r.sk.path_for(&r.id).unwrap().is_some());
    std::fs::write(
        r.d.path().join("skins_ely").join(format!("{}.png", r.id)),
        b"not a png",
    )
    .unwrap();
    assert!(r.sk.path_for(&r.id).unwrap().is_none());
}

#[test]
fn routing_and_look_and_the_skin_is_changed_on_ely_by_not_here() {
    let Some(r) = rig() else { return };
    let local = Arc::new(LocalSkins {
        folder: r.d.path().join("skins_local"),
        accounts: r.accounts.clone(),
        publish: Arc::new(|| {}),
    });
    let router = SkinRouter {
        accounts: r.accounts.clone(),
        local,
        remote: None,
        ely: Some(r.sk.clone()),
    };
    assert_eq!(router.profile(&r.id).unwrap()["managed"], "elyby");
    for e in [
        router.upload(&r.id, "", "classic").unwrap_err(),
        router.set_variant(&r.id, "slim").unwrap_err(),
        router.reset(&r.id).unwrap_err(),
        router.set_cape(&r.id, None).unwrap_err(),
    ] {
        assert_eq!(e.message, MANAGED);
    }
    let acc = r.accounts.get(&r.id).unwrap();
    assert!(
        router
            .look_with(&acc, false)
            .as_object()
            .is_some_and(|m| m.is_empty())
            || router.look_with(&acc, false)["skin"].is_string()
    );
    r.sk.forget(&r.id);
    let first = router.look_with(&acc, true); // missing: asks Ely.by
    assert!(std::path::Path::new(first["skin"].as_str().unwrap()).is_file());
    router.forget(&r.id);
    assert_eq!(router.look_with(&acc, false), json!({}));
    assert_eq!(
        router.look_with(&json!({"id": "x", "type": "microsoft"}), false),
        json!({})
    );
}
