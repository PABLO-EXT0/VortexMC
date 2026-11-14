//! Port of the catalog tests of test_skin_catalog.py: laby.net and Critical on the Python fake server.
#[path = "../../vx-net/tests/fake/mod.rs"]
mod netfake;
use base64::Engine;
use serde_json::{json, Value};
use std::sync::Arc;
use vx_game::accounts::skin_catalog::{SkinCatalog, REPO};
use vx_net::apicache::ApiCache;

fn png(w: u32, h: u32) -> Vec<u8> {
    let crc = |kind: &[u8], body: &[u8]| -> u32 {
        let mut c = 0xFFFF_FFFFu32;
        for b in kind.iter().chain(body) {
            c ^= *b as u32;
            for _ in 0..8 {
                c = if c & 1 == 1 {
                    (c >> 1) ^ 0xEDB8_8320
                } else {
                    c >> 1
                }
            }
        }
        !c
    };
    let chunk = |kind: &[u8], body: &[u8]| {
        [
            &(body.len() as u32).to_be_bytes()[..],
            kind,
            body,
            &crc(kind, body).to_be_bytes(),
        ]
        .concat()
    };
    let mut ihdr = vec![];
    ihdr.extend(w.to_be_bytes());
    ihdr.extend(h.to_be_bytes());
    ihdr.extend([8, 6, 0, 0, 0]);
    let raw: Vec<u8> = (0..h)
        .flat_map(|_| std::iter::once(0u8).chain([0x7f, 0x20, 0x20, 0xff].repeat(w as usize)))
        .collect();
    use std::io::Write;
    let mut z = flate2::write::ZlibEncoder::new(vec![], flate2::Compression::default());
    z.write_all(&raw).unwrap();
    [
        b"\x89PNG\r\n\x1a\n".to_vec(),
        chunk(b"IHDR", &ihdr),
        chunk(b"IDAT", &z.finish().unwrap()),
        chunk(b"IEND", b""),
    ]
    .concat()
}

fn h(c: char) -> String {
    c.to_string().repeat(32)
}

struct Rig {
    cat: SkinCatalog,
    s: netfake::FakeServer,
    db: std::path::PathBuf,
    _d: tempfile::TempDir,
}

fn rig() -> Option<Rig> {
    let s = netfake::FakeServer::start()?;
    let d = tempfile::tempdir().unwrap();
    let results = json!([{"image_hash": h('a'), "tags": "red hoodie red", "use_count": 90, "slim": false}, {"image_hash": h('b'), "tags": "blue cat", "use_count": 5, "slim": true},
        {"image_hash": "zz", "tags": "bad hash", "use_count": 1}]);
    s.file(
        "/laby/search/textures/skin",
        json!({"results": results}).to_string().as_bytes(),
    );
    s.file(
        "/laby/tags",
        json!([{"id": 7, "name": "cat", "use_count": 3}])
            .to_string()
            .as_bytes(),
    );
    s.file("/laby/tag/7", json!([results[1]]).to_string().as_bytes());
    let tree: Vec<Value> = [("A", "Alpha"), ("B", "Beta"), ("B", "Bravo")]
        .iter()
        .map(|(c, n)| json!({"path": format!("skin/{c}/{n}.png"), "type": "blob"}))
        .collect();
    let mut all = tree;
    all.push(json!({"path": "skin/A", "type": "tree"}));
    all.push(json!({"path": "README.md", "type": "blob"}));
    s.file(
        &format!("/gh/repos/{REPO}/git/trees/main"),
        json!({"tree": all}).to_string().as_bytes(),
    );
    for c in ['a', 'b'] {
        s.file(&format!("/tex/{}.png", h(c)), &png(64, 64));
    }
    s.file(&format!("/raw/{REPO}/main/skin/A/Alpha.png"), &png(64, 64));
    s.file(&format!("/raw/{REPO}/main/skin/A/Wide.png"), &png(128, 128));
    s.file("/mojang/cape1", &png(64, 32));
    let db = d.path().join("c.db");
    let mut cat = SkinCatalog::new(Arc::new(ApiCache::new(&db)));
    for (k, v) in [
        ("laby", "/laby"),
        ("laby_texture", "/tex"),
        ("github", "/gh"),
        ("raw", "/raw"),
        ("mojang", "/mojang"),
    ] {
        cat.bases.insert(k, format!("{}{v}", s.base));
    }
    Some(Rig { cat, s, db, _d: d })
}

