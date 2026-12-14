//! tests/test_horizon_registry.py: index handling and every check before a download is placed. Nothing here runs a mod.

#[path = "../../vx-net/tests/fake/mod.rs"]
mod fake;
#[path = "../../vx-shell/tests/hz/fx.rs"]
mod fxio;

use fake::FakeServer;
use fxio::Fx;
use serde_json::{json, Value};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use vx_horizon::registry::Registry;
use vx_horizon::store::ModStore;

const B: &str = "bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb";
const MIX: &str = "cccccccccccccccccccccccccccccccccccccccc";
const URL: &str =
    "https://github.com/horizon-rust/horizon-mods/releases/download/zoom-1.0.0/zoom-1.0.0.hnmod";

struct T {
    d: tempfile::TempDir,
    server: FakeServer,
    fx: Fx,
}

fn t() -> Option<T> {
    Some(T {
        fx: Fx::start()?,
        server: FakeServer::start()?,
        d: tempfile::tempdir().unwrap(),
    })
}

macro_rules! t {
    () => {
        match t() {
            Some(t) => t,
            None => return,
        }
    };
}

fn downloader() -> Arc<vx_net::downloader::Downloader> {
    Arc::new(vx_net::downloader::Downloader::new(
        Arc::new(|| 4),
        None,
        None,
    ))
}

fn task() -> Arc<vx_core::tasks::Task> {
    vx_core::tasks::Task::detached("t", vx_core::events::EventBus::default())
}

impl T {
    fn p(&self) -> &Path {
        self.d.path()
    }
    /// the `reg` fixture: an index on the fake server
    fn reg(&self, projects: Value, revoked: Value) -> Registry {
        self.server.file(
            "/index.json",
            json!({"schema": 1, "projects": projects, "revoked": revoked})
                .to_string()
                .as_bytes(),
        );
        let r = Registry::new(&self.p().join("registry"), downloader());
        *r.url.lock().unwrap() = format!("{}/index.json", self.server.base);
        r
    }
    /// `entry`: zoom 1.0.0 and its registry entry; the fake server holds `tamper` or the file
    fn entry(&self, tamper: Option<&[u8]>, kw: Value) -> (PathBuf, Value) {
        let path = self.fx.hnmod(&self.p().join("zoom-1.0.0.hnmod"), json!({}));
        let project = self.fx.registry_entry(&path, "zoom", URL, kw);
        self.server.file(
            "/zoom.hnmod",
            tamper
                .map(|t| t.to_vec())
                .unwrap_or_else(|| std::fs::read(&path).unwrap())
                .as_slice(),
        );
        (path, project)
    }
    /// `serve_from_fake`: accept the real URL shape, then fetch from the fake server
    fn serve_from_fake(&self, r: &Registry) {
        let base = self.server.base.clone();
        *r.url_hook.lock().unwrap() = Some(Box::new(move |_, _| format!("{base}/zoom.hnmod")));
    }
    fn install(&self, r: &Registry, id: &str) -> vx_core::VxResult<vx_horizon::bundle::Info> {
        let t = task();
        r.install(
            &ModStore::new(self.p().join("game")),
            id,
            &vx_horizon::Span::whole(&t),
            "26.3",
        )
    }
}

#[test]
fn registry_install_checks_and_places() {
    let t = t!();
    let (path, project) = t.entry(None, json!({}));
    let r = t.reg(json!([project]), json!([]));
    t.serve_from_fake(&r);
    let info = t.install(&r, "zoom").unwrap();
    assert!(info.id == "zoom" && t.p().join("game/horizon-native-mods/zoom.hnmod").is_file());
    assert_eq!(r.signature_status("zoom", &info.sha256, &path), "registry");
}

#[test]
fn registry_refuses_a_changed_file() {
    let t = t!();
    let (_, project) = t.entry(Some(b"different bytes"), json!({}));
    let r = t.reg(json!([project]), json!([]));
    t.serve_from_fake(&r);
    assert!(t.install(&r, "zoom").is_err());
    assert!(!t.p().join("game/horizon-native-mods/zoom.hnmod").exists());
}

#[test]
fn a_project_key_makes_the_signature_required() {
    let t = t!();
    let key = t.fx.call("nativefx", "public_key", json!([]), json!({}));
    let (path, mut project) = t.entry(None, json!({"key": key}));
    let r = t.reg(json!([project]), json!([]));
    t.serve_from_fake(&r);
    assert_eq!(t.install(&r, "zoom").unwrap_err().code, "bad_signature");
    project["versions"][0]["file"]["signature"] =
        json!(t.fx.minisig(&std::fs::read(&path).unwrap(), json!({})));
    let r = t.reg(json!([project]), json!([]));
    t.serve_from_fake(&r);
    let info = t.install(&r, "zoom").unwrap();
    assert_eq!(r.signature_status("zoom", &info.sha256, &path), "minisign");
}

