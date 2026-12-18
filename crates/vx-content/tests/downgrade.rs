//! Switching a mod to an older build of the same project (the Change version picker) must leave the older jar installed
//! and remove the newer one.
mod contentfx;
use contentfx::*;
use serde_json::{json, Value};
use std::collections::HashMap;
use std::io::{Read, Write};
use std::net::TcpListener;
use std::path::PathBuf;
use std::sync::Arc;
use vx_content::content::modrinth;
use vx_content::content::source::Source;
use vx_content::content::Content;
use vx_core::events::EventBus;
use vx_core::paths::Paths;
use vx_core::tasks::Task;
use vx_core::VxResult;
use vx_game::instances::Instances;
use vx_net::downloader::Downloader;

const PID: &str = "alphamod";
const OLD: &str = "vold0001";
const NEW: &str = "vnew0002";

/// Serves `files` (path -> bytes) over HTTP/1.1 on localhost; returns the base url.
fn serve(files: HashMap<String, Vec<u8>>) -> String {
    let l = TcpListener::bind("127.0.0.1:0").unwrap();
    let base = format!("http://{}", l.local_addr().unwrap());
    std::thread::spawn(move || {
        for c in l.incoming().flatten() {
            let mut c = c;
            let _ = c.set_read_timeout(Some(std::time::Duration::from_secs(2)));
            let mut buf = [0u8; 4096];
            let n = c.read(&mut buf).unwrap_or(0);
            let req = String::from_utf8_lossy(&buf[..n]).to_string();
            let path = req.split_whitespace().nth(1).unwrap_or("").to_string();
            let (status, body) = match files.get(&path) {
                Some(b) => ("200 OK", b.clone()),
                None => ("404 Not Found", Vec::new()),
            };
            let head = format!(
                "HTTP/1.1 {status}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                body.len()
            );
            let _ = c.write_all(head.as_bytes());
            let _ = c.write_all(&body);
        }
    });
    base
}

/// A Modrinth-shaped site with two builds of one project; the newer one is listed first.
struct FakeModrinth {
    raw: Vec<Value>,
}

impl Source for FakeModrinth {
    fn search(
        &self,
        _: &str,
        _: &str,
        _: &str,
        _: &[String],
        _: &str,
        _: &str,
        _: i64,
        _: i64,
    ) -> VxResult<(Vec<Value>, i64, bool)> {
        Ok((vec![], 0, false))
    }
    fn versions(&self, _: &str, mc: &str, loaders: &[String]) -> VxResult<Vec<Value>> {
        Ok(self
            .raw
            .iter()
            .map(modrinth::version)
            .filter(|v| vx_content::content::types::version_compatible(v, mc, loaders))
            .collect())
    }
    fn version(&self, _: &str, version_id: &str) -> VxResult<Value> {
        self.raw
            .iter()
            .find(|v| v["id"] == version_id)
            .map(modrinth::version)
            .ok_or_else(|| vx_core::VxError::not_found("no such version"))
    }
    fn titles(&self, ids: &[String]) -> VxResult<HashMap<String, String>> {
        Ok(ids
            .iter()
            .map(|i| (i.clone(), "Alpha".to_string()))
            .collect())
    }
    fn categories(&self, _: &str) -> VxResult<Vec<Value>> {
        Ok(vec![])
    }
}

struct Fixture {
    _tmp: tempfile::TempDir,
    content: Content,
    iid: String,
    game: PathBuf,
    task: Arc<Task>,
}

fn fixture(raw: Vec<Value>) -> Fixture {
    let tmp = tempfile::tempdir().unwrap();
    let paths = Arc::new(Paths::new(tmp.path().join("home")));
    paths.ensure().unwrap();
    let instances = Arc::new(Instances::new(paths.instances_dir()));
    let inst = make_instance(&instances, "Downgrade", "fabric", "vanilla", "1.21.1");
    let iid = inst["id"].as_str().unwrap().to_string();
    let game = instances.game_dir(&iid).unwrap();
    let dl = Arc::new(Downloader::new(Arc::new(|| 1), None, None));
    let site: Arc<dyn Source> = Arc::new(FakeModrinth { raw });
    let content = Content::new(
        paths,
        dl,
        instances.clone(),
        Arc::new(|_: &str| false),
        Arc::new(|| None),
        site.clone(),
        site,
        Arc::new(|_: &str| true),
    );
    Fixture {
        _tmp: tmp,
        content,
        iid,
        game,
        task: Task::detached("test", EventBus::new()),
    }
}

