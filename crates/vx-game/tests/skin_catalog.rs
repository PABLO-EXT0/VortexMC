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
