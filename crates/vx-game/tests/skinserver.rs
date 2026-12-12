//! Ports of test_offline_skin_server.py and the authlib-injector parts of test_elyby_launch.py; the local server and the
//! agent option are (the comparison with Python was dropped).
use serde_json::Value;
use std::io::{Read, Write};
use std::net::TcpStream;
use vx_game::launch::skinserver::OfflineSkinServer;

const PNG: &[u8] = b"\x89PNG\r\n\x1a\nfake";

fn get(url: &str) -> (u16, Vec<u8>) {
    let rest = url.strip_prefix("http://").unwrap();
    let (host, path) = rest
        .split_once('/')
        .map(|(h, p)| (h, format!("/{p}")))
        .unwrap_or((rest, "/".into()));
    let mut s = TcpStream::connect(host).unwrap();
    write!(s, "GET {path} HTTP/1.0\r\nHost: {host}\r\n\r\n").unwrap();
    let mut buf = vec![];
    s.read_to_end(&mut buf).unwrap();
    let split = buf.windows(4).position(|w| w == b"\r\n\r\n").unwrap();
    let status = String::from_utf8_lossy(&buf[..split])
        .split_whitespace()
        .nth(1)
        .unwrap()
        .parse()
        .unwrap();
    (status, buf[split + 4..].to_vec())
}

fn textures(body: &[u8]) -> Value {
    use base64::Engine;
    let p: Value = serde_json::from_slice(body).unwrap();
    let raw = base64::engine::general_purpose::STANDARD
        .decode(p["properties"][0]["value"].as_str().unwrap())
        .unwrap();
    serde_json::from_slice::<Value>(&raw).unwrap()["textures"].clone()
}

#[test]
fn the_game_gets_the_registered_skin_model_and_cape() {
    let d = tempfile::tempdir().unwrap();
    let (skin, cape) = (d.path().join("s.png"), d.path().join("c.png"));
    std::fs::write(&skin, PNG).unwrap();
    std::fs::write(&cape, [PNG, b"cape"].concat()).unwrap();
    let uuid = "0123456789abcdef0123456789abcdef";
    let srv = OfflineSkinServer::default();
    let root = srv
        .register(
            uuid,
            "Steve",
            skin.to_str().unwrap(),
            "slim",
            cape.to_str().unwrap(),
        )
        .unwrap();
    assert!(root.starts_with("http://127.0.0.1:"));
    let meta: Value = serde_json::from_slice(&get(&root).1).unwrap();
    assert_eq!(meta["meta"]["serverName"], "VortexMC");
    let (status, body) = get(&format!(
        "{root}/sessionserver/session/minecraft/profile/{uuid}?unsigned=true"
    ));
    assert_eq!(status, 200);
    let tex = textures(&body);
    assert_eq!(tex["SKIN"]["metadata"]["model"], "slim");
    assert_eq!(
        get(tex["SKIN"]["url"].as_str().unwrap()),
        (200, PNG.to_vec())
    );
    assert_eq!(
        get(tex["CAPE"]["url"].as_str().unwrap()),
        (200, [PNG, b"cape"].concat())
    );
    let names: Vec<&str> = ["SKIN", "CAPE"]
        .iter()
        .map(|k| tex[*k]["url"].as_str().unwrap().rsplit('/').next().unwrap())
        .collect();
    assert_ne!(names[0], names[1]);
    assert_eq!(
        get(&format!(
            "{root}/sessionserver/session/minecraft/profile/{}",
            "b".repeat(32)
        ))
        .0,
        204
    );
    assert_eq!(get(&format!("{root}/nope")).0, 404);
    // a changed skin gets a new name, so no stale cached copy
    std::fs::write(&skin, [PNG, b"new"].concat()).unwrap();
    srv.register(uuid, "Steve", skin.to_str().unwrap(), "classic", "")
        .unwrap();
    let again = textures(
        &get(&format!(
            "{root}/sessionserver/session/minecraft/profile/{uuid}"
        ))
        .1,
    );
    assert_ne!(
        again["SKIN"]["url"]
            .as_str()
            .unwrap()
            .rsplit('/')
            .next()
            .unwrap(),
        names[0]
    );
    assert!(again.get("CAPE").is_none());
    srv.register(
        "c".repeat(32).as_str(),
        "OnlyCape",
        "",
        "classic",
        cape.to_str().unwrap(),
    )
    .unwrap();
    let only = textures(
        &get(&format!(
            "{root}/sessionserver/session/minecraft/profile/{}",
            "c".repeat(32)
        ))
        .1,
    );
    assert!(only.get("SKIN").is_none() && only.get("CAPE").is_some());
}

#[test]
fn a_refused_post_is_answered_not_reset() {
    let srv = OfflineSkinServer::default();
    let root = srv.register(&"a".repeat(32), "Steve", "", "classic", "");
    let root = root.unwrap();
    let mut s = TcpStream::connect(root.strip_prefix("http://").unwrap()).unwrap();
    let body = vec![b'x'; 64 * 1024];
    let len = body.len();
    write!(
        s,
        "POST /api/profiles/minecraft HTTP/1.0\r\nContent-Length: {len}\r\n\r\n"
    )
    .unwrap();
    s.write_all(&body).unwrap();
    s.shutdown(std::net::Shutdown::Write).unwrap();
    let mut answer = String::new();
    s.read_to_string(&mut answer).unwrap();
    assert!(answer.starts_with("HTTP/1.0 501 "), "{answer}");
}

