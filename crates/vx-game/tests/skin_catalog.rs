//! Port of the catalog tests of test_skin_catalog.py: laby.net and Critical on the Python fake server.
use std::sync::Arc;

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

/// A laby.net stand-in on localhost: the search feed (sorted as given, paged by `size` and `offset`) and an empty tag list.
fn fake_laby(feed: Vec<serde_json::Value>) -> String {
    use std::io::{Read, Write};
    let l = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let base = format!("http://{}", l.local_addr().unwrap());
    std::thread::spawn(move || {
        for c in l.incoming().flatten() {
            let mut c = c;
            let _ = c.set_read_timeout(Some(std::time::Duration::from_secs(2)));
            let mut buf = [0u8; 4096];
            let n = c.read(&mut buf).unwrap_or(0);
            let req = String::from_utf8_lossy(&buf[..n]).to_string();
            let target = req.split_whitespace().nth(1).unwrap_or("").to_string();
            let (path, query) = target.split_once('?').unwrap_or((&target, ""));
            let param = |k: &str| -> usize {
                query
                    .split('&')
                    .find_map(|p| p.strip_prefix(&format!("{k}=")))
                    .and_then(|v| v.parse().ok())
                    .unwrap_or(0)
            };
            let body = match path {
                "/search/textures/skin" => {
                    let (at, size) = (param("offset"), param("size"));
                    let rows: Vec<_> = feed.iter().skip(at).take(size).cloned().collect();
                    serde_json::json!({ "results": rows }).to_string()
                }
                "/tags" => "[]".to_string(),
                _ => String::new(),
            };
            let head = format!(
                "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                body.len()
            );
            let _ = c.write_all(head.as_bytes());
            let _ = c.write_all(body.as_bytes());
        }
    });
    base
}

#[test]
fn browsing_skips_the_default_skins_and_reads_on_without_gaps() {
    use serde_json::json;
    use vx_game::accounts::skin_catalog::SkinCatalog;
    use vx_net::apicache::ApiCache;
    vx_net::hosts::allow_loopback_for_tests(true);
    let d = tempfile::tempdir().unwrap();
    let hash = |n: usize| format!("{n:064x}");
    // the 20 default skins first (millions of uses each), then ordinary skins
    let defaults = ["steve", "alex", "ari", "kai", "noor", "sunny", "zuri"];
    let mut feed: Vec<serde_json::Value> = (0..20)
        .map(|i| {
            let tag = defaults.get(i).copied().unwrap_or("default");
            json!({"image_hash": hash(i + 1), "tags": tag, "slim": false,
                "use_count": 5_000_000 - (i as i64) * 100_000})
        })
        .collect();
    feed.extend((0..60).map(|i| {
        json!({"image_hash": hash(1000 + i), "tags": format!("skin{i}"), "slim": false,
            "use_count": 95_000 - (i as i64) * 1_000})
    }));
    let normal: Vec<String> = (0..60).map(|i| hash(1000 + i)).collect();
    let mut c = SkinCatalog::new(std::sync::Arc::new(ApiCache::new(d.path().join("api.db"))));
    c.bases.insert("laby", fake_laby(feed));

    // the first page: no default skin, at least half full, and it reads past the 20 defaults
    let first = c.laby(0, "most_used", "", "all", 24).unwrap();
    let ids = |v: &serde_json::Value| -> Vec<String> {
        v["skins"]
            .as_array()
            .unwrap()
            .iter()
            .map(|s| s["id"].as_str().unwrap().to_string())
            .collect()
    };
    let got1 = ids(&first);
    assert!(got1.len() >= 12, "{}", got1.len());
    assert!(got1.iter().all(|h| !(1..=20).any(|i| *h == hash(i))));
    let next = first["next_offset"].as_u64().unwrap() as usize;
    assert_eq!(next, 48, "the first call read feed pages 0 and 24");
    assert_eq!(first["has_more"], true);

    // the next page continues where the first one stopped: no repeats, no skips
    let second = c.laby(next as i64, "most_used", "", "all", 24).unwrap();
    let got2 = ids(&second);
    assert!(got2.iter().all(|h| !got1.contains(h)));
    let mut all = got1.clone();
    all.extend(got2.clone());
    assert_eq!(all, normal[..all.len()].to_vec());

    // a search still finds a default skin
    let found = c.laby(0, "most_used", "steve", "all", 24).unwrap();
    assert!(ids(&found).contains(&hash(1)), "{:?}", ids(&found));
}
