//! Shared fixtures for the content tests (tests/contentfx.py): a fake Modrinth/CurseForge on the Python test server.
#![allow(dead_code, clippy::too_many_arguments)]
#[path = "../../../vx-net/tests/fake/mod.rs"]
pub mod fake;

use serde_json::{json, Value};
use sha1::{Digest, Sha1};
use std::sync::{Arc, Mutex};
use vx_content::content::curseforge::CurseForge;
use vx_content::content::modrinth::Modrinth;
use vx_content::content::{Content, SearchArgs};
use vx_core::tasks::Task;
use vx_game::instances::{CreateSpec, Instances};
use vx_net::apicache::ApiCache;

pub fn jar() -> Vec<u8> {
    b"PK\x03\x04 pretend jar ".repeat(500)
}
pub fn lib() -> Vec<u8> {
    b"PK\x03\x04 pretend lib ".repeat(300)
}
pub fn sha1(b: &[u8]) -> String {
    hex::encode(Sha1::digest(b))
}
pub fn j(v: Value) -> Vec<u8> {
    v.to_string().into_bytes()
}

pub struct MVer<'a> {
    pub vid: &'a str,
    pub pid: &'a str,
    pub number: &'a str,
    pub channel: &'a str,
    pub date: &'a str,
    pub deps: Vec<(&'a str, Option<&'a str>, &'a str)>,
    pub loaders: Vec<&'a str>,
    pub mc: Vec<&'a str>,
    pub filename: Option<&'a str>,
    pub body: Vec<u8>,
    pub host: String,
}

pub fn mver<'a>(vid: &'a str, pid: &'a str, number: &'a str, host: &str) -> MVer<'a> {
    MVer {
        vid,
        pid,
        number,
        channel: "release",
        date: "2026-01-01T00:00:00Z",
        deps: vec![],
        loaders: vec!["fabric"],
        mc: vec!["1.21.1"],
        filename: None,
        body: jar(),
        host: host.into(),
    }
}

impl MVer<'_> {
    pub fn json(&self) -> Value {
        let name = self
            .filename
            .map(String::from)
            .unwrap_or_else(|| format!("{}-{}.jar", self.pid, self.number));
        json!({"id": self.vid, "project_id": self.pid, "name": format!("Build {}", self.number), "version_number": self.number, "version_type": self.channel,
            "date_published": self.date, "game_versions": self.mc, "loaders": self.loaders,
            "dependencies": self.deps.iter().map(|d| json!({"project_id": d.0, "version_id": d.1, "dependency_type": d.2})).collect::<Vec<_>>(),
            "files": [{"hashes": {"sha1": sha1(&self.body), "sha512": "x"}, "url": format!("{}/cdn/{name}", self.host), "filename": name, "primary": true, "size": self.body.len()}]})
    }
}

pub struct World {
    pub _home: tempfile::TempDir,
    pub ctx: Arc<vx_core::context::AppContext>,
    pub instances: Arc<Instances>,
    pub instance: Value,
    pub content: Arc<Content>,
    pub server: fake::FakeServer,
    pub cf_key: Arc<Mutex<String>>,
    pub active: Arc<Mutex<Vec<String>>>,
    pub net: Arc<vx_net::Net>,
}

pub fn make_instance(i: &Instances, name: &str, loader: &str, kind: &str, mc: &str) -> Value {
    i.create(CreateSpec {
        name: &json!(name),
        mc_version: mc,
        memory_mb: &json!(4096),
        kind,
        loader,
        loader_version: if loader.is_empty() { "" } else { "0.16.9" },
        channel: "nightly",
        fast: false,
    })
    .unwrap()
}

pub fn build(server: fake::FakeServer, host_ok: bool) -> World {
    let home = tempfile::tempdir().unwrap();
    let ctx = vx_core::context::AppContext::create(Some(home.path().join("home"))).unwrap();
    let net = vx_net::Net::new(
        &ctx,
        Arc::new(vx_core::audit::AuditLog::new(ctx.paths.audit_file())),
    );
    let instances = Arc::new(Instances::new(ctx.paths.instances_dir()));
    let instance = make_instance(&instances, "Test", "fabric", "vanilla", "1.21.1");
    let cache = Arc::new(ApiCache::new(ctx.paths.db_file()));
    let cf_key = Arc::new(Mutex::new("secret-key".to_string()));
    let k = cf_key.clone();
    let key_fn: Arc<dyn Fn() -> vx_core::VxResult<String> + Send + Sync> = Arc::new(move || {
        let v = k.lock().unwrap().clone();
        if v.is_empty() {
            Err(vx_core::VxError::not_configured("no key"))
        } else {
            Ok(v)
        }
    });
    let cf = CurseForge::new(cache.clone(), key_fn, &format!("{}/v1", server.base));
    let mr = Modrinth::new(cache, &format!("{}/v2", server.base));
    let active: Arc<Mutex<Vec<String>>> = Arc::default();
    let a = active.clone();
    let k2 = cf_key.clone();
    let content = Arc::new(Content::new(
        Arc::new(ctx.paths.clone()),
        net.downloader.clone(),
        instances.clone(),
        Arc::new(move |i| a.lock().unwrap().iter().any(|x| x == i)),
        Arc::new(move || Some(k2.lock().unwrap().clone()).filter(|s| !s.is_empty())),
        Arc::new(mr),
        Arc::new(cf),
        if host_ok {
            Arc::new(|_: &str| true)
        } else {
            Arc::new(|u: &str| vx_content::content::types::download_host_ok(&json!(u)))
        },
    ));
    server.file(
        "/v2/projects",
        &j(json!([{"id": "AAA", "title": "Alpha"}, {"id": "BBB", "title": "Beta Lib"}])),
    );
    server.file("/cdn/AAA-2.0.jar", &jar());
    server.file("/cdn/BBB-1.0.jar", &lib());
    World {
        _home: home,
        ctx,
        instances,
        instance,
        content,
        server,
        cf_key,
        active,
        net,
    }
}

