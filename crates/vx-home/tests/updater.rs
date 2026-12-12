//! Self-update: signature, version, hash and redirect rules (test_updater.py). All network is a fake site.
mod common;
use base64::Engine;
use common::Site;
use ed25519_dalek::{Signer, SigningKey};
use serde_json::{json, Value};
use sha2::Digest;
use std::path::Path;
use std::sync::{Arc, Mutex};
use vx_core::events::EventBus;
use vx_core::tasks::Task;
use vx_home::fetch::{Fetcher, Http, Reply, Transport};
use vx_home::manifest::{is_newer, parse_manifest, parse_version};
use vx_home::updater::{release_identity, Updater};

const REPO: &str = "pablo/vortexmc";
const PAYLOAD: &[u8] = b"#!/bin/sh\necho new version\n";

fn b64(b: &[u8]) -> String {
    base64::engine::general_purpose::STANDARD.encode(b)
}
fn key(n: u8) -> SigningKey {
    SigningKey::from_bytes(&[n; 32])
}
fn public(k: &SigningKey) -> String {
    b64(k.verifying_key().as_bytes())
}
fn sign(data: &[u8], k: &SigningKey) -> Vec<u8> {
    b64(&k.sign(data).to_bytes()).into_bytes()
}

fn manifest_with(version: &str, payload: &[u8], asset: Value, extra: Value) -> Vec<u8> {
    let mut a = json!({"name": format!("VortexMC-{version}-x86_64.AppImage"), "kind": "appimage",
        "size": payload.len(), "sha256": hex::encode(sha2::Sha256::digest(payload))});
    a.as_object_mut()
        .unwrap()
        .extend(asset.as_object().cloned().unwrap_or_default());
    let mut doc = json!({"format": "vortexmc-update", "version": version, "released": "2026-11-20",
        "notes": "Fixes.", "assets": {"linux-x64": a}});
    doc.as_object_mut()
        .unwrap()
        .extend(extra.as_object().cloned().unwrap_or_default());
    serde_json::to_vec(&doc).unwrap()
}
fn manifest() -> Vec<u8> {
    manifest_with("0.2.0", PAYLOAD, json!({}), json!({}))
}

/// github.com: the manifest and signature at the release-download paths, the asset behind a redirect.
fn github(man: Vec<u8>, sig: Vec<u8>, payload: Vec<u8>) -> Arc<Site> {
    Site::new(Box::new(move |url| {
        let u = url::Url::parse(url).unwrap();
        let (host, path) = (u.host_str().unwrap().to_string(), u.path().to_string());
        Ok(if host == "github.com" && path.ends_with("/update.json") {
            (200, String::new(), man.clone())
        } else if host == "github.com" && path.ends_with("/update.json.sig") {
            (200, String::new(), sig.clone())
        } else if host == "github.com" && path.contains("/releases/download/") {
            (
                302,
                "https://release-assets.githubusercontent.com/blob/1".into(),
                vec![],
            )
        } else if host == "release-assets.githubusercontent.com" {
            (200, String::new(), payload.clone())
        } else {
            (404, String::new(), vec![])
        })
    }))
}
fn signed_site(man: Vec<u8>, payload: &[u8]) -> Arc<Site> {
    let sig = sign(&man, &key(1));
    github(man, sig, payload.to_vec())
}

fn make(dir: &Path, site: &Arc<Site>) -> Updater {
    let mut up = Updater::new(&dir.join("updates"), EventBus::new());
    let pubkey = public(&key(1));
    up.identity = Box::new(move || (REPO.into(), pubkey.clone()));
    up.fetch = site.fetcher();
    up.platform = Some("linux-x64".into());
    *up.version.lock().unwrap() = "0.1.0".into();
    up.appimage = Box::new(|| None);
    up
}
fn task() -> Arc<Task> {
    Task::detached("t", EventBus::new())
}
fn stages(dir: &Path) -> usize {
    std::fs::read_dir(dir.join("updates"))
        .map(|r| {
            r.flatten()
                .filter(|e| e.file_name().to_string_lossy().starts_with("stage-"))
                .count()
        })
        .unwrap_or(0)
}
fn appimage(dir: &Path) -> std::path::PathBuf {
    let t = dir.join("VortexMC.AppImage");
    std::fs::write(&t, b"old").unwrap();
    t
}
fn err(r: vx_core::VxResult<Value>) -> String {
    r.unwrap_err().message
}

