//! Mods and plugins for a hosted server: install with required dependencies, replace, downgrade, skip what is there,
//! hash checks, the list, toggle and remove, and the running refusal. A loopback server stands in for Modrinth and its
//! CDN; nothing reaches the network.

use serde_json::{json, Value};
use sha1::{Digest, Sha1};
use sha2::Sha512;
use std::collections::HashMap;
use std::io::{Read, Write};
use std::net::TcpListener;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::time::Duration;
use vx_content::content::modrinth::Modrinth;
use vx_core::events::EventBus;
use vx_core::tasks::Task;
use vx_net::apicache::ApiCache;
use vx_net::downloader::Downloader;
use vx_server::addons::Addons;
use vx_server::kind::ServerKind;
use vx_server::manifest::ServerManifest;
use vx_server::store::ServerStore;

const SERVER: &str = "srv";
const MC: &str = "1.21.4";

/// A loopback site: `routes` maps a path (no query) to the bytes it answers; `requests` logs every request target.
struct Site {
    base: String,
    routes: Arc<Mutex<HashMap<String, Vec<u8>>>>,
    requests: Arc<Mutex<Vec<String>>>,
}

impl Site {
    fn start() -> Self {
        let l = TcpListener::bind("127.0.0.1:0").unwrap();
        let base = format!("http://{}", l.local_addr().unwrap());
        let routes: Arc<Mutex<HashMap<String, Vec<u8>>>> = Arc::new(Mutex::new(HashMap::new()));
        let requests = Arc::new(Mutex::new(Vec::new()));
        let (r, log) = (routes.clone(), requests.clone());
        std::thread::spawn(move || {
            for c in l.incoming().flatten() {
                let mut c = c;
                let _ = c.set_read_timeout(Some(Duration::from_secs(2)));
                let mut buf = [0u8; 8192];
                let n = c.read(&mut buf).unwrap_or(0);
                let req = String::from_utf8_lossy(&buf[..n]).to_string();
                let target = req.split_whitespace().nth(1).unwrap_or("").to_string();
                log.lock().unwrap().push(target.clone());
                let path = target.split('?').next().unwrap_or("").to_string();
                let found = r.lock().unwrap().get(&path).cloned();
                let (status, body) = match found {
                    Some(b) => ("200 OK", b),
                    None => ("404 Not Found", b"{}".to_vec()),
                };
                let head = format!(
                    "HTTP/1.1 {status}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                    body.len()
                );
                let _ = c.write_all(head.as_bytes());
                let _ = c.write_all(&body);
            }
        });
        Self {
            base,
            routes,
            requests,
        }
    }

    fn route(&self, path: &str, body: Vec<u8>) {
        self.routes.lock().unwrap().insert(path.to_string(), body);
    }

    fn requests_for(&self, needle: &str) -> usize {
        self.requests
            .lock()
            .unwrap()
            .iter()
            .filter(|r| r.contains(needle))
            .count()
    }
}

/// One Modrinth project with its versions; `publish` writes every route the client can ask for.
struct Catalog {
    base: String,
    projects: Vec<(String, String, String)>,
    versions: Vec<(String, Value)>,
    jars: Vec<(String, Vec<u8>)>,
}

struct Ver<'a> {
    project: &'a str,
    id: &'a str,
    number: &'a str,
    date: &'a str,
    mc: &'a str,
    loaders: &'a [&'a str],
    /// Required dependency project ids.
    requires: &'a [&'a str],
    jar: &'a str,
    body: &'a [u8],
    /// Replaces the true sha1 (a bad download).
    bad_hash: bool,
}

impl Catalog {
    fn new(base: &str) -> Self {
        Self {
            base: base.into(),
            projects: vec![],
            versions: vec![],
            jars: vec![],
        }
    }

    fn project(&mut self, id: &str, title: &str, server_side: &str) {
        self.projects
            .push((id.into(), title.into(), server_side.into()));
    }