#[test]
fn file_must_match_the_entry() {
    let t = t!();
    let (_, mut project) = t.entry(None, json!({}));
    project["versions"][0]["api"] = json!(format!("native-1/{B}/{MIX}"));
    let r = t.reg(json!([project]), json!([]));
    t.serve_from_fake(&r);
    let e = t.install(&r, "zoom").unwrap_err();
    assert!(e.code == "bad_mod_file" && e.message.contains("other commits"));
}

#[test]
fn download_urls_must_have_the_documented_shape() {
    let t = t!();
    for url in [
        "https://evil.example/zoom-1.0.0.hnmod",
        "http://github.com/horizon-rust/horizon-mods/releases/download/a/zoom-1.0.0.hnmod",
        "https://github.com/horizon-rust/horizon-mods/releases/download/a/other.hnmod",
        "https://github.com/a/b/raw/main/zoom-1.0.0.hnmod",
    ] {
        let (_, mut project) = t.entry(None, json!({}));
        project["versions"][0]["file"]["url"] = json!(url);
        let e = t
            .install(&t.reg(json!([project]), json!([])), "zoom")
            .unwrap_err();
        assert!(
            e.code == "validation" && e.message.contains("address"),
            "{url}: {}",
            e.message
        );
    }
}

#[test]
fn unsafe_names_are_refused() {
    let t = t!();
    let (_, mut project) = t.entry(None, json!({}));
    project["versions"][0]["file"]["name"] = json!("../../evil.hnmod");
    let e = t
        .install(&t.reg(json!([project]), json!([])), "zoom")
        .unwrap_err();
    assert!(e.code == "validation" && e.message.contains("unsafe"));
}

#[test]
fn revoked_files_are_refused_and_hidden() {
    let t = t!();
    let (path, project) = t.entry(None, json!({}));
    let sha = fxio::sha256(&std::fs::read(&path).unwrap());
    let r = t.reg(
        json!([project]),
        json!([{"id": "zoom", "sha256": sha, "reason": "Bad."}]),
    );
    assert!(r.search("", "", "26.3").unwrap().is_empty());
    assert!(t.install(&r, "zoom").is_err());
}

#[test]
fn newer_schema_is_refused_and_junk_is_ignored() {
    let t = t!();
    let (_, project) = t.entry(None, json!({}));
    let r = t.reg(
        json!([project, {"id": "../x"}, "junk", {"id": "ok", "kind": "world", "versions": []}]),
        json!([]),
    );
    assert_eq!(
        r.search("", "", "26.3")
            .unwrap()
            .iter()
            .map(|h| h["id"].clone())
            .collect::<Vec<_>>(),
        vec![json!("zoom")]
    );
    t.server.file(
        "/index.json",
        json!({"schema": 2, "projects": []}).to_string().as_bytes(),
    );
    let r2 = Registry::new(&t.p().join("r2"), downloader());
    *r2.url.lock().unwrap() = r.url.lock().unwrap().clone();
    assert!(r2.index(true).unwrap_err().message.contains("newer"));
}

#[test]
fn the_saved_index_serves_when_offline() {
    let t = t!();
    let (_, project) = t.entry(None, json!({}));
    let r = t.reg(json!([project]), json!([]));
    r.index(true).unwrap();
    // the index is gone from the server
    let again = Registry::new(&t.p().join("registry"), downloader());
    *again.url.lock().unwrap() = format!("{}/gone.json", t.server.base);
    assert!(!again.index(true).unwrap()["projects"]
        .as_array()
        .unwrap()
        .is_empty());
}

fn pack_project(
    t: &T,
    mods: &[(&str, &str, &str, &str)],
    extra: &[(&str, &str)],
) -> (PathBuf, Value) {
    let mut toml = "format = 1\nid = \"cozy\"\nversion = \"1\"\n".to_string();
    for (i, v, h, o) in mods {
        toml.push_str(&format!(
            "[[mods]]\nid = \"{i}\"\nversion = \"{v}\"\nsha256 = \"{h}\"\non = {o}\n"
        ));
    }
    let path = t.p().join("cozy-1.hpack");
    let mut w = zip::ZipWriter::new(std::fs::File::create(&path).unwrap());
    for (name, body) in [("horizon-modpack.toml", toml.as_str())]
        .into_iter()
        .chain(extra.iter().copied())
    {
        w.start_file(name, zip::write::SimpleFileOptions::default())
            .unwrap();
        w.write_all(body.as_bytes()).unwrap();
    }
    w.finish().unwrap();
    let url = "https://github.com/horizon-rust/horizon-mods/releases/download/cozy-1/cozy-1.hpack";
    let project = t.fx.registry_entry(
        &path,
        "cozy",
        url,
        json!({"kind": "modpack", "version": "1"}),
    );
    (path, project)
}