// --- manifest ---------------------------------------------------------------
#[test]
fn versions() {
    assert!(
        parse_version("1.2.3").is_some()
            && parse_version("1.2").is_none()
            && parse_version("v1.2.3").is_none()
    );
    assert!(
        is_newer("0.2.0", "0.1.9") && !is_newer("0.1.0", "0.1.0") && !is_newer("0.0.9", "0.1.0")
    );
    assert!(is_newer("0.1.0", "0.1.0-rc1") && !is_newer("0.1.0-rc1", "0.1.0"));
}

#[test]
fn signature_must_match_and_cover_every_byte() {
    let (data, pubkey) = (manifest(), public(&key(1)));
    assert_eq!(
        parse_manifest(&data, &pubkey, &sign(&data, &key(1))).unwrap()["version"],
        "0.2.0"
    );
    let mut padded = data.clone();
    padded.push(b' ');
    assert!(err(parse_manifest(&padded, &pubkey, &sign(&data, &key(1)))).contains("not signed"));
    assert!(err(parse_manifest(&data, &pubkey, &sign(&data, &key(2)))).contains("not signed"));
    assert!(err(parse_manifest(&data, &pubkey, b"not base64!!")).contains("malformed"));
}

#[test]
fn a_manifest_over_the_size_cap_is_refused_before_anything_else() {
    let big = vec![b' '; 64 * 1024 + 1];
    assert!(
        err(parse_manifest(&big, &public(&key(1)), &sign(&big, &key(1)))).contains("too large")
    );
}

#[test]
fn bad_asset_fields_are_refused_even_when_signed() {
    for asset in [
        json!({"name": "../evil.AppImage"}),
        json!({"name": "a/b.AppImage"}),
        json!({"name": "x.exe"}),
        json!({"sha256": "abc"}),
        json!({"size": 0}),
        json!({"size": 1_000_000_000_000u64}),
        json!({"kind": "installer"}),
    ] {
        let data = manifest_with("0.2.0", PAYLOAD, asset.clone(), json!({}));
        let r = parse_manifest(&data, &public(&key(1)), &sign(&data, &key(1)));
        assert!(r.is_err(), "{asset}");
    }
}

#[test]
fn unknown_platforms_are_ignored_and_notes_are_cleaned() {
    let mut doc: Value = serde_json::from_slice(&manifest_with(
        "0.2.0",
        PAYLOAD,
        json!({}),
        json!({"notes": "Hi\u{0} there"}),
    ))
    .unwrap();
    doc["assets"]["plan9-x64"] = json!({"name": "x"});
    let data = serde_json::to_vec(&doc).unwrap();
    let m = parse_manifest(&data, &public(&key(1)), &sign(&data, &key(1))).unwrap();
    assert_eq!(
        m["assets"].as_object().unwrap().keys().collect::<Vec<_>>(),
        ["linux-x64"]
    );
    assert_eq!(m["notes"], "Hi there");
}

// --- check --------------------------------------------------------------------
#[test]
fn check_reports_available_and_emits_event() {
    let d = tempfile::tempdir().unwrap();
    let site = signed_site(manifest(), PAYLOAD);
    let up = make(d.path(), &site);
    let seen = Arc::new(Mutex::new(vec![]));
    let s2 = seen.clone();
    up.bus.subscribe(
        move |_, v| s2.lock().unwrap().push(v.clone()),
        Some("update"),
    );
    let s = up.check(true);
    assert_eq!(
        (
            s["state"].as_str(),
            s["latest"].as_str(),
            s["can_install"].as_bool()
        ),
        (Some("available"), Some("0.2.0"), Some(true))
    );
    assert_eq!(
        s["asset"],
        json!({"name": "VortexMC-0.2.0-x86_64.AppImage", "size": PAYLOAD.len(), "kind": "appimage"})
    );
    assert_eq!(seen.lock().unwrap()[0]["latest"], "0.2.0");
    assert_eq!(up.status()["state"], "available"); // remembered without the network
    assert!(site
        .hits()
        .iter()
        .all(|u| u.starts_with("https://github.com/pablo/vortexmc/releases/latest/download/")));
}

