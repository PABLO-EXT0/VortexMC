//! tests/test_horizon.py: signatures, install, prepare, launch and server, against the Python test suite's own fake
//! Horizon programs (scripts that follow the Launch API) and signed releases.

mod hz;

use hz::{fake::FakeServer, ok, Fx};
use serde_json::{json, Value};
use sha1::Digest;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use vx_horizon::release::{asset_name, ed25519_verify, release_id, signed_digest};
#[cfg(unix)]
use vx_horizon::Span;

/// The fake programs read FAKE_PREPARE from the environment, which is shared by every thread of this binary.
static SERIAL: Mutex<()> = Mutex::new(());

fn lock() -> std::sync::MutexGuard<'static, ()> {
    SERIAL.lock().unwrap_or_else(|e| e.into_inner())
}

const ASSET: &str = "horizon-linux-x86_64.tar.gz";
const TITLE: &str = "Nightly 2026-11-03 · abc1234";

/// `fakehorizon.publish`: a signed release on the fake server; returns its URL.
fn publish(server: &FakeServer, fx: &Fx, body: &[u8], seed: &[u8]) -> String {
    let sums = format!("{}  {ASSET}\n", hz::sha256(body));
    let mut message = b"horizon release nightly\n".to_vec();
    message.extend_from_slice(sums.as_bytes());
    let sig = format!("{}\n", hz::b64(&fx.sign(seed, &message)));
    server.file(&format!("/d/{ASSET}"), body);
    server.file("/d/SHA256SUMS", sums.as_bytes());
    server.file("/d/SHA256SUMS.sig", sig.as_bytes());
    let assets: Vec<Value> = [(ASSET, body.len()), ("SHA256SUMS", sums.len()), ("SHA256SUMS.sig", sig.len())]
        .iter()
        .map(|(n, l)| json!({"name": n, "size": l, "browser_download_url": format!("{}/d/{n}", server.base)}))
        .collect();
    server.file(
        "/release",
        json!({"tag_name": "nightly", "name": TITLE, "assets": assets})
            .to_string()
            .as_bytes(),
    );
    format!("{}/release", server.base)
}

/// The download site's copy of a Nightly: signed sums and `sdk.json`, no release description; returns its base URL.
#[cfg(unix)]
fn publish_mirror(server: &FakeServer, fx: &Fx, body: &[u8], seed: &[u8], date: &str) -> String {
    let sdk = json!({"build": {"date": date, "commit": "def5678".repeat(5)}}).to_string();
    let sums = format!(
        "{}  {ASSET}\n{}  sdk.json\n",
        hz::sha256(body),
        hz::sha256(sdk.as_bytes())
    );
    let mut message = b"horizon release nightly\n".to_vec();
    message.extend_from_slice(sums.as_bytes());
    let sig = format!("{}\n", hz::b64(&fx.sign(seed, &message)));
    server.file(&format!("/m/{ASSET}"), body);
    server.file("/m/sdk.json", sdk.as_bytes());
    server.file("/m/SHA256SUMS", sums.as_bytes());
    server.file("/m/SHA256SUMS.sig", sig.as_bytes());
    format!("{}/m", server.base)
}

const SEED: [u8; 32] = [7u8; 32];

struct Setup {
    dir: tempfile::TempDir,
    app: vx_shell::app::App,
    // off Unix no test reads these two: they are held so the fakes stay up
    #[cfg_attr(not(unix), allow(dead_code))]
    server: FakeServer,
    #[cfg_attr(not(unix), allow(dead_code))]
    fx: Fx,
    #[cfg(unix)]
    installs: Arc<Mutex<Vec<Value>>>,
    #[cfg(unix)]
    pin: String,
    _g: std::sync::MutexGuard<'static, ()>,
}

impl Setup {
    fn h(&self) -> &Arc<vx_horizon::runtime::Horizon> {
        &self.app.horizon.horizon
    }
    fn tmp(&self) -> PathBuf {
        self.dir.path().join("t")
    }
    #[cfg(unix)]
    fn task(&self) -> Arc<vx_core::tasks::Task> {
        vx_core::tasks::Task::detached("t", self.app.ctx.bus.clone())
    }
    #[cfg(unix)]
    fn install(&self) -> vx_core::VxResult<Value> {
        let t = self.task();
        self.h().install(&Span::whole(&t))
    }
    #[cfg(unix)]
    fn setup(&self) -> vx_core::VxResult<Value> {
        let t = self.task();
        self.h().setup(&Span::whole(&t))
    }
}