    fn version(&mut self, v: Ver) {
        let mut deps: Vec<Value> = v
            .requires
            .iter()
            .map(|p| json!({"project_id": p, "version_id": null, "dependency_type": "required"}))
            .collect();
        deps.push(json!({"project_id": "optionalthing", "version_id": null, "dependency_type": "optional"}));
        let sha1 = if v.bad_hash {
            "0".repeat(40)
        } else {
            hex::encode(Sha1::digest(v.body))
        };
        let json = json!({
            "id": v.id,
            "project_id": v.project,
            "name": v.number,
            "version_number": v.number,
            "version_type": "release",
            "date_published": v.date,
            "game_versions": [v.mc],
            "loaders": v.loaders,
            "dependencies": deps,
            "files": [{
                "filename": v.jar,
                "url": format!("{}/cdn/{}", self.base, v.jar),
                "size": v.body.len(),
                "primary": true,
                "file_type": null,
                "hashes": {"sha1": sha1, "sha512": hex::encode(Sha512::digest(v.body))},
            }],
        });
        self.versions.push((v.project.into(), json));
        self.jars.push((v.jar.into(), v.body.to_vec()));
    }

    fn publish(&self, site: &Site) {
        for (id, title, server_side) in &self.projects {
            site.route(
                &format!("/v2/project/{id}"),
                json!({"id": id, "slug": id, "title": title, "server_side": server_side})
                    .to_string()
                    .into_bytes(),
            );
            let mine: Vec<&Value> = self
                .versions
                .iter()
                .filter(|(p, _)| p == id)
                .map(|(_, v)| v)
                .collect();
            site.route(
                &format!("/v2/project/{id}/version"),
                serde_json::to_vec(&mine).unwrap(),
            );
        }
        for (_, v) in &self.versions {
            site.route(
                &format!("/v2/version/{}", v["id"].as_str().unwrap()),
                serde_json::to_vec(v).unwrap(),
            );
        }
        let hits: Vec<Value> = self
            .projects
            .iter()
            .map(|(id, title, _)| {
                json!({"project_id": id, "slug": id, "title": title, "description": "d",
                    "author": "someone", "icon_url": null, "downloads": 9,
                    "display_categories": ["utility"], "versions": [MC], "categories": ["paper"],
                    "date_modified": "2026-01-01T00:00:00Z"})
            })
            .collect();
        site.route(
            "/v2/search",
            json!({"hits": hits, "total_hits": hits.len()})
                .to_string()
                .into_bytes(),
        );
        for (jar, body) in &self.jars {
            site.route(&format!("/cdn/{jar}"), body.clone());
        }
    }
}

struct Fixture {
    _tmp: tempfile::TempDir,
    addons: Addons,
    site: Site,
    folder: PathBuf,
}

fn fixture(kind: ServerKind) -> Fixture {
    vx_net::hosts::allow_loopback_for_tests(true);
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path().join("servers");
    let store = ServerStore::new(&root);
    store
        .save(&ServerManifest {
            id: SERVER.into(),
            name: "Srv".into(),
            kind,
            mc_version: MC.into(),
            build: String::new(),
            port: 25565,
            ram_mb: 2048,
            offline: false,
            created: 1.0,
            java_major: 21,
        })
        .unwrap();
    let site = Site::start();
    let cache = Arc::new(ApiCache::new(tmp.path().join("cache.db")));
    let dl = Arc::new(Downloader::new(Arc::new(|| 1), None, None));
    let modrinth = Modrinth::new(cache, &format!("{}/v2", site.base));
    let addons = Addons::new(store, dl, modrinth, Box::new(|_: &str| true));
    let folder = root.join(SERVER).join(if kind == ServerKind::Fabric {
        "mods"
    } else {
        "plugins"
    });
    Fixture {
        _tmp: tmp,
        addons,
        site,
        folder,
    }
}