#[test]
fn current_and_older_versions_are_not_offered() {
    let d = tempfile::tempdir().unwrap();
    for v in ["0.1.0", "0.0.5"] {
        let up = make(
            d.path(),
            &signed_site(manifest_with(v, PAYLOAD, json!({}), json!({})), PAYLOAD),
        );
        assert_eq!(up.check(true)["state"], "current");
    }
}

#[test]
fn forged_or_broken_manifest_is_an_error_state_not_an_update() {
    let d = tempfile::tempdir().unwrap();
    let man = manifest();
    let up = make(
        d.path(),
        &github(man.clone(), sign(&man, &key(9)), PAYLOAD.to_vec()),
    );
    let s = up.check(true);
    assert_eq!(s["state"], "error");
    assert!(s["message"].as_str().unwrap().contains("not signed") && s["can_install"] == false);
}

#[test]
fn an_unsigned_feed_is_an_error_not_an_update() {
    let d = tempfile::tempdir().unwrap();
    let up = make(d.path(), &github(manifest(), vec![], PAYLOAD.to_vec()));
    let s = up.check(true);
    assert_eq!(s["state"], "error");
    assert!(s["message"].as_str().unwrap().contains("malformed") && s["can_install"] == false);
}

#[test]
fn unconfigured_never_touches_the_network() {
    let d = tempfile::tempdir().unwrap();
    let site = signed_site(manifest(), PAYLOAD);
    let mut up = make(d.path(), &site);
    up.identity = Box::new(|| (String::new(), String::new()));
    assert_eq!(up.check(true)["state"], "unconfigured");
    assert!(site.hits().is_empty());
    up.identity = Box::new(|| ("not a repo".into(), public(&key(1))));
    assert_eq!(up.status()["state"], "unconfigured");
}

#[test]
fn automatic_checks_are_throttled_and_survive_restarts() {
    let d = tempfile::tempdir().unwrap();
    let site = signed_site(manifest(), PAYLOAD);
    let clock = Arc::new(Mutex::new(1000.0f64));
    let mut up = make(d.path(), &site);
    let c = clock.clone();
    up.now = Box::new(move || *c.lock().unwrap());
    up.check(false);
    let n = site.hits().len();
    *clock.lock().unwrap() += 60.0;
    up.check(false);
    assert_eq!(site.hits().len(), n); // within 6 hours: cached
    let mut up2 = make(d.path(), &site);
    let c = clock.clone();
    up2.now = Box::new(move || *c.lock().unwrap());
    assert_eq!(up2.status()["state"], "available"); // state file read back
    *clock.lock().unwrap() += 7.0 * 3600.0;
    up.check(false);
    assert!(site.hits().len() > n);
}

#[test]
fn available_state_is_judged_against_the_running_version() {
    let d = tempfile::tempdir().unwrap();
    let up = make(d.path(), &signed_site(manifest(), PAYLOAD));
    up.check(true);
    *up.version.lock().unwrap() = "0.2.0".into(); // the player updated meanwhile
    assert_eq!(up.status()["state"], "current");
}

#[test]
fn a_damaged_state_file_only_means_the_next_check_runs_sooner() {
    let d = tempfile::tempdir().unwrap();
    std::fs::create_dir_all(d.path().join("updates")).unwrap();
    std::fs::write(d.path().join("updates/state.json"), "{nope").unwrap();
    assert_eq!(
        make(d.path(), &signed_site(manifest(), PAYLOAD)).status()["state"],
        "unknown"
    );
}

#[test]
fn no_download_for_this_platform() {
    let d = tempfile::tempdir().unwrap();
    let mut up = make(d.path(), &signed_site(manifest(), PAYLOAD));
    up.platform = Some("windows-x64".into());
    let s = up.check(true);
    assert!(s["state"] == "available" && s["can_install"] == false && s["asset"].is_null());
}

// --- download rules -----------------------------------------------------------
fn redirecting(to: &'static str) -> Fetcher {
    Site::new(Box::new(move |_| Ok((302, to.into(), vec![])))).fetcher()
}