/// tests/test_horizon.py `setup`
fn setup() -> Option<Setup> {
    let g = lock();
    let fx = Fx::start()?;
    let server = FakeServer::start()?;
    let dir = tempfile::tempdir().unwrap();
    let app = hz::app(&dir.path().join("home"));
    let mut version: Value =
        serde_json::from_slice(&hz::unb64(&fx.attr("fakehorizon", "VERSION_JSON"))).unwrap();
    version["downloads"]["server"]["url"] = json!(format!("{}/server.jar", server.base));
    // json.dumps(version): Python's spacing, so the pin is the same hash Python computes
    let served = vx_core::pyjson::dumps(&version, vx_core::pyjson::Style::Default).into_bytes();
    server.file("/server.jar", b"server");
    server.file("/pin.json", &served);
    let pin = hex::encode(sha1::Sha1::digest(&served));
    let h = &app.horizon.horizon;
    fx.set("fakehorizon", "PIN", json!(pin));
    let body = fx.archive(json!({}));
    *h.release_url.lock().unwrap() = publish(&server, &fx, &body, &SEED);
    // nothing there until a test publishes it; never the real site
    *h.mirror_url.lock().unwrap() = format!("{}/m", server.base);
    *h.asset.lock().unwrap() = Some(ASSET.into());
    *h.pinned_json.lock().unwrap() = format!("{}/pin.json?{{sha1}}{{version}}", server.base);
    *h.keys.lock().unwrap() = vec![fx.public()];
    let installs: Arc<Mutex<Vec<Value>>> = Arc::default();
    let i2 = installs.clone();
    *h.install_game.lock().unwrap() = Some(Box::new(move |meta, _| {
        i2.lock().unwrap().push(meta.clone());
        Ok(())
    }));
    let java = dir.path().join("t").join("jdk").join("bin").join("java");
    *h.find_java.lock().unwrap() = Some(Box::new(move |_| {
        Some(json!({"path": java.to_string_lossy()}))
    }));
    Some(Setup {
        dir,
        app,
        server,
        fx,
        #[cfg(unix)]
        installs,
        #[cfg(unix)]
        pin,
        _g: g,
    })
}

macro_rules! setup {
    () => {
        match setup() {
            Some(s) => s,
            None => return,
        }
    };
}

// --- signatures ---
#[test]
fn ed25519_rfc8032_vectors() {
    let pubk =
        hex::decode("d75a980182b10ab7d54bfed3c964073a0ee172f3daa62325af021a68f707511a").unwrap();
    let sig = hex::decode("e5564300c360ac729086e2cc806e828a84877f1eb8e5d974d873e065224901555fb8821590a33bacc61e39701cf9b46bd25bf5f0595bbe24655141438e7a100b").unwrap();
    assert!(ed25519_verify(&pubk, b"", &sig));
    assert!(!ed25519_verify(&pubk, b"x", &sig));
    let mut bad = sig.clone();
    *bad.last_mut().unwrap() = 0;
    assert!(!ed25519_verify(&pubk, b"", &bad));
    let pub2 =
        hex::decode("3d4017c3e843895a92b70aa74d1b7ebc9c982ccf2ec4968cc0cd55f12af4660c").unwrap();
    let sig2 = hex::decode("92a009a9f0d4cab8720e820b5f642540a2b27b5416503f8fb3762223ebdb69da085ac1e43e15996e458f3613d0f11d8c387b2eaeb4302aeeb00d291612bb0c00").unwrap();
    assert!(ed25519_verify(&pub2, b"\x72", &sig2));
}

#[test]
fn the_built_in_release_key_decodes_to_a_point() {
    let raw = vx_horizon::release::b64(vx_horizon::release::RELEASE_KEYS[0]).unwrap();
    assert!(vx_horizon::release::is_point(&raw));
}

#[test]
fn signed_digest_refuses_wrong_key_and_other_tag() {
    let Some(fx) = Fx::start() else { return };
    let public = vec![fx.public()];
    let sums = format!("{}  a.zip\n", "ab".repeat(32));
    let msg = |tag: &str| [tag.as_bytes(), sums.as_bytes()].concat();
    let good = hz::b64(&fx.sign(&SEED, &msg("horizon release nightly\n")));
    assert_eq!(
        signed_digest(sums.as_bytes(), good.as_bytes(), "a.zip", &public).unwrap(),
        "ab".repeat(32)
    );
    for sig in [
        hz::b64(&fx.sign(&[9u8; 32], &msg("horizon release nightly\n"))),
        hz::b64(&fx.sign(&SEED, &msg("horizon release v1\n"))),
        "not base64!".into(),
    ] {
        let e = signed_digest(sums.as_bytes(), sig.as_bytes(), "a.zip", &public).unwrap_err();
        assert!(e.message.contains("not signed"), "{}", e.message);
    }
    let e = signed_digest(sums.as_bytes(), good.as_bytes(), "b.zip", &public).unwrap_err();
    assert!(e.message.contains("do not list"));
}