fn ids(v: &Value) -> Vec<String> {
    v["skins"]
        .as_array()
        .unwrap()
        .iter()
        .map(|s| s["id"].as_str().unwrap().to_string())
        .collect()
}
fn names(v: &Value) -> Vec<String> {
    v["skins"]
        .as_array()
        .unwrap()
        .iter()
        .map(|s| s["name"].as_str().unwrap().to_string())
        .collect()
}

#[test]
fn laby_lists_valid_skins_with_clean_names_and_an_address_built_here() {
    let Some(r) = rig() else { return };
    let got = r.cat.laby(0, "most_used", "", "all", 10).unwrap();
    assert_eq!(ids(&got), [h('a'), h('b')]); // the bad hash is dropped
    assert_eq!(
        (
            got["skins"][0]["name"].clone(),
            got["skins"][0]["uses"].clone(),
            got["skins"][1]["slim"].clone()
        ),
        (json!("red hoodie"), json!(90), json!(true))
    );
    assert_eq!(
        got["skins"][0]["url"],
        format!("{}/tex/{}.png", r.s.base, h('a'))
    );
    assert_eq!(
        (got["next_offset"].clone(), got["has_more"].clone()),
        (json!(10), json!(false))
    );
}

#[test]
fn laby_filters_by_tag_arms_and_refuses_too_many_terms() {
    let Some(r) = rig() else { return };
    assert_eq!(
        ids(&r.cat.laby(0, "most_used", "cat", "all", 10).unwrap()),
        [h('b')]
    ); // a known tag: its own feed
    assert_eq!(
        ids(&r.cat.laby(0, "most_used", "red", "all", 10).unwrap()),
        [h('a')]
    ); // not a tag: scan the feed's tags
    assert_eq!(
        ids(&r.cat.laby(0, "most_used", "", "slim", 10).unwrap()),
        [h('b')]
    );
    assert_eq!(
        ids(&r.cat.laby(0, "most_used", "", "classic", 10).unwrap()),
        [h('a')]
    );
    assert_eq!(
        r.cat
            .laby(0, "most_used", "a,b,c,d,e,f", "all", 10)
            .unwrap_err()
            .code,
        "validation"
    );
}

#[test]
fn laby_answers_are_cached_and_a_stale_copy_stands_in_offline() {
    let Some(r) = rig() else { return };
    r.cat.laby(0, "most_used", "", "all", 10).unwrap();
    r.cat.laby(0, "most_used", "", "all", 10).unwrap();
    assert_eq!(r.s.hits("/laby/search/textures/skin"), 1);
    r.s.faults(
        "/laby/search/textures/skin",
        json!([{"status": 404}, {"status": 404}, {"status": 404}, {"status": 404}]),
    );
    rusqlite::Connection::open(&r.db)
        .unwrap()
        .execute("UPDATE api_cache SET fetched = 0", [])
        .unwrap(); // everything is now stale
    assert_eq!(
        ids(&r.cat.laby(0, "most_used", "", "all", 10).unwrap()),
        [h('a'), h('b')]
    );
    r.s.file("/laby/search/textures/skin", b"");
    assert!(r.cat.laby(0, "latest", "", "all", 10).is_err()); // never cached for this order
}

#[test]
fn critical_lists_only_catalog_pngs_sorted_and_searches_and_pages() {
    let Some(r) = rig() else { return };
    let got = r.cat.critical(0, "", 20).unwrap();
    assert_eq!(
        (names(&got), got["total"].clone()),
        (
            vec!["Alpha".into(), "Beta".into(), "Bravo".into()],
            json!(3)
        )
    );
    assert_eq!(names(&r.cat.critical(0, "br", 20).unwrap()), ["Bravo"]);
    let page = r.cat.critical(1, "", 1).unwrap();
    assert_eq!(
        (names(&page), page["has_more"].clone()),
        (vec!["Beta".into()], json!(true))
    );
    assert_eq!(r.cat.critical(2, "", 1).unwrap()["has_more"], false);
}