#[test]
fn redirects_must_stay_on_the_allowlist() {
    let m = |f: Fetcher, url: &str| f.get(url, 1000, None, None).unwrap_err().message;
    assert!(m(
        redirecting("https://evil.example/x"),
        "https://github.com/a/b/releases/latest/download/update.json"
    )
    .contains("not allowed"));
    assert!(m(redirecting("http://github.com/x"), "https://github.com/a").contains("not allowed"));
    assert!(m(
        redirecting("https://github.com/again"),
        "https://github.com/a"
    )
    .contains("too many"));
    // look-alike hosts and plain http for the first hop are refused as well
    assert!(m(
        redirecting("https://github.com/x"),
        "https://evilgithub.com/a"
    )
    .contains("not allowed"));
    assert!(m(redirecting("https://github.com/x"), "http://github.com/a").contains("not allowed"));
}

#[test]
fn a_relative_redirect_stays_on_the_same_host() {
    let site = Site::new(Box::new(|url| {
        Ok(if url.ends_with("/a") {
            (302, "/b".into(), vec![])
        } else {
            (200, String::new(), b"ok".to_vec())
        })
    }));
    assert_eq!(
        site.fetcher()
            .get("https://github.com/a", 100, None, None)
            .unwrap(),
        b"ok"
    );
    assert_eq!(
        site.hits(),
        ["https://github.com/a", "https://github.com/b"]
    );
}

#[test]
fn oversize_and_missing_downloads_are_refused() {
    let d = tempfile::tempdir().unwrap();
    let big = Site::new(Box::new(|_| Ok((200, String::new(), vec![b'x'; 100])))).fetcher();
    assert!(big
        .get("https://github.com/a", 10, None, None)
        .unwrap_err()
        .message
        .contains("larger"));
    let dest = d.path().join("f");
    assert!(big
        .get("https://github.com/a", 10, Some(&dest), None)
        .unwrap_err()
        .message
        .contains("larger"));
    assert!(!dest.exists());
    let gone = Site::new(Box::new(|_| Ok((404, String::new(), vec![])))).fetcher();
    assert!(gone
        .get("https://github.com/a", 10, None, None)
        .unwrap_err()
        .message
        .contains("No update"));
}

#[test]
fn a_body_that_lies_about_its_length_is_still_capped() {
    struct Liar;
    impl Transport for Liar {
        fn get(&self, _: &str) -> Result<Reply, String> {
            Ok(Reply {
                status: 200,
                location: String::new(),
                length: Some(5),
                body: Box::new(std::io::Cursor::new(vec![0u8; 1000])),
            })
        }
    }
    let r = Fetcher::new(Box::new(Liar)).get("https://github.com/a", 10, None, None);
    assert!(r.unwrap_err().message.contains("larger"));
}

#[test]
fn an_unreachable_server_is_an_update_error() {
    let f = Site::new(Box::new(|_| Err("timed out".into()))).fetcher();
    let e = f.get("https://github.com/a", 10, None, None).unwrap_err();
    assert_eq!(
        (e.code, e.message.as_str()),
        ("update", "Could not reach the update server: timed out")
    );
    let f = Site::new(Box::new(|_| Ok((500, String::new(), vec![])))).fetcher();
    assert!(f
        .get("https://github.com/a", 10, None, None)
        .unwrap_err()
        .message
        .contains("replied 500"));
}

#[test]
fn the_real_transport_sends_only_a_user_agent() {
    // the shared client carries the User-Agent and builds with no cookie store and no default auth header
    let c = vx_net::net::client(1);
    let req = c.get("https://github.com/x").build().unwrap();
    assert!(req.headers().get("authorization").is_none() && req.headers().get("cookie").is_none());
    assert!(vx_net::net::USER_AGENT.starts_with("VortexMC/"));
}

// --- install ------------------------------------------------------------------
#[test]
fn install_verifies_then_replaces_the_appimage_atomically() {
    let d = tempfile::tempdir().unwrap();
    let target = appimage(d.path());
    let site = signed_site(manifest(), PAYLOAD);
    let mut up = make(d.path(), &site);
    let t = target.to_string_lossy().to_string();
    up.appimage = Box::new(move || Some(t.clone()));
    let r = up.install(&task()).unwrap();
    assert_eq!(
        r,
        json!({"result": "replaced", "path": target.to_string_lossy(), "version": "0.2.0"})
    );
    assert_eq!(std::fs::read(&target).unwrap(), PAYLOAD);
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        assert_ne!(
            std::fs::metadata(&target).unwrap().permissions().mode() & 0o111,
            0
        );
    }
    assert_eq!(stages(d.path()), 0);
    assert!(!d.path().join("VortexMC.AppImage.update").exists());
    assert!(site
        .hits()
        .iter()
        .any(|h| h.contains("/releases/download/v0.2.0/VortexMC-0.2.0-x86_64.AppImage")));
}