/// alpha 2.0.0 needs beta; alpha 1.0.0 needs nothing; beta 1.0.0 is a plain plugin.
fn plugin_catalog(base: &str) -> Catalog {
    let mut c = Catalog::new(base);
    c.project("alpha", "Alpha", "required");
    c.project("beta", "Beta", "required");
    c.version(Ver {
        project: "alpha",
        id: "alpha-v2",
        number: "2.0.0",
        date: "2026-02-01T00:00:00Z",
        mc: MC,
        loaders: &["paper"],
        requires: &["beta"],
        jar: "alpha-2.0.0.jar",
        body: b"alpha two",
        bad_hash: false,
    });
    c.version(Ver {
        project: "alpha",
        id: "alpha-v1",
        number: "1.0.0",
        date: "2026-01-01T00:00:00Z",
        mc: MC,
        loaders: &["paper"],
        requires: &[],
        jar: "alpha-1.0.0.jar",
        body: b"alpha one",
        bad_hash: false,
    });
    c.version(Ver {
        project: "beta",
        id: "beta-v1",
        number: "1.0.0",
        date: "2026-01-05T00:00:00Z",
        mc: MC,
        loaders: &["paper", "spigot"],
        requires: &[],
        jar: "beta-1.0.0.jar",
        body: b"beta one",
        bad_hash: false,
    });
    c
}

fn task() -> Arc<Task> {
    Task::detached("test", EventBus::new())
}

/// The jar names in a folder, sorted (disabled ones keep their ".disabled" suffix).
fn names(dir: &PathBuf) -> Vec<String> {
    let mut v: Vec<String> = std::fs::read_dir(dir)
        .map(|rd| {
            rd.flatten()
                .map(|e| e.file_name().to_string_lossy().into_owned())
                .collect()
        })
        .unwrap_or_default();
    v.sort();
    v
}

fn jars(dir: &PathBuf) -> Vec<String> {
    names(dir)
        .into_iter()
        .filter(|n| n.ends_with(".jar"))
        .collect()
}

fn paper_fixture() -> Fixture {
    let f = fixture(ServerKind::Paper);
    plugin_catalog(&f.site.base).publish(&f.site);
    f
}

#[test]
fn vanilla_servers_take_no_add_ons() {
    let f = fixture(ServerKind::Vanilla);
    let e = f.addons.search(SERVER, "", 0).unwrap_err();
    assert_eq!(e.message, "Vanilla servers don't support mods or plugins");
    assert!(f.addons.list(SERVER).is_err());
    assert!(f.addons.install(SERVER, "alpha", None, &task()).is_err());
}

#[test]
fn search_and_versions_are_filtered_by_the_server() {
    let f = paper_fixture();
    let found = f.addons.search(SERVER, "alp", 0).unwrap();
    let hits = found["hits"].as_array().unwrap();
    assert_eq!(hits.len(), 2);
    assert_eq!(hits[0]["title"], "Alpha");
    assert_eq!(hits[0]["kind"], "plugin");
    assert!(f.site.requests_for("/v2/search") > 0);
    let vs = f.addons.versions(SERVER, "alpha").unwrap();
    assert_eq!(vs.len(), 2);
    assert_eq!(vs[0]["number"], "2.0.0");
}

#[test]
fn fabric_search_hides_client_only_projects() {
    let f = fixture(ServerKind::Fabric);
    plugin_catalog(&f.site.base).publish(&f.site);
    f.addons.search(SERVER, "", 0).unwrap();
    let asked = f.site.requests.lock().unwrap().clone();
    let search = asked.iter().find(|r| r.contains("/v2/search")).unwrap();
    assert!(search.contains("server_side"), "{search}");
    assert!(search.contains("fabric"), "{search}");
}

#[test]
fn install_brings_the_required_dependency_and_records_both() {
    let f = paper_fixture();
    let out = f.addons.install(SERVER, "alpha", None, &task()).unwrap();
    assert_eq!(out["installed"].as_array().unwrap().len(), 2);
    assert_eq!(jars(&f.folder), ["alpha-2.0.0.jar", "beta-1.0.0.jar"]);
    let list = f.addons.list(SERVER).unwrap();
    assert_eq!(list.len(), 2);
    let beta = list.iter().find(|v| v["title"] == "Beta").unwrap();
    assert_eq!(beta["dependency"], true);
    assert_eq!(beta["enabled"], true);
    assert_eq!(beta["manual"], false);
}

