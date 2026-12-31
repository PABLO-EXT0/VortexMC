//! Skins that did not load: broken downloads and kept copies, and an Ely.by skin that was never fetched.
use base64::Engine;
use serde_json::{json, Value};
use std::io::{Read, Write};
use std::sync::atomic::{AtomicUsize, Ordering::SeqCst};
use std::sync::{Arc, Mutex};
use vx_game::accounts::ely_skins::ElySkins;
use vx_game::accounts::skins::Skins;
use vx_game::accounts::store::Accounts;
use vx_game::accounts::vault::MemoryRing;
use vx_game::accounts::{AccountServices, Wiring};

/// A local site that answers every request with what `body` holds now, and counts them.
fn site(body: Arc<Mutex<Vec<u8>>>) -> (String, Arc<AtomicUsize>) {
    let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let url = format!("http://{}", listener.local_addr().unwrap());
    let hits = Arc::new(AtomicUsize::new(0));
    let count = hits.clone();
    std::thread::spawn(move || {
        for stream in listener.incoming() {
            let mut stream = stream.unwrap();
            let _ = stream.read(&mut [0; 4096]);
            count.fetch_add(1, SeqCst);
            let body = body.lock().unwrap().clone();
            let head = format!(
                "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                body.len()
            );
            let _ = stream.write_all(head.as_bytes());
            let _ = stream.write_all(&body);
        }
    });
    (url, hits)
}

/// The chunks of a 64x64 PNG; checksums are not looked at here.
fn png() -> Vec<u8> {
    let mut out = b"\x89PNG\r\n\x1a\n".to_vec();
    let mut ihdr = [0u8; 13];
    ihdr[3] = 64;
    ihdr[7] = 64;
    for (name, data) in [(b"IHDR", &ihdr[..]), (b"IDAT", b"pixels"), (b"IEND", b"")] {
        out.extend_from_slice(&(data.len() as u32).to_be_bytes());
        out.extend_from_slice(name);
        out.extend_from_slice(data);
        out.extend_from_slice(b"crc!");
    }
    out
}

fn b64(data: &[u8]) -> String {
    base64::engine::general_purpose::STANDARD.encode(data)
}

fn microsoft_skins(root: &std::path::Path) -> Arc<Skins> {
    std::env::set_var("VORTEXMC_TOKEN_STORE", "memory");
    let ctx = vx_core::context::AppContext::create(Some(root.join("home"))).unwrap();
    let services = AccountServices::new(
        &ctx,
        Arc::new(vx_core::audit::AuditLog::new(ctx.paths.audit_file())),
        Wiring {
            microsoft: true,
            ring: Some(Box::new(MemoryRing::default())),
            texture_hosts: vec!["127.0.0.1".into()],
            ..Default::default()
        },
    );
    services.skins.remote.clone().unwrap()
}

#[test]
fn a_broken_texture_is_not_kept_and_a_broken_copy_is_fetched_again() {
    vx_net::hosts::allow_loopback_for_tests(true);
    let root = tempfile::tempdir().unwrap();
    let skins = microsoft_skins(root.path());
    let body = Arc::new(Mutex::new(b"<html>Sign in to this network</html>".to_vec()));
    let (base, hits) = site(body.clone());
    let url = format!("{base}/texture/abc");

    // A web page and a cut-off picture are both refused, and neither is kept.
    assert_eq!(skins.texture(&url).unwrap_err().code, "network");
    *body.lock().unwrap() = png()[..40].to_vec();
    assert_eq!(skins.texture(&url).unwrap_err().code, "network");

    *body.lock().unwrap() = png();
    assert_eq!(skins.texture(&url).unwrap(), Some(b64(&png())));
    let seen = hits.load(SeqCst);
    assert_eq!(skins.texture(&url).unwrap(), Some(b64(&png())));
    assert_eq!(hits.load(SeqCst), seen, "a good copy is used as it is");

    // A copy an earlier version kept broken.
    let kept = std::fs::read_dir(&skins.folder)
        .unwrap()
        .map(|e| e.unwrap().path())
        .find(|p| p.extension().is_some_and(|e| e == "png"))
        .unwrap();
    std::fs::write(&kept, b"junk").unwrap();
    assert_eq!(skins.texture(&url).unwrap(), Some(b64(&png())));
    assert_eq!(std::fs::read(&kept).unwrap(), png());
}

#[test]
fn an_ely_skin_that_was_never_reached_is_asked_for_by_home() {
    vx_net::hosts::allow_loopback_for_tests(true);
    let root = tempfile::tempdir().unwrap();
    let accounts = Arc::new(Accounts::new(root.path().join("accounts.json")));
    let row = accounts
        .save_signed_in(
            "elyby",
            json!({"uuid": "e".repeat(32), "name": "Steve"})
                .as_object()
                .unwrap(),
            true,
        )
        .unwrap();
    let id = row["id"].as_str().unwrap();
    // Ely.by has no skin for this name.
    let (base, hits) = site(Arc::new(Mutex::new(b"{}".to_vec())));
    let mut ely = ElySkins::new(
        root.path().join("skins_ely"),
        accounts.clone(),
        Arc::new(|| {}),
    );
    ely.skin_system = base;
    assert_eq!(ely.head(id).unwrap(), Value::Null);
    assert_eq!(hits.load(SeqCst), 1);
    // It answered, so Home does not ask on every visit.
    assert_eq!(ely.head(id).unwrap(), Value::Null);
    assert_eq!(hits.load(SeqCst), 1);
}