#[test]
fn tampered_download_is_deleted_and_nothing_is_replaced() {
    let d = tempfile::tempdir().unwrap();
    let target = appimage(d.path());
    let t = target.to_string_lossy().to_string();
    for payload in [vec![b'X'; PAYLOAD.len()], [PAYLOAD, b"!"].concat()] {
        // right size but wrong bytes, then the wrong size
        let mut up = make(d.path(), &signed_site(manifest(), &payload));
        let t = t.clone();
        up.appimage = Box::new(move || Some(t.clone()));
        assert!(up.install(&task()).is_err());
        assert_eq!(std::fs::read(&target).unwrap(), b"old");
        assert_eq!(stages(d.path()), 0);
    }
    let up = make(
        d.path(),
        &signed_site(manifest(), &vec![b'X'; PAYLOAD.len()]),
    );
    assert!(err(up.install(&task())).contains("does not match"));
}

#[test]
fn a_manifest_signed_by_another_key_installs_nothing() {
    let d = tempfile::tempdir().unwrap();
    let target = appimage(d.path());
    let man = manifest();
    let mut up = make(
        d.path(),
        &github(man.clone(), sign(&man, &key(9)), PAYLOAD.to_vec()),
    );
    let t = target.to_string_lossy().to_string();
    up.appimage = Box::new(move || Some(t.clone()));
    assert!(err(up.install(&task())).contains("not signed"));
    assert_eq!(std::fs::read(&target).unwrap(), b"old");
    assert_eq!(stages(d.path()), 0);
}

#[test]
fn downgrade_and_same_version_are_refused_even_with_a_valid_signature() {
    let d = tempfile::tempdir().unwrap();
    appimage(d.path());
    for v in ["0.1.0", "0.0.9"] {
        let up = make(
            d.path(),
            &signed_site(manifest_with(v, PAYLOAD, json!({}), json!({})), PAYLOAD),
        );
        assert!(err(up.install(&task())).contains("older version"));
    }
}

#[test]
fn install_waits_while_a_game_runs_and_without_a_matching_asset() {
    let d = tempfile::tempdir().unwrap();
    appimage(d.path());
    let mut up = make(d.path(), &signed_site(manifest(), PAYLOAD));
    up.busy = Box::new(|| true);
    let e = up.install(&task()).unwrap_err();
    assert!(e.code == "validation" && e.message.contains("Close the game"));
    let mut up = make(d.path(), &signed_site(manifest(), PAYLOAD));
    up.platform = Some("windows-x64".into());
    assert!(err(up.install(&task())).contains("no download"));
}

#[test]
fn without_an_appimage_the_file_is_kept_and_reported() {
    let d = tempfile::tempdir().unwrap();
    let up = make(d.path(), &signed_site(manifest(), PAYLOAD));
    let r = up.install(&task()).unwrap();
    assert_eq!(r["result"], "downloaded");
    let path = r["path"].as_str().unwrap();
    assert!(path.starts_with(d.path().join("updates").to_str().unwrap()));
    assert_eq!(std::fs::read(path).unwrap(), PAYLOAD);
}

#[test]
fn cancel_cleans_up() {
    let d = tempfile::tempdir().unwrap();
    let target = appimage(d.path());
    let mut up = make(d.path(), &signed_site(manifest(), PAYLOAD));
    let t = target.to_string_lossy().to_string();
    up.appimage = Box::new(move || Some(t.clone()));
    let t = task();
    t.request_cancel("");
    assert_eq!(up.install(&t).unwrap_err().code, "cancelled");
    assert_eq!(stages(d.path()), 0);
    assert_eq!(std::fs::read(&target).unwrap(), b"old");
}