pub fn publish_alpha(w: &World, deps: Vec<(&str, Option<&str>, &str)>) {
    let h = w.server.base.clone();
    let mut a2 = mver("a2", "AAA", "2.0", &h);
    a2.date = "2026-03-01T00:00:00Z";
    a2.deps = deps;
    let mut a3 = mver("a3", "AAA", "3.0-beta", &h);
    a3.channel = "beta";
    a3.date = "2026-05-01T00:00:00Z";
    w.server.file(
        "/v2/project/AAA/version",
        &j(json!([
            mver("a1", "AAA", "1.0", &h).json(),
            a2.json(),
            a3.json()
        ])),
    );
    let mut b1 = mver("b1", "BBB", "1.0", &h);
    b1.body = lib();
    w.server
        .file("/v2/project/BBB/version", &j(json!([b1.json()])));
}

pub fn run_install(
    w: &World,
    source: &str,
    pid: &str,
    kind: &str,
    version_id: &str,
    world: &str,
    force: bool,
    instance: Option<&Value>,
) -> vx_core::VxResult<Value> {
    let task = Task::detached("t", vx_core::events::EventBus::new());
    w.content.install(
        instance.unwrap_or(&w.instance)["id"].as_str().unwrap(),
        source,
        pid,
        kind,
        version_id,
        world,
        force,
        &task,
        "",
    )
}

pub fn install(w: &World) -> vx_core::VxResult<Value> {
    run_install(w, "modrinth", "AAA", "mod", "", "", false, None)
}

pub fn modrinth_hit(pid: &str, slug: &str) -> Value {
    json!({"project_id": pid, "slug": slug, "title": "Alpha", "description": "d", "author": "me", "icon_url": "", "downloads": 5,
        "display_categories": ["optimization"], "versions": ["1.21.1"], "categories": ["fabric", "quilt"], "date_modified": "2026-01-01T00:00:00Z"})
}

pub fn cf_mod(mid: i64, slug: &str, indexes: &[(&str, i64)]) -> Value {
    json!({"id": mid, "name": "Alpha CF", "slug": slug, "summary": "s", "downloadCount": 9, "authors": [{"name": "you"}],
        "logo": {"thumbnailUrl": "https://media.forgecdn.net/x.png"}, "links": {"websiteUrl": "https://www.curseforge.com/minecraft/mc-mods/alpha"},
        "latestFilesIndexes": indexes.iter().map(|(v, m)| json!({"gameVersion": v, "modLoader": m, "fileId": 1})).collect::<Vec<_>>(), "allowModDistribution": true})
}

pub fn search(w: &World, f: impl FnOnce(&mut SearchOwned)) -> vx_core::VxResult<Value> {
    let mut a = SearchOwned {
        query: "".into(),
        kind: "mod".into(),
        sources: vec!["modrinth".into(), "curseforge".into()],
        mc: "1.21.1".into(),
        loader: "fabric".into(),
        category: "".into(),
        sort: "relevance".into(),
        page: 0,
        show_incompatible: false,
    };
    f(&mut a);
    w.content.search(&SearchArgs {
        query: &a.query,
        kind: &a.kind,
        sources: &a.sources,
        mc: &a.mc,
        loader: &a.loader,
        category: &a.category,
        sort: &a.sort,
        page: a.page,
        show_incompatible: a.show_incompatible,
    })
}

pub struct SearchOwned {
    pub query: String,
    pub kind: String,
    pub sources: Vec<String>,
    pub mc: String,
    pub loader: String,
    pub category: String,
    pub sort: String,
    pub page: i64,
    pub show_incompatible: bool,
}

pub struct CfFile<'a> {
    pub fid: i64,
    pub mid: i64,
    pub name: &'a str,
    pub rel: i64,
    pub date: &'a str,
    pub url: Option<&'a str>,
    pub deps: Vec<(i64, i64)>,
    pub games: Vec<&'a str>,
    pub body: Vec<u8>,
    pub host: String,
}

pub fn cf_file<'a>(fid: i64, mid: i64, name: &'a str, host: &str) -> CfFile<'a> {
    CfFile {
        fid,
        mid,
        name,
        rel: 1,
        date: "2026-02-01T00:00:00Z",
        url: Some("auto"),
        deps: vec![],
        games: vec!["1.21.1", "Fabric"],
        body: jar(),
        host: host.into(),
    }
}

impl CfFile<'_> {
    pub fn json(&self) -> Value {
        json!({"id": self.fid, "modId": self.mid, "displayName": self.name, "fileName": format!("{}.jar", self.name), "releaseType": self.rel, "fileDate": self.date,
            "fileLength": self.body.len(), "downloadUrl": match self.url { Some("auto") => json!(format!("{}/cdn/{}.jar", self.host, self.name)), Some(u) => json!(u), None => Value::Null },
            "isAvailable": true, "gameVersions": self.games, "hashes": [{"value": sha1(&self.body), "algo": 1}, {"value": "md5", "algo": 2}],
            "dependencies": self.deps.iter().map(|(d, r)| json!({"modId": d, "relationType": r})).collect::<Vec<_>>()})
    }
}