#[test]
fn textures_come_only_from_catalog_bases_and_are_checked() {
    let Some(r) = rig() else { return };
    let b = &r.s.base;
    let dec = |t: String| base64::engine::general_purpose::STANDARD.decode(t).unwrap();
    assert!(dec(r
        .cat
        .texture(&format!("{b}/tex/{}.png", h('a')), "skin")
        .unwrap())
    .starts_with(b"\x89PNG"));
    assert!(!r
        .cat
        .texture(&format!("{b}/raw/{REPO}/main/skin/A/Alpha.png"), "skin")
        .unwrap()
        .is_empty());
    assert!(!r
        .cat
        .texture(&format!("{b}/mojang/cape1"), "cape")
        .unwrap()
        .is_empty());
    for bad in [
        "https://evil.example/x.png".to_string(),
        format!("{b}/other/x.png"),
        format!("{b}/raw/other/repo/x.png"),
        format!("{b}/tex/../x.png"),
        format!("{b}/tex/%2e%2e/x.png"),
    ] {
        assert_eq!(
            r.cat.texture(&bad, "skin").unwrap_err().code,
            "validation",
            "{bad}"
        );
    }
    assert_eq!(
        r.cat
            .texture(&format!("{b}/raw/{REPO}/main/skin/A/Wide.png"), "skin")
            .unwrap_err()
            .code,
        "validation"
    ); // 128x128 is not a skin
    assert_eq!(
        r.cat
            .texture(&format!("{b}/tex/{}.png", h('a')), "other")
            .unwrap_err()
            .code,
        "validation"
    );
}

#[test]
fn capes_have_ids_names_and_a_mojang_address_and_cape_png_by_id_only() {
    let Some(r) = rig() else { return };
    let capes = r.cat.capes();
    let rows = capes.as_array().unwrap();
    assert!(
        rows.len() > 20
            && rows[0]["url"]
                .as_str()
                .unwrap()
                .starts_with(&format!("{}/mojang/", r.s.base))
    );
    assert_eq!(
        rows.iter()
            .map(|c| c["id"].as_str().unwrap())
            .collect::<std::collections::HashSet<_>>()
            .len(),
        rows.len()
    );
    r.s.file(
        &format!(
            "/mojang/{}",
            rows[0]["url"].as_str().unwrap().rsplit('/').next().unwrap()
        ),
        &png(64, 32),
    );
    assert!(r
        .cat
        .cape_png("minecon2011")
        .unwrap()
        .starts_with(b"\x89PNG"));
    assert_eq!(r.cat.cape_png("../x").unwrap_err().code, "validation");
}

#[test]
fn an_offline_profile_wears_a_catalog_cape_through_the_router() {
    use vx_game::accounts::skins::{LocalSkins, SkinRouter};
    use vx_game::accounts::store::Accounts;
    let d = tempfile::tempdir().unwrap();
    let accounts = Arc::new(Accounts::new(d.path().join("accounts.json")));
    accounts.add_offline("Capey").unwrap();
    let id = accounts.active().unwrap()["id"]
        .as_str()
        .unwrap()
        .to_string();
    let local = Arc::new(LocalSkins {
        folder: d.path().join("skins_local"),
        accounts: accounts.clone(),
        publish: Arc::new(|| {}),
    });
    let router = SkinRouter {
        accounts: accounts.clone(),
        local: local.clone(),
        remote: None,
        ely: None,
    };
    local
        .set_cape_png(&id, Some("mojang"), Some(&png(64, 32)))
        .unwrap();
    let got = router.profile(&id).unwrap();
    assert_eq!(got["cape_id"], "mojang");
    let look = router.look(&accounts.get(&id).unwrap());
    assert!(look["cape"]
        .as_str()
        .unwrap()
        .ends_with(&format!("{id}.cape.png")));
    local.set_cape_png(&id, None, None).unwrap(); // taking it off
    assert!(router
        .look(&accounts.get(&id).unwrap())
        .get("cape")
        .is_none());
}