#[test]
fn windows_installer_runs_with_an_argument_list() {
    let calls = Mutex::new(vec![]);
    let spawn = |p: &Path, a: &[&str]| -> std::io::Result<()> {
        calls.lock().unwrap().push((
            p.to_path_buf(),
            a.iter().map(|s| s.to_string()).collect::<Vec<_>>(),
        ));
        Ok(())
    };
    let r =
        vx_home::apply::apply("installer", Path::new("/x/setup.exe"), None, true, &spawn).unwrap();
    assert_eq!(r, json!({"result": "installer_started"}));
    let (p, a) = calls.lock().unwrap()[0].clone();
    assert_eq!(
        (p.as_path(), a),
        (
            Path::new("/x/setup.exe"),
            vec![
                "/SILENT".to_string(),
                "/SUPPRESSMSGBOXES".into(),
                "/CLOSEAPPLICATIONS".into(),
                "/NORESTART".into()
            ]
        )
    );
    // off Windows an installer is only kept
    let r =
        vx_home::apply::apply("installer", Path::new("/x/setup.exe"), None, false, &spawn).unwrap();
    assert_eq!(r["result"], "downloaded");
    let failing =
        |_: &Path, _: &[&str]| -> std::io::Result<()> { Err(std::io::Error::other("nope")) };
    assert!(
        vx_home::apply::apply("installer", Path::new("/x/s.exe"), None, true, &failing)
            .unwrap_err()
            .message
            .contains("Could not start")
    );
}

#[test]
fn stale_staging_folders_are_cleaned() {
    let d = tempfile::tempdir().unwrap();
    let mut up = make(d.path(), &signed_site(manifest(), PAYLOAD));
    up.now = Box::new(|| vx_core::now() + 2.0 * 86400.0);
    let (old, fresh) = (up.dir.join("stage-old"), up.dir.join("keep-me"));
    std::fs::create_dir_all(&old).unwrap();
    std::fs::create_dir_all(&fresh).unwrap();
    up.cleanup(86400.0);
    assert!(!old.exists() && fresh.exists());
}

#[test]
fn a_shipped_build_ignores_environment_overrides() {
    let env = |k: &str| match k {
        "VORTEX_UPDATE_REPO" => Some("evil/repo".to_string()),
        "VORTEX_UPDATE_KEY" => Some("AAAA".to_string()),
        _ => None,
    };
    assert_eq!(
        release_identity(&env, false),
        ("evil/repo".into(), "AAAA".into())
    );
    assert_eq!(
        release_identity(&env, true),
        (
            vx_core::release_info::UPDATE_REPO.into(),
            vx_core::release_info::UPDATE_PUBLIC_KEY.into()
        )
    );
}

#[test]
fn the_pinned_key_is_the_one_releases_are_signed_for() {
    // the same 32 bytes as every earlier release, so a manifest signed for an installed copy verifies here too
    assert_eq!(
        vx_core::release_info::UPDATE_PUBLIC_KEY,
        "iTd8FgCbEXimze0Az/HGM6ZB/H3vlogAz6/GUTAfuvo="
    );
    let raw = base64::engine::general_purpose::STANDARD
        .decode(vx_core::release_info::UPDATE_PUBLIC_KEY)
        .unwrap();
    assert_eq!(raw.len(), 32);
}

#[test]
fn a_flatpak_copy_never_checks_or_installs() {
    let d = tempfile::tempdir().unwrap();
    let site = signed_site(manifest(), PAYLOAD);
    let mut up = make(d.path(), &site);
    up.flatpak = true;
    for s in [up.status(), up.check(true), up.check(false)] {
        assert_eq!(s["state"], "managed");
        assert_eq!(s["can_install"], false);
        assert!(s["message"].as_str().unwrap().contains("Flatpak"));
    }
    assert!(err(up.install(&task())).contains("Flatpak"));
    // a request or a staged download would have created the folder
    assert!(!d.path().join("updates").exists());
}

/// Installing runs on a plain task thread with no runtime entered; the real wire must work there.
#[test]
fn the_real_transport_works_outside_a_runtime() {
    use std::io::{Read, Write};
    let site = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let url = format!("http://{}/x", site.local_addr().unwrap());
    std::thread::spawn(move || {
        let (mut s, _) = site.accept().unwrap();
        let _ = s.read(&mut [0u8; 1024]);
        let _ = s.write_all(b"HTTP/1.1 200 OK\r\nContent-Length: 2\r\nConnection: close\r\n\r\nok");
    });
    let mut body = String::new();
    Http.get(&url)
        .unwrap()
        .body
        .read_to_string(&mut body)
        .unwrap();
    assert_eq!(body, "ok");
}