#[test]
fn switching_to_an_older_build_replaces_the_newer_jar() {
    let old_body = jar();
    let new_body = lib();
    vx_net::hosts::allow_loopback_for_tests(true);
    let mut served: HashMap<String, Vec<u8>> = HashMap::new();
    served.insert("/cdn/alpha-1.0.0.jar".into(), old_body.clone());
    served.insert("/cdn/alpha-2.0.0.jar".into(), new_body.clone());
    let base = serve(served);

    let mut old = mver(OLD, PID, "1.0.0", &base);
    old.date = "2026-01-01T00:00:00Z";
    old.filename = Some("alpha-1.0.0.jar");
    old.body = old_body.clone();
    let mut new = mver(NEW, PID, "2.0.0", &base);
    new.date = "2026-02-01T00:00:00Z";
    new.filename = Some("alpha-2.0.0.jar");
    new.body = new_body.clone();
    let raw = vec![new.json(), old.json()];

    let fx = fixture(raw);
    // install the newer build first, as the mod list shows it
    fx.content
        .install(
            &fx.iid, "modrinth", PID, "mod", NEW, "", false, &fx.task, "",
        )
        .expect("installing the newer build");
    assert!(fx.game.join("mods/alpha-2.0.0.jar").is_file());

    // then switch to the older build, as the Change version picker does (force = false)
    fx.content
        .install(
            &fx.iid,
            "modrinth",
            PID,
            "mod",
            OLD,
            "",
            false,
            &fx.task,
            "Changed version",
        )
        .expect("switching to the older build");

    assert!(
        fx.game.join("mods/alpha-1.0.0.jar").is_file(),
        "the older jar must be installed"
    );
    assert!(
        !fx.game.join("mods/alpha-2.0.0.jar").exists(),
        "the newer jar must be removed"
    );
}

fn two_builds(old_name: &str, new_name: &str) -> Vec<Value> {
    vx_net::hosts::allow_loopback_for_tests(true);
    // same file name, different bodies: each build gets its own URL path on the local server
    let mut served: HashMap<String, Vec<u8>> = HashMap::new();
    served.insert(format!("/old/{old_name}"), jar());
    served.insert(format!("/new/{new_name}"), lib());
    let base = serve(served);
    let mut old = mver(OLD, PID, "1.0.0", &base);
    old.date = "2026-01-01T00:00:00Z";
    old.filename = Some(old_name);
    old.body = jar();
    let mut new = mver(NEW, PID, "2.0.0", &base);
    new.date = "2026-02-01T00:00:00Z";
    new.filename = Some(new_name);
    new.body = lib();
    let (mut oj, mut nj) = (old.json(), new.json());
    oj["files"][0]["url"] = json!(format!("{base}/old/{old_name}"));
    nj["files"][0]["url"] = json!(format!("{base}/new/{new_name}"));
    vec![nj, oj]
}

#[test]
fn downgrade_when_both_builds_share_a_file_name() {
    let raw = two_builds("alpha.jar", "alpha.jar");
    let fx = fixture(raw);
    fx.content
        .install(
            &fx.iid, "modrinth", PID, "mod", NEW, "", false, &fx.task, "",
        )
        .unwrap();
    fx.content
        .install(
            &fx.iid, "modrinth", PID, "mod", OLD, "", false, &fx.task, "",
        )
        .expect("switch with the same file name");
    assert_eq!(
        std::fs::read(fx.game.join("mods/alpha.jar")).unwrap(),
        jar()
    );
}