#[test]
fn a_newer_install_replaces_the_older_and_a_downgrade_works() {
    let f = paper_fixture();
    f.addons.install(SERVER, "alpha", None, &task()).unwrap();
    let out = f
        .addons
        .install(SERVER, "alpha", Some("alpha-v1"), &task())
        .unwrap();
    assert_eq!(out["replaced"], json!(["alpha-2.0.0.jar"]));
    assert_eq!(jars(&f.folder), ["alpha-1.0.0.jar", "beta-1.0.0.jar"]);
    let alpha: Vec<Value> = f
        .addons
        .list(SERVER)
        .unwrap()
        .into_iter()
        .filter(|v| v["project_id"] == "alpha")
        .collect();
    assert_eq!(alpha.len(), 1, "one record per project");
    assert_eq!(alpha[0]["version_number"], "1.0.0");
    assert_eq!(alpha[0]["file_name"], "alpha-1.0.0.jar");
}

#[test]
fn a_dependency_already_there_is_not_fetched_again() {
    let f = paper_fixture();
    f.addons.install(SERVER, "beta", None, &task()).unwrap();
    assert_eq!(f.site.requests_for("/cdn/beta-1.0.0.jar"), 1);
    f.addons.install(SERVER, "alpha", None, &task()).unwrap();
    assert_eq!(f.site.requests_for("/cdn/beta-1.0.0.jar"), 1, "skipped");
    assert!(f.folder.join("alpha-2.0.0.jar").is_file());
    let beta = f
        .addons
        .list(SERVER)
        .unwrap()
        .into_iter()
        .find(|v| v["title"] == "Beta")
        .unwrap();
    assert_eq!(
        beta["dependency"], false,
        "it was installed on purpose first"
    );
}

#[test]
fn a_bad_hash_leaves_the_folder_as_it_was() {
    let f = fixture(ServerKind::Paper);
    let mut c = Catalog::new(&f.site.base);
    c.project("gamma", "Gamma", "required");
    c.version(Ver {
        project: "gamma",
        id: "gamma-v1",
        number: "1.0.0",
        date: "2026-01-01T00:00:00Z",
        mc: MC,
        loaders: &["paper"],
        requires: &[],
        jar: "gamma-1.0.0.jar",
        body: b"gamma",
        bad_hash: true,
    });
    c.publish(&f.site);
    let e = f
        .addons
        .install(SERVER, "gamma", None, &task())
        .unwrap_err();
    assert!(
        e.message.to_lowercase().contains("hash")
            || e.message.to_lowercase().contains("check")
            || e.message.to_lowercase().contains("verif"),
        "{}",
        e.message
    );
    assert!(jars(&f.folder).is_empty());
    assert!(f.addons.list(SERVER).unwrap().is_empty());
}

#[test]
fn a_version_for_another_minecraft_is_refused() {
    let f = paper_fixture();
    let mut c = Catalog::new(&f.site.base);
    c.project("delta", "Delta", "required");
    c.version(Ver {
        project: "delta",
        id: "delta-old",
        number: "0.1.0",
        date: "2025-01-01T00:00:00Z",
        mc: "1.20.1",
        loaders: &["paper"],
        requires: &[],
        jar: "delta-0.1.0.jar",
        body: b"delta",
        bad_hash: false,
    });
    c.publish(&f.site);
    let err = f
        .addons
        .install(SERVER, "delta", Some("delta-old"), &task())
        .unwrap_err();
    assert_eq!(err.code, "validation");
}

#[test]
fn fabric_refuses_a_client_only_mod() {
    let f = fixture(ServerKind::Fabric);
    let mut c = Catalog::new(&f.site.base);
    c.project("shaders", "Shine", "unsupported");
    c.version(Ver {
        project: "shaders",
        id: "shine-v1",
        number: "1.0.0",
        date: "2026-01-01T00:00:00Z",
        mc: MC,
        loaders: &["fabric"],
        requires: &[],
        jar: "shine-1.0.0.jar",
        body: b"shine",
        bad_hash: false,
    });
    c.publish(&f.site);
    let e = f
        .addons
        .install(SERVER, "shaders", None, &task())
        .unwrap_err();
    assert!(
        e.message.contains("does not run on a server"),
        "{}",
        e.message
    );
    assert!(jars(&f.folder).is_empty());
}