#[test]
fn asset_names_and_release_ids() {
    assert_eq!(
        asset_name("win32", "AMD64"),
        Some("horizon-windows-x64.zip")
    );
    assert_eq!(
        asset_name("linux", "x86_64"),
        Some("horizon-linux-x86_64.tar.gz")
    );
    assert_eq!(
        asset_name("darwin", "arm64"),
        Some("horizon-macos-arm64.zip")
    );
    assert_eq!(
        asset_name("darwin", "x86_64"),
        Some("horizon-macos-x64.zip")
    );
    assert_eq!(asset_name("linux", "aarch64"), None);
    assert_eq!(
        release_id("Nightly 2026-10-28 · 0c02067", &"f".repeat(64)),
        "nightly-2026-10-28-0c02067"
    );
    assert_eq!(
        release_id("something else", &"f".repeat(64)),
        "nightly-ffffffffffff"
    );
}

// --- install ---
#[cfg(unix)]
#[test]
fn install_reads_pins_from_the_build() {
    let s = setup!();
    let build = s.install().unwrap();
    assert_eq!(build["id"], "nightly-2026-11-03-abc1234");
    assert_eq!(
        (
            build["minecraft"].clone(),
            build["java_major"].clone(),
            build["launch_api"].clone()
        ),
        (json!("26.3"), json!(25), json!("0.1.0"))
    );
    let status = s.h().status();
    assert_eq!(status["step"], "prepare");
    assert_eq!(status["minecraft"], "26.3");
    let leftovers = std::fs::read_dir(&s.h().tmp)
        .map(|r| {
            r.flatten()
                .filter(|e| e.file_name().to_string_lossy().starts_with("horizon-"))
                .count()
        })
        .unwrap_or(0);
    assert_eq!(leftovers, 0);
    assert_eq!(s.install().unwrap()["id"], build["id"]); // already there: nothing downloaded twice
    assert_eq!(s.server.hits(&format!("/d/{ASSET}")), 1);
}

#[cfg(unix)]
#[test]
fn install_refuses_tampered_archive_and_unsigned_release() {
    let s = setup!();
    s.server.file(
        &format!("/d/{ASSET}"),
        &s.fx.archive(json!({"api": "0.1.1"})),
    ); // differs from the signed sums
    assert!(s.install().is_err());
    assert!(s.h().builds().is_empty());
    let body = s.fx.archive(json!({}));
    *s.h().release_url.lock().unwrap() = publish(&s.server, &s.fx, &body, &[1u8; 32]);
    assert!(s.install().unwrap_err().message.contains("not signed"));
    // the same release without its signature file
    let sums = format!("{}  {ASSET}\n", hz::sha256(&body));
    let assets = json!([{"name": ASSET, "size": body.len(), "browser_download_url": format!("{}/d/{ASSET}", s.server.base)},
                        {"name": "SHA256SUMS", "size": sums.len(), "browser_download_url": format!("{}/d/SHA256SUMS", s.server.base)}]);
    s.server.file(
        "/release",
        json!({"tag_name": "nightly", "name": TITLE, "assets": assets})
            .to_string()
            .as_bytes(),
    );
    assert!(s
        .install()
        .unwrap_err()
        .message
        .contains("no signed checksums"));
}

#[cfg(unix)]
#[test]
fn install_refuses_builds_it_cannot_drive() {
    let s = setup!();
    for (kw, message) in [
        (json!({"api": "0.2.0"}), "Launch API 0.2.0"),
        (json!({"client_options": ["--resources"]}), "lacks options"),
    ] {
        let body = s.fx.archive(kw);
        *s.h().release_url.lock().unwrap() = publish(&s.server, &s.fx, &body, &SEED);
        let e = s.install().unwrap_err();
        assert!(e.message.contains(message), "{}", e.message);
        assert!(s.h().builds().is_empty());
    }
}

// --- the download site as fallback ---
#[cfg(unix)]
#[test]
fn the_mirror_is_asked_only_when_github_fails() {
    let s = setup!();
    let body = s.fx.archive(json!({}));
    let github = s.h().release_url.lock().unwrap().clone();
    *s.h().mirror_url.lock().unwrap() =
        publish_mirror(&s.server, &s.fx, &body, &SEED, "2026-11-04");
    assert_eq!(s.h().latest().unwrap().id, "nightly-2026-11-03-abc1234");
    assert_eq!(s.server.hits("/m/SHA256SUMS"), 0);

    *s.h().release_url.lock().unwrap() = format!("{}/gone", s.server.base);
    assert_eq!(s.install().unwrap()["id"], "nightly-2026-11-04-def5678");
    assert_eq!(s.server.hits(&format!("/m/{ASSET}")), 1);

    // GitHub is back: it is used again without anything being reset
    *s.h().release_url.lock().unwrap() = github;
    assert_eq!(s.h().latest().unwrap().id, "nightly-2026-11-03-abc1234");
}