#[test]
fn downgrade_of_a_turned_off_mod_stays_off() {
    let raw = two_builds("alpha-1.0.0.jar", "alpha-2.0.0.jar");
    let fx = fixture(raw);
    fx.content
        .install(
            &fx.iid, "modrinth", PID, "mod", NEW, "", false, &fx.task, "",
        )
        .unwrap();
    std::fs::rename(
        fx.game.join("mods/alpha-2.0.0.jar"),
        fx.game.join("mods/alpha-2.0.0.jar.disabled"),
    )
    .unwrap();
    fx.content
        .install(
            &fx.iid, "modrinth", PID, "mod", OLD, "", false, &fx.task, "",
        )
        .expect("switch a disabled mod");
    assert!(fx.game.join("mods/alpha-1.0.0.jar.disabled").is_file());
    assert!(!fx.game.join("mods/alpha-2.0.0.jar.disabled").exists());
}

#[test]
fn an_older_build_with_a_conflict_needs_force_and_then_switches() {
    vx_net::hosts::allow_loopback_for_tests(true);
    const OTHER: &str = "othermod";
    let mut served: HashMap<String, Vec<u8>> = HashMap::new();
    served.insert("/old/alpha-1.0.0.jar".into(), jar());
    served.insert("/new/alpha-2.0.0.jar".into(), lib());
    served.insert("/other/othermod-1.0.0.jar".into(), lib());
    let base = serve(served);
    let mut old = mver(OLD, PID, "1.0.0", &base);
    old.date = "2026-01-01T00:00:00Z";
    old.filename = Some("alpha-1.0.0.jar");
    old.body = jar();
    let mut new = mver(NEW, PID, "2.0.0", &base);
    new.date = "2026-02-01T00:00:00Z";
    new.filename = Some("alpha-2.0.0.jar");
    new.body = lib();
    let mut other = mver("vother01", OTHER, "1.0.0", &base);
    other.filename = Some("othermod-1.0.0.jar");
    other.body = lib();
    let (mut oj, mut nj, mut tj) = (old.json(), new.json(), other.json());
    oj["files"][0]["url"] = json!(format!("{base}/old/alpha-1.0.0.jar"));
    nj["files"][0]["url"] = json!(format!("{base}/new/alpha-2.0.0.jar"));
    tj["files"][0]["url"] = json!(format!("{base}/other/othermod-1.0.0.jar"));
    // the older build declares itself incompatible with a mod the instance already has
    oj["dependencies"] =
        json!([{"project_id": OTHER, "version_id": null, "dependency_type": "incompatible"}]);
    let fx = fixture(vec![nj, oj, tj]);
    fx.content
        .install(
            &fx.iid, "modrinth", OTHER, "mod", "vother01", "", false, &fx.task, "",
        )
        .unwrap();
    fx.content
        .install(
            &fx.iid, "modrinth", PID, "mod", NEW, "", false, &fx.task, "",
        )
        .unwrap();
    let err = fx
        .content
        .install(
            &fx.iid, "modrinth", PID, "mod", OLD, "", false, &fx.task, "",
        )
        .expect_err("a conflict must ask for confirmation");
    assert!(
        err.message.contains("needs your confirmation"),
        "{}",
        err.message
    );
    assert!(
        fx.game.join("mods/alpha-2.0.0.jar").is_file(),
        "nothing changed yet"
    );
    // The Change version picker asks the switch through the same plan, before any task starts: the conflict must be a
    // warning there, so the call returns the confirmation with its problems.
    let plan = fx
        .content
        .plan(&fx.iid, "modrinth", PID, "mod", OLD, "")
        .unwrap();
    assert!(
        plan["problems"]
            .as_array()
            .unwrap()
            .iter()
            .any(|p| p["level"] == "warning"),
        "{plan}"
    );
    fx.content
        .install(&fx.iid, "modrinth", PID, "mod", OLD, "", true, &fx.task, "")
        .expect("forced switch");
    assert!(fx.game.join("mods/alpha-1.0.0.jar").is_file());
    assert!(!fx.game.join("mods/alpha-2.0.0.jar").exists());
}