#[test]
fn a_pack_installs_its_mods_and_overrides_once() {
    let t = t!();
    let (path, zoom) = t.entry(None, json!({}));
    let sha = fxio::sha256(&std::fs::read(&path).unwrap());
    let (pack, project) = pack_project(
        &t,
        &[("zoom", "1.0.0", &sha, "false")],
        &[("overrides/options.txt", "fov:90")],
    );
    let r = t.reg(json!([zoom, project]), json!([]));
    t.server.file("/cozy.hpack", &std::fs::read(&pack).unwrap());
    let base = t.server.base.clone();
    *r.url_hook.lock().unwrap() = Some(Box::new(move |_, dest| {
        let pack = dest.extension().is_some_and(|e| e == "hpack");
        format!("{base}/{}", if pack { "cozy.hpack" } else { "zoom.hnmod" })
    }));
    let game = t.p().join("game");
    let store = ModStore::new(&game);
    assert_eq!(t.install(&r, "cozy").unwrap().kind, "pack");
    assert!(
        game.join("horizon-native-mods/zoom.hnmod").is_file()
            && store.enabled_native().unwrap().is_empty()
    );
    assert_eq!(
        std::fs::read_to_string(game.join("options.txt")).unwrap(),
        "fov:90"
    );
    assert!(game.join("horizon-packs/cozy.hpack").is_file());
    std::fs::write(game.join("options.txt"), "mine").unwrap();
    t.install(&r, "cozy").unwrap();
    assert_eq!(
        std::fs::read_to_string(game.join("options.txt")).unwrap(),
        "mine"
    );
}

#[test]
fn a_pack_with_a_taken_down_mod_installs_nothing() {
    let t = t!();
    let (path, zoom) = t.entry(None, json!({}));
    let sha = fxio::sha256(&std::fs::read(&path).unwrap());
    let (pack, project) = pack_project(&t, &[("zoom", "1.0.0", &sha, "true")], &[]);
    t.server.file("/zoom.hnmod", &std::fs::read(&pack).unwrap());
    let r = t.reg(
        json!([zoom, project]),
        json!([{"id": "zoom", "reason": "Bad."}]),
    );
    t.serve_from_fake(&r);
    assert!(t
        .install(&r, "cozy")
        .unwrap_err()
        .message
        .contains("taken down"));
    assert!(!t.p().join("game/horizon-native-mods").exists());
}

/// A hit is "official" only when Horizon itself is the one author and the source is under horizon-rust on GitHub; the
/// project page falls back to the registry's own repository for anything that is not https.
#[test]
fn official_and_page_come_from_the_index_with_checks() {
    let r = Registry::new(Path::new("/nonexistent"), downloader());
    let v = json!({"version": "1", "file": {"sha256": "x"}});
    let hit = |p: Value| r.hit(&p, &v);
    let official = hit(
        json!({"id": "a", "kind": "mod", "authors": ["Horizon"], "source": "https://github.com/horizon-rust/zoom"}),
    );
    assert_eq!(
        (official["official"].clone(), official["page"].clone()),
        (json!(true), json!("https://github.com/horizon-rust/zoom"))
    );
    assert_eq!(
        hit(
            json!({"id": "a", "kind": "mod", "authors": ["Horizon", "x"], "source": "https://github.com/horizon-rust/zoom"})
        )["official"],
        false
    );
    assert_eq!(
        hit(
            json!({"id": "a", "kind": "mod", "authors": ["Horizon"], "source": "https://github.com/someone/zoom"})
        )["official"],
        false
    );
    assert_eq!(
        hit(json!({"id": "a", "kind": "mod", "source": "javascript:alert(1)"}))["page"],
        vx_horizon::registry::PROJECT_URL
    );
}

#[test]
fn a_native_mod_file_named_hmod_passes_the_name_checks() {
    let t = t!();
    let (_, mut project) = t.entry(None, json!({}));
    project["kind"] = json!("native-mod");
    let url = URL.replace(".hnmod", ".hmod");
    project["versions"][0]["file"]["name"] = json!("zoom-1.0.0.hmod");
    project["versions"][0]["file"]["url"] = json!(url);
    let r = t.reg(json!([project]), json!([]));
    t.serve_from_fake(&r);
    // it may fail later (the bundle format), but not on the name or address
    if let Err(e) = t.install(&r, "zoom") {
        assert!(
            !e.message.contains("unsafe name") && !e.message.contains("address"),
            "{}",
            e.message
        );
    }
}

#[test]
fn an_unknown_kind_is_an_error_not_a_panic() {
    for kind in ["shaderpack", "datapack", "future-kind"] {
        let e = vx_horizon::store::folder_of(kind).unwrap_err();
        assert!(e.message.contains("not supported yet"), "{kind}");
    }
}