#[cfg(unix)]
#[test]
fn the_mirror_is_held_to_the_same_key_and_never_goes_back() {
    let s = setup!();
    let body = s.fx.archive(json!({}));
    s.install().unwrap(); // 2026-11-03, from GitHub
    *s.h().release_url.lock().unwrap() = format!("{}/gone", s.server.base);
    // no mirror either: GitHub's failure is the one reported
    let e = s.h().latest().unwrap_err();
    assert!(e.is_network(), "{}", e.message);
    publish_mirror(&s.server, &s.fx, &body, &[1u8; 32], "2026-11-04");
    assert!(s.h().latest().unwrap_err().message.contains("not signed"));
    publish_mirror(&s.server, &s.fx, &body, &SEED, "2026-11-02");
    assert!(s.h().latest().unwrap_err().is_network());
    publish_mirror(&s.server, &s.fx, &body, &SEED, "2026-11-04");
    s.server.file("/m/sdk.json", b"{}");
    assert!(s
        .h()
        .latest()
        .unwrap_err()
        .message
        .contains("does not match"));
}

// --- prepare ---
#[cfg(unix)]
fn prepare_argv(s: &Setup) -> Vec<String> {
    let build = s.h().build("").unwrap();
    let text = std::fs::read_to_string(
        s.h()
            .build_dir(build["id"].as_str().unwrap())
            .unwrap()
            .join("prepare.argv"),
    )
    .unwrap();
    text.lines()
        .filter(|l| l.contains("--prepare"))
        .map(|l| serde_json::from_str(l).unwrap())
        .next()
        .unwrap()
}

#[cfg(unix)]
fn after<'a>(argv: &'a [String], flag: &str) -> &'a str {
    &argv[argv.iter().position(|a| a == flag).unwrap() + 1]
}

#[cfg(unix)]
#[test]
fn setup_is_one_step_and_uses_the_builds_pinned_json() {
    let s = setup!();
    let build = s.setup().unwrap();
    assert_eq!(build["prepared"], true);
    assert_eq!(s.h().status()["step"], "ready");
    assert_eq!(s.installs.lock().unwrap()[0]["id"], "26.3");
    let argv = prepare_argv(&s);
    let pinned = after(&argv, "--version-json");
    assert!(pinned.ends_with(&format!("26.3-{}.json", s.pin)));
    assert_eq!(
        hex::encode(sha1::Sha1::digest(std::fs::read(pinned).unwrap())),
        s.pin
    );
    assert_eq!(
        after(&argv, "--server-jar"),
        s.h().server_jar("26.3").unwrap().to_string_lossy()
    );
    assert_eq!(
        after(&argv, "--java-home"),
        s.tmp().join("jdk").to_string_lossy()
    );
    assert_eq!(after(&argv, "--progress"), "json");
    assert!(argv.contains(&"--complete".into()) && argv.contains(&"--assets-dir".into()));
    assert_eq!(
        std::fs::read(s.h().server_jar("26.3").unwrap()).unwrap(),
        b"server"
    );
    s.setup().unwrap(); // already current: no second preparation
    assert_eq!(s.installs.lock().unwrap().len(), 1);
}

#[cfg(unix)]
#[test]
fn setup_refuses_a_version_file_with_the_wrong_hash() {
    let s = setup!();
    s.server.file("/pin.json", b"{}");
    assert!(s.setup().unwrap_err().message.contains("wrong checksum"));
    assert_eq!(s.h().status()["step"], "prepare");
}

#[cfg(unix)]
#[test]
fn prepare_failure_shows_the_preparers_reason() {
    let s = setup!();
    s.install().unwrap();
    std::env::set_var("FAKE_PREPARE", "fail");
    let t = s.task();
    let r = s.h().prepare(&Span::whole(&t), "");
    std::env::remove_var("FAKE_PREPARE");
    assert!(r.unwrap_err().message.contains("pin mismatch"));
    assert_eq!(s.h().status()["step"], "prepare");
}

#[cfg(unix)]
#[test]
fn prepare_can_be_cancelled() {
    let s = setup!();
    s.install().unwrap();
    std::env::set_var("FAKE_PREPARE", "slow");
    let h = s.h().clone();
    let task = s
        .app
        .ctx
        .tasks
        .start("p", true, move |t| h.prepare(&Span::whole(t), ""));
    std::thread::sleep(std::time::Duration::from_millis(600));
    s.app.ctx.tasks.cancel(&task.id, "").unwrap();
    let done = hz::wait(&s.app, &task.to_value());
    std::env::remove_var("FAKE_PREPARE");
    assert_eq!(done.state(), "cancelled");
}

