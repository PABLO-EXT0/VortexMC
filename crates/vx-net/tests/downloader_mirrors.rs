//! Backup links for downloads: a failing primary link moves on to the next mirror.

use sha2::Digest;
use std::collections::HashMap;
use std::io::{Read, Write};
use std::net::TcpListener;
use std::sync::Arc;
use std::time::Duration;
use vx_net::downloader::{Downloader, Item, RunOpts};

/// Serves `routes` (path -> status, body) over HTTP/1.1 on localhost; returns the base url.
fn serve(routes: HashMap<String, (u16, Vec<u8>)>) -> String {
    let l = TcpListener::bind("127.0.0.1:0").unwrap();
    let base = format!("http://{}", l.local_addr().unwrap());
    std::thread::spawn(move || {
        for c in l.incoming().flatten() {
            let mut c = c;
            let _ = c.set_read_timeout(Some(Duration::from_secs(2)));
            let mut buf = [0u8; 4096];
            let n = c.read(&mut buf).unwrap_or(0);
            let req = String::from_utf8_lossy(&buf[..n]).to_string();
            let path = req.split_whitespace().nth(1).unwrap_or("").to_string();
            let (status, body) = routes.get(&path).cloned().unwrap_or((404, Vec::new()));
            let head = format!(
                "HTTP/1.1 {status} X\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                body.len()
            );
            let _ = c.write_all(head.as_bytes());
            let _ = c.write_all(&body);
        }
    });
    base
}

fn sha256_hex(b: &[u8]) -> String {
    hex::encode(sha2::Sha256::digest(b))
}

fn downloader() -> Downloader {
    let mut dl = Downloader::new(Arc::new(|| 2), None, None);
    dl.backoff = Duration::from_millis(1);
    dl
}

const GOOD: &[u8] = b"the right bytes for the mod";

#[test]
fn a_server_error_on_the_primary_falls_back_to_a_mirror() {
    vx_net::hosts::allow_loopback_for_tests(true);
    let mut routes = HashMap::new();
    routes.insert("/primary/a.jar".to_string(), (500, b"oops".to_vec()));
    routes.insert("/mirror/a.jar".to_string(), (200, GOOD.to_vec()));
    let base = serve(routes);
    let dir = tempfile::tempdir().unwrap();
    let dest = dir.path().join("mods").join("a.jar");
    let mut item = Item::new(format!("{base}/primary/a.jar"), &dest)
        .with_mirrors([format!("{base}/mirror/a.jar")]);
    item.sha256 = Some(sha256_hex(GOOD));
    let n = downloader()
        .run(&[item], None, RunOpts::default())
        .expect("the mirror should serve the file");
    assert_eq!(n, 1);
    assert_eq!(std::fs::read(&dest).unwrap(), GOOD);
}

#[test]
fn a_bad_checksum_from_the_primary_is_retried_from_the_mirror() {
    vx_net::hosts::allow_loopback_for_tests(true);
    let mut routes = HashMap::new();
    routes.insert("/primary/a.jar".to_string(), (200, b"corrupted!!".to_vec()));
    routes.insert("/mirror/a.jar".to_string(), (200, GOOD.to_vec()));
    let base = serve(routes);
    let dir = tempfile::tempdir().unwrap();
    let dest = dir.path().join("a.jar");
    let mut item = Item::new(format!("{base}/primary/a.jar"), &dest)
        .with_mirrors([format!("{base}/mirror/a.jar")]);
    item.sha256 = Some(sha256_hex(GOOD));
    downloader()
        .run(&[item], None, RunOpts::default())
        .expect("the mirror should serve the right bytes");
    assert_eq!(std::fs::read(&dest).unwrap(), GOOD);
}

#[test]
fn a_permanent_refusal_moves_on_to_the_mirror() {
    vx_net::hosts::allow_loopback_for_tests(true);
    let mut routes = HashMap::new();
    routes.insert("/primary/a.jar".to_string(), (404, Vec::new()));
    routes.insert("/mirror/a.jar".to_string(), (200, GOOD.to_vec()));
    let base = serve(routes);
    let dir = tempfile::tempdir().unwrap();
    let dest = dir.path().join("a.jar");
    let item = Item::new(format!("{base}/primary/a.jar"), &dest)
        .with_mirrors([format!("{base}/mirror/a.jar")]);
    downloader()
        .run(&[item], None, RunOpts::default())
        .expect("a 404 on one link should not stop the download");
    assert_eq!(std::fs::read(&dest).unwrap(), GOOD);
}

#[test]
fn the_download_fails_when_every_link_fails() {
    vx_net::hosts::allow_loopback_for_tests(true);
    let mut routes = HashMap::new();
    routes.insert("/primary/a.jar".to_string(), (500, Vec::new()));
    routes.insert("/mirror/a.jar".to_string(), (503, Vec::new()));
    let base = serve(routes);
    let dir = tempfile::tempdir().unwrap();
    let dest = dir.path().join("a.jar");
    let item = Item::new(format!("{base}/primary/a.jar"), &dest)
        .with_mirrors([format!("{base}/mirror/a.jar")]);
    let err = downloader()
        .run(&[item], None, RunOpts::default())
        .unwrap_err();
    assert_eq!(err.code, "network");
    assert!(!dest.exists());
}