#[test]
fn a_running_server_refuses_install_remove_and_toggle() {
    let mut f = paper_fixture();
    f.addons.install(SERVER, "alpha", None, &task()).unwrap();
    f.addons.running = Box::new(|_: &str| true);
    assert!(f
        .addons
        .install(SERVER, "alpha", Some("alpha-v1"), &task())
        .is_err());
    assert!(f.addons.remove(SERVER, "alpha-2.0.0.jar").is_err());
    assert!(f.addons.toggle(SERVER, "alpha-2.0.0.jar", false).is_err());
    assert!(
        f.folder.join("alpha-2.0.0.jar").is_file(),
        "nothing changed"
    );
    assert!(
        f.addons.search(SERVER, "", 0).is_ok(),
        "searching is fine while running"
    );
}

#[test]
fn toggle_and_remove_work_on_tracked_and_manual_jars() {
    let f = paper_fixture();
    f.addons.install(SERVER, "alpha", None, &task()).unwrap();
    std::fs::write(f.folder.join("manual.jar"), b"by hand").unwrap();

    let list = f.addons.list(SERVER).unwrap();
    let manual = list
        .iter()
        .find(|v| v["file_name"] == "manual.jar")
        .unwrap();
    assert_eq!(manual["manual"], true);
    assert_eq!(manual["enabled"], true);

    let off = f.addons.toggle(SERVER, "alpha-2.0.0.jar", false).unwrap();
    assert_eq!(off["enabled"], false);
    assert!(f.folder.join("alpha-2.0.0.jar.disabled").is_file());
    let alpha = f
        .addons
        .list(SERVER)
        .unwrap()
        .into_iter()
        .find(|v| v["title"] == "Alpha")
        .unwrap();
    assert_eq!(alpha["enabled"], false);
    // the name with the suffix works too
    f.addons
        .toggle(SERVER, "alpha-2.0.0.jar.disabled", true)
        .unwrap();
    assert!(f.folder.join("alpha-2.0.0.jar").is_file());

    f.addons.remove(SERVER, "manual.jar").unwrap();
    assert!(!f.folder.join("manual.jar").exists());
    f.addons.remove(SERVER, "alpha-2.0.0.jar").unwrap();
    assert!(!f.folder.join("alpha-2.0.0.jar").exists());
    let left: Vec<String> = f
        .addons
        .list(SERVER)
        .unwrap()
        .iter()
        .map(|v| v["file_name"].as_str().unwrap().to_string())
        .collect();
    assert_eq!(left, ["beta-1.0.0.jar"]);

    assert_eq!(
        f.addons.remove(SERVER, "nothing.jar").unwrap_err().code,
        "not_found"
    );
    assert_eq!(
        f.addons.remove(SERVER, "../escape.jar").unwrap_err().code,
        "validation"
    );
    assert_eq!(
        f.addons.toggle(SERVER, "beta-1.0.0.jar", true).unwrap()["enabled"],
        true
    );
}

#[test]
fn a_replacement_keeps_the_disabled_state() {
    let f = paper_fixture();
    f.addons.install(SERVER, "alpha", None, &task()).unwrap();
    f.addons.toggle(SERVER, "alpha-2.0.0.jar", false).unwrap();
    f.addons
        .install(SERVER, "alpha", Some("alpha-v1"), &task())
        .unwrap();
    assert!(f.folder.join("alpha-1.0.0.jar.disabled").is_file());
    assert!(!f.folder.join("alpha-1.0.0.jar").exists());
    assert!(!f.folder.join("alpha-2.0.0.jar.disabled").exists());
}

#[test]
fn an_untracked_jar_with_the_same_name_is_not_overwritten() {
    let f = paper_fixture();
    std::fs::create_dir_all(&f.folder).unwrap();
    std::fs::write(f.folder.join("alpha-2.0.0.jar"), b"mine").unwrap();
    assert!(f.addons.install(SERVER, "alpha", None, &task()).is_err());
    assert_eq!(
        std::fs::read(f.folder.join("alpha-2.0.0.jar")).unwrap(),
        b"mine"
    );
}