#[test]
fn a_republished_asset_index_of_the_same_size_is_replaced() {
    let Some(server) = FakeServer::start() else {
        return;
    };
    let dir = tempfile::tempdir().unwrap();
    let app = hz::app(&dir.path().join("home"));
    let old = br#"{"objects": {"a": 1}}"#;
    let index = app.launch.mojang.assets_dir.join("indexes").join("34.json");
    std::fs::create_dir_all(index.parent().unwrap()).unwrap();
    std::fs::write(&index, old).unwrap();
    let body = format!("{:<width$}", r#"{"objects": {}}"#, width = old.len());
    assert_eq!(body.len(), old.len());
    server.file("/34.json", body.as_bytes());
    let meta = json!({"id": "26.3", "assetIndex": {"id": "34", "url": format!("{}/34.json", server.base), "size": body.len(), "sha1": hex::encode(sha1::Sha1::digest(body.as_bytes()))}});
    app.launch
        .mojang
        .install_assets(&meta, &app.ctx.paths.root, None, (0.0, 1.0))
        .unwrap();
    assert_eq!(std::fs::read(&index).unwrap(), body.as_bytes());
}

// --- launch ---
#[cfg(unix)]
fn run_game(s: &Setup, iid: &str) -> String {
    ok(&s.app, "launch_instance", json!([iid]));
    for _ in 0..400 {
        let state = s.app.launch.launcher.state(iid);
        if state != "preparing" && state != "running" {
            return state.to_string();
        }
        std::thread::sleep(std::time::Duration::from_millis(25));
    }
    panic!("game never ended");
}

#[cfg(unix)]
fn console(s: &Setup, iid: &str) -> Vec<String> {
    s.app
        .launch
        .launcher
        .console(iid, 0)
        .iter()
        .map(|e| e["text"].as_str().unwrap_or("").to_string())
        .collect()
}

#[cfg(unix)]
#[test]
fn instance_launches_with_listed_options_only() {
    let s = setup!();
    s.setup().unwrap();
    s.app.accounts.accounts.add_offline("Steve").unwrap();
    let made = ok(
        &s.app,
        "create_instance",
        json!([{"type": "horizon", "name": "H"}]),
    );
    assert_eq!(
        (
            made["type"].clone(),
            made["mc_version"].clone(),
            made["horizon_build"].clone()
        ),
        (json!("horizon"), json!("26.3"), json!(""))
    );
    let iid = made["id"].as_str().unwrap().to_string();
    ok(
        &s.app,
        "update_instance",
        json!([iid, {"width": 800, "height": 600}]),
    );
    assert_eq!(run_game(&s, &iid), "stopped");
    let build = s.h().build("").unwrap();
    let dir = s.h().build_dir(build["id"].as_str().unwrap()).unwrap();
    let last = std::fs::read_to_string(dir.join("client.argv"))
        .unwrap()
        .lines()
        .last()
        .unwrap()
        .to_string();
    let argv: Vec<String> = serde_json::from_str(&last).unwrap();
    let folder = s.app.launch.instances.game_dir(&iid).unwrap();
    let f = folder.to_string_lossy().to_string();
    let res = s
        .h()
        .prepared_dir(build["id"].as_str().unwrap())
        .unwrap()
        .to_string_lossy()
        .to_string();
    assert_eq!(
        argv,
        vec![
            "--resources",
            &res,
            "--game-dir",
            &f,
            "--home",
            &f,
            "--width",
            "800",
            "--height",
            "600"
        ]
    );
    assert_eq!(
        std::fs::read_to_string(folder.join("horizon-player.txt")).unwrap(),
        "name:Steve\n"
    );
    let text = console(&s, &iid);
    assert!(
        text.iter().any(|t| t.contains("hello from horizon"))
            && text.iter().any(|t| t.contains("offline"))
    );
}

/// A signed-in session goes to the game on stdin and is never on the command line; the console masks it.
#[cfg(unix)]
#[test]
fn session_goes_over_stdin_never_argv() {
    let s = setup!();
    s.setup().unwrap();
    let account = json!({"name": "Alex"});
    let made = ok(&s.app, "create_instance", json!([{"type": "horizon"}]));
    let iid = made["id"].as_str().unwrap();
    let game = s.app.launch.instances.game_dir(iid).unwrap();
    let instance = s.app.launch.instances.get(iid).unwrap();
    let session = json!({"access_token": "SECRET", "name": "Alex", "uuid": "a".repeat(32)});
    let plan = s
        .h()
        .plan(&instance, &account, &game, Some(&session), &json!({}))
        .unwrap();
    assert!(plan.command.contains(&"--session-stdin".to_string()));
    assert!(!plan.command.join(" ").contains("SECRET"));
    assert!(String::from_utf8(plan.stdin.clone().unwrap())
        .unwrap()
        .contains("SECRET"));
    assert!(plan.env.is_none() && !game.join("horizon-player.txt").exists());
    // the console of a game that prints it shows the mask, never the token
    let session_obj =
        vx_game::launch::gameproc::GameSession::new(iid, s.app.ctx.bus.clone(), Box::new(|_| {}));
    session_obj.secrets.lock().unwrap().push("SECRET".into());
    session_obj
        .attach(&plan.command, &plan.cwd, plan.stdin, &[])
        .unwrap();
    assert!(session_obj.wait_ended(std::time::Duration::from_secs(20)));
    let text = session_obj
        .lines(0)
        .iter()
        .map(|e| e["text"].as_str().unwrap_or("").to_string())
        .collect::<Vec<_>>()
        .join(" ");
    assert!(text.contains("***") && !text.contains("SECRET"), "{text}");
}

#[test]
fn play_before_setup_is_a_setup_error_not_a_crash() {
    let s = setup!();
    s.app.accounts.accounts.add_offline("Steve").unwrap();
    let made = ok(&s.app, "create_instance", json!([{"type": "horizon"}]));
    let iid = made["id"].as_str().unwrap();
    let res = hz::call(&s.app, "launch_instance", json!([iid]));
    assert_eq!(res["ok"], false);
    assert_eq!(res["error"]["code"], "horizon_setup");
    assert_eq!(s.app.launch.launcher.state(iid), "idle");
}

#[cfg(unix)]
#[test]
fn crash_exit_is_explained() {
    let s = setup!();
    s.setup().unwrap();
    s.app.accounts.accounts.add_offline("Steve").unwrap();
    let made = ok(&s.app, "create_instance", json!([{"type": "horizon"}]));
    let iid = made["id"].as_str().unwrap();
    std::fs::write(
        s.app
            .launch
            .instances
            .game_dir(iid)
            .unwrap()
            .join("exit-code"),
        "101",
    )
    .unwrap();
    assert_eq!(run_game(&s, iid), "crashed");
    let text = console(&s, iid).join("\n");
    assert!(
        text.contains("crash report saved to /x/crash.txt") && text.contains("crash report's path"),
        "{text}"
    );
    assert!(vx_horizon::runtime::exit_hint(0).is_none());
    assert!(vx_horizon::runtime::exit_hint(2)
        .unwrap()
        .contains("VortexMC bug"));
}

#[test]
fn mods_list_only_horizon_content_mods() {
    let s = setup!();
    let folder = s.tmp().join("g").join("horizon-mods");
    std::fs::create_dir_all(folder.join("pack")).unwrap();
    std::fs::write(folder.join("pack").join("horizon-mod.toml"), "").unwrap();
    std::fs::write(folder.join("a.hmod"), "").unwrap();
    std::fs::write(folder.join("b.jar"), "").unwrap();
    assert_eq!(s.h().mods(&s.tmp().join("g")), vec!["a.hmod", "pack"]);
}

// --- server ---
#[cfg(unix)]
const SERVER: &str = r#"#!/usr/bin/env python3
import json, sys
from pathlib import Path
args = sys.argv[3:]
folder = Path(sys.argv[2])
with (folder / "calls").open("a") as f:
    f.write(json.dumps(args) + "\n")
if args[0] == "init":
    (folder / "server.toml").write_text("")
elif args[:2] == ["status", "--json"]:
    print(json.dumps({"phase": "running", "game": {"tps": 20.0}}))
elif args[0] == "logs":
    print("line one")
elif args[0] == "cmd":
    print("ran")
elif args[0] == "stop":
    print("no server is running", file=sys.stderr); sys.exit(1)
"#;

#[cfg(unix)]
#[test]
fn server_lifecycle() {
    let s = setup!();
    s.setup().unwrap();
    let build = s.h().build("").unwrap();
    let id = build["id"].as_str().unwrap();
    hz::script(&s.h().program(id, "horizon-server").unwrap(), SERVER);
    let srv = &s.app.horizon.server;
    assert_eq!(
        srv.status().unwrap(),
        json!({"available": true, "configured": false, "phase": "stopped", "tps": null})
    );
    assert!(srv
        .setup(false, "w", 25565, false)
        .unwrap_err()
        .message
        .contains("EULA"));
    assert_eq!(
        srv.setup(true, "../w", 25565, false).unwrap_err().code,
        "validation"
    );
    assert_eq!(
        srv.setup(true, "My World", 25570, true).unwrap()["phase"],
        "running"
    );
    let calls: Vec<Value> = std::fs::read_to_string(srv.folder.join("calls"))
        .unwrap()
        .lines()
        .map(|l| serde_json::from_str(l).unwrap())
        .collect();
    assert_eq!(
        calls[0],
        json!([
            "init",
            "--eula",
            "--yes",
            "--world",
            "My World",
            "--port",
            "25570",
            "--offline"
        ])
    );
    assert_eq!(
        calls[1],
        json!([
            "config",
            "set",
            format!(
                "engine.resources={}",
                s.h().prepared_dir(id).unwrap().to_string_lossy()
            )
        ])
    );
    assert_eq!(srv.logs().unwrap(), vec!["line one"]);
    assert_eq!(srv.command("/say hi").unwrap().trim(), "ran");
    assert!(srv
        .stop()
        .unwrap_err()
        .message
        .contains("no server is running"));
}

#[test]
fn server_status_before_install() {
    let s = setup!();
    assert_eq!(s.app.horizon.server.status().unwrap()["available"], false);
}

// --- tests/test_horizon_skins.py: what the game's environment gets for an offline name, an Ely.by name, a session ---
#[cfg(unix)]
fn client_env(s: &Setup) -> Value {
    let dir = s
        .h()
        .build_dir(s.h().build("").unwrap()["id"].as_str().unwrap())
        .unwrap();
    serde_json::from_str(&std::fs::read_to_string(dir.join("client.env")).unwrap()).unwrap()
}

#[cfg(unix)]
fn skin_png(s: &Setup) -> Vec<u8> {
    hz::unb64(&s.fx.call("fakeely", "png", json!([]), json!({})))
}

#[cfg(unix)]
#[test]
fn an_offline_name_hands_its_skin_to_horizon() {
    let s = setup!();
    s.setup().unwrap();
    s.app.accounts.accounts.add_offline("Steve").unwrap();
    let steve = s.app.accounts.accounts.active().unwrap()["id"]
        .as_str()
        .unwrap()
        .to_string();
    let made = ok(&s.app, "create_instance", json!([{"type": "horizon"}]));
    let iid = made["id"].as_str().unwrap().to_string();
    assert_eq!(run_game(&s, &iid), "stopped");
    assert_eq!(client_env(&s), json!({})); // no custom skin: nothing is passed
    ok(
        &s.app,
        "upload_skin",
        json!([steve, hz::b64(&skin_png(&s)), "slim"]),
    );
    assert_eq!(run_game(&s, &iid), "stopped");
    let file = s
        .app
        .ctx
        .paths
        .root
        .join("skins_local")
        .join(format!("{steve}.png"));
    assert_eq!(
        client_env(&s),
        json!({"HORIZON_OFFLINE_SKIN": file.to_string_lossy(), "HORIZON_OFFLINE_SKIN_MODEL": "slim"})
    );
    assert_eq!(std::fs::read(&file).unwrap(), skin_png(&s));
    let dir = s
        .h()
        .build_dir(s.h().build("").unwrap()["id"].as_str().unwrap())
        .unwrap();
    let argv = std::fs::read_to_string(dir.join("client.argv"))
        .unwrap()
        .lines()
        .last()
        .unwrap()
        .to_lowercase();
    assert!(!argv.contains("skin")); // an environment hand-over, never an option Horizon did not list
    assert!(console(&s, &iid)
        .join(" ")
        .contains("Offline skin handed to Horizon"));
    // test_skin_override.py: an enabled skin mod wins, so nothing about the launcher's skin reaches the game
    let mods = s.app.launch.instances.game_dir(&iid).unwrap().join("mods");
    std::fs::create_dir_all(&mods).unwrap();
    let mut jar = zip::ZipWriter::new(std::fs::File::create(mods.join("csl.jar")).unwrap());
    jar.start_file("fabric.mod.json", zip::write::SimpleFileOptions::default())
        .unwrap();
    std::io::Write::write_all(
        &mut jar,
        br#"{"schemaVersion":1,"id":"customskinloader","version":"1","name":"CustomSkinLoader"}"#,
    )
    .unwrap();
    jar.finish().unwrap();
    assert_eq!(run_game(&s, &iid), "stopped");
    assert_eq!(client_env(&s), json!({}));
    assert!(console(&s, &iid)
        .join(" ")
        .contains("CustomSkinLoader is installed: its skin is used instead"));
}

#[cfg(unix)]
#[test]
fn an_ely_by_name_plays_offline_in_horizon_with_its_ely_by_skin() {
    let s = setup!();
    s.setup().unwrap();
    let fields = json!({"name": "ElySteve", "uuid": "e".repeat(32), "needs_login": false});
    let ely = s
        .app
        .accounts
        .accounts
        .save_signed_in("elyby", fields.as_object().unwrap(), true)
        .unwrap();
    let eid = ely["id"].as_str().unwrap().to_string();
    let folder = s.app.ctx.paths.root.join("skins_ely");
    std::fs::create_dir_all(&folder).unwrap();
    std::fs::write(folder.join(format!("{eid}.png")), skin_png(&s)).unwrap();
    let mark = format!(
        "ely:{}",
        &hex::encode(sha1::Sha1::digest(skin_png(&s)))[..12]
    );
    let patch = json!({"skin_url": mark, "variant": "classic"});
    s.app
        .accounts
        .accounts
        .update(&eid, patch.as_object().unwrap())
        .unwrap();
    let made = ok(&s.app, "create_instance", json!([{"type": "horizon"}]));
    let iid = made["id"].as_str().unwrap().to_string();
    assert_eq!(run_game(&s, &iid), "stopped");
    let env = client_env(&s);
    assert_eq!(
        env["HORIZON_OFFLINE_SKIN"],
        folder.join(format!("{eid}.png")).to_string_lossy().as_ref()
    );
    assert_eq!(env["HORIZON_OFFLINE_SKIN_MODEL"], "classic");
    // Horizon has no Ely.by sign-in: it plays under the name
    assert_eq!(
        std::fs::read_to_string(
            s.app
                .launch
                .instances
                .game_dir(&iid)
                .unwrap()
                .join("horizon-player.txt")
        )
        .unwrap(),
        "name:ElySteve\n"
    );
    let dir = s
        .h()
        .build_dir(s.h().build("").unwrap()["id"].as_str().unwrap())
        .unwrap();
    let argv = std::fs::read_to_string(dir.join("client.argv")).unwrap();
    assert!(!argv.contains("--session-stdin") && !argv.contains("ELYTOKEN"));
}

/// A signed-in session brings its own skin: with a session, nothing about the launcher's skin reaches the game.
#[cfg(unix)]
#[test]
fn a_session_brings_its_own_skin_so_nothing_is_handed_over() {
    let s = setup!();
    s.setup().unwrap();
    let made = ok(&s.app, "create_instance", json!([{"type": "horizon"}]));
    let iid = made["id"].as_str().unwrap();
    let instance = s.app.launch.instances.get(iid).unwrap();
    let game = s.app.launch.instances.game_dir(iid).unwrap();
    let look = json!({"skin": "/s.png", "model": "slim", "cape": "/c.png"});
    let plan = s
        .h()
        .plan(
            &instance,
            &json!({"name": "Alex"}),
            &game,
            Some(&json!({"access_token": "T"})),
            &look,
        )
        .unwrap();
    assert!(plan.stdin.is_some() && plan.env.is_none());
}

#[test]
fn horizon_env_carries_a_cape_with_or_without_a_skin() {
    use vx_horizon::runtime::offline_skin_env;
    let m = |pairs: &[(&str, &str)]| {
        pairs
            .iter()
            .map(|(k, v)| (k.to_string(), v.to_string()))
            .collect::<std::collections::HashMap<_, _>>()
    };
    assert_eq!(
        offline_skin_env(&json!({"skin": "/s.png", "model": "slim", "cape": "/c.png"})),
        m(&[
            ("HORIZON_OFFLINE_SKIN", "/s.png"),
            ("HORIZON_OFFLINE_SKIN_MODEL", "slim"),
            ("HORIZON_OFFLINE_CAPE", "/c.png")
        ])
    );
    assert_eq!(
        offline_skin_env(&json!({"skin": "", "model": "classic", "cape": "/c.png"})),
        m(&[("HORIZON_OFFLINE_CAPE", "/c.png")])
    );
    assert!(offline_skin_env(&json!({})).is_empty() && offline_skin_env(&Value::Null).is_empty());
}

#[cfg(unix)]
#[test]
fn a_cape_alone_and_with_a_skin_reaches_a_running_horizon() {
    let s = setup!();
    s.setup().unwrap();
    s.app.accounts.accounts.add_offline("Capey").unwrap();
    let aid = s.app.accounts.accounts.active().unwrap()["id"]
        .as_str()
        .unwrap()
        .to_string();
    let cape = hz::unb64(&s.fx.call("fakeely", "png", json!([64, 32]), json!({})));
    s.app
        .accounts
        .skins
        .local
        .set_cape_png(&aid, Some("mojang"), Some(&cape))
        .unwrap();
    let made = ok(&s.app, "create_instance", json!([{"type": "horizon"}]));
    let iid = made["id"].as_str().unwrap().to_string();
    assert_eq!(run_game(&s, &iid), "stopped");
    let root = s.app.ctx.paths.root.join("skins_local");
    assert_eq!(
        client_env(&s),
        json!({"HORIZON_OFFLINE_CAPE": root.join(format!("{aid}.cape.png")).to_string_lossy()})
    );
    ok(
        &s.app,
        "upload_skin",
        json!([aid, hz::b64(&skin_png(&s)), "classic"]),
    );
    assert_eq!(run_game(&s, &iid), "stopped");
    let mut keys: Vec<String> = client_env(&s)
        .as_object()
        .unwrap()
        .keys()
        .cloned()
        .collect();
    keys.sort();
    assert_eq!(
        keys,
        vec![
            "HORIZON_OFFLINE_CAPE",
            "HORIZON_OFFLINE_SKIN",
            "HORIZON_OFFLINE_SKIN_MODEL"
        ]
    );
}
