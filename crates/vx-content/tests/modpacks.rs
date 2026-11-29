//! Port of tests/test_modpacks.py: parsing, safety, resolving, install, update planning and update/undo, export, all
//! against the Python fake sites. `read_pack` is also compared with Python's through the oracle.
mod contentfx;
use contentfx::*;
use serde_json::{json, Value};
use sha2::{Digest, Sha512};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use vx_content::content::curseforge::CurseForge;
use vx_content::content::modrinth::Modrinth;
use vx_content::modpack::export::Exporter;
use vx_content::modpack::files::PackFiles;
use vx_content::modpack::formats::read_pack;
use vx_content::modpack::resolve::{attribution, resolve, Lookups};
use vx_content::modpack::state::{plan_update, read_record};
use vx_content::modpack::{GameMeta, Modpacks};
use vx_content::services::Sites;
use vx_core::testing::Oracle;
use vx_core::VxResult;

fn newjar() -> Vec<u8> {
    b"PK\x03\x04 pretend new jar ".repeat(400)
}
fn s512(b: &[u8]) -> String {
    hex::encode(Sha512::digest(b))
}

fn mr_entry(path: &str, body: &[u8], url: &str, env: Option<Value>) -> Value {
    let mut e = json!({"path": path, "hashes": {"sha1": sha1(body), "sha512": s512(body)}, "downloads": [url], "fileSize": body.len()});
    if let Some(env) = env {
        e["env"] = env
    }
    e
}

fn build(path: &Path, index: Option<Value>, extra: &[(&str, &str)], name: &str) -> PathBuf {
    let mut z = zip::ZipWriter::new(std::fs::File::create(path).unwrap());
    let o = zip::write::SimpleFileOptions::default()
        .compression_method(zip::CompressionMethod::Deflated);
    if let Some(i) = index {
        z.start_file(name, o).unwrap();
        z.write_all(i.to_string().as_bytes()).unwrap();
    }
    for (n, d) in extra {
        z.start_file(*n, o).unwrap();
        z.write_all(d.as_bytes()).unwrap();
    }
    z.finish().unwrap();
    path.to_path_buf()
}

fn index(files: Vec<Value>) -> Value {
    json!({"formatVersion": 1, "game": "minecraft", "versionId": "1.0", "name": "Quiet Pack", "files": files,
        "dependencies": {"minecraft": "1.21.1", "fabric-loader": "0.16.9"}})
}

struct Stub;
impl GameMeta for Stub {
    fn mc_known(&self, _mc: &str) -> VxResult<()> {
        Ok(())
    }
    fn resolve_loader(&self, _l: &str, _mc: &str, v: &str) -> VxResult<Value> {
        Ok(json!({"version": if v.is_empty() { "0.16.9" } else { v }}))
    }
}

struct Rig {
    w: World,
    packs: Arc<Modpacks>,
    sites: Arc<Sites>,
    tmp: tempfile::TempDir,
}

fn sites(w: &World) -> Arc<Sites> {
    let cache = Arc::new(vx_net::apicache::ApiCache::new(w.ctx.paths.db_file()));
    let key: Arc<dyn Fn() -> VxResult<String> + Send + Sync> =
        Arc::new(|| Ok("secret-key".to_string()));
    Arc::new(Sites {
        modrinth: Arc::new(Modrinth::new(
            cache.clone(),
            &format!("{}/v2", w.server.base),
        )),
        curseforge: Arc::new(CurseForge::new(
            cache,
            key,
            &format!("{}/v1", w.server.base),
        )),
    })
}

fn packs_with(
    w: &World,
    s: &Arc<Sites>,
    host_ok: Arc<vx_content::modpack::resolve::HostOk>,
) -> Arc<Modpacks> {
    let files = Arc::new(PackFiles::new(w.ctx.paths.tmp_dir()));
    Arc::new(Modpacks::with_hosts(
        Arc::new(w.ctx.paths.clone()),
        w.net.downloader.clone(),
        w.instances.clone(),
        w.content.clone(),
        Arc::new(Stub),
        {
            let a = w.active.clone();
            Arc::new(move |i| a.lock().unwrap().iter().any(|x| x == i))
        },
        s.clone(),
        files,
        Box::new(|_| true),
        host_ok,
    ))
}

fn rig() -> Option<Rig> {
    let w = contentfx::build(fake::FakeServer::start()?, true);
    let s = sites(&w);
    let packs = packs_with(&w, &s, Arc::new(|_, _| true));
    Some(Rig {
        w,
        packs,
        sites: s,
        tmp: tempfile::tempdir().unwrap(),
    })
}

fn task() -> Arc<vx_core::tasks::Task> {
    vx_core::tasks::Task::detached("t", vx_core::events::EventBus::new())
}

fn site(w: &World) -> Vec<Value> {
    let h = &w.server.base;
    w.server.file("/cdn/a.jar", &jar());
    w.server.file("/cdn/b.jar", &lib());
    vec![
        mr_entry("mods/a.jar", &jar(), &format!("{h}/cdn/a.jar"), None),
        mr_entry(
            "mods/b.jar",
            &lib(),
            &format!("{h}/cdn/b.jar"),
            Some(json!({"client": "optional", "server": "required"})),
        ),
    ]
}

fn err(r: VxResult<Value>) -> vx_core::VxError {
    r.expect_err("expected a refusal")
}

// --- parsing and safety ---
#[test]
fn reads_mrpack_and_overrides() {
    let t = tempfile::tempdir().unwrap();
    let p = build(
        &t.path().join("a.mrpack"),
        Some(index(vec![mr_entry(
            "mods/a.jar",
            &jar(),
            "https://cdn.modrinth.com/data/AAA/versions/v1/a.jar",
            Some(json!({"client": "optional", "server": "required"})),
        )])),
        &[
            ("overrides/config/a.toml", "x=1"),
            ("client-overrides/options.txt", "y"),
            ("server-overrides/s.txt", "z"),
            ("overrides/run.bat", "echo"),
        ],
        "modrinth.index.json",
    );
    let pack = read_pack(&p).unwrap();
    assert_eq!(
        (
            pack["format"].as_str(),
            pack["mc_version"].as_str(),
            pack["loader"].as_str(),
            pack["loader_version"].as_str()
        ),
        (
            Some("mrpack"),
            Some("1.21.1"),
            Some("fabric"),
            Some("0.16.9")
        )
    );
    assert_eq!(pack["files"][0]["client"], "optional");
    let mut paths: Vec<&str> = pack["overrides"]
        .as_array()
        .unwrap()
        .iter()
        .map(|o| o["path"].as_str().unwrap())
        .collect();
    paths.sort();
    assert_eq!(paths, ["config/a.toml", "options.txt", "run.bat"]);
}

#[test]
fn reads_curseforge() {
    let t = tempfile::tempdir().unwrap();
    let manifest = json!({"manifestType": "minecraftModpack", "name": "CF", "version": "2", "author": "me", "minecraft": {"version": "1.20.1", "modLoaders": [{"id": "forge-47.2.0", "primary": true}]},
        "files": [{"projectID": 10, "fileID": 20, "required": true}, {"projectID": 11, "fileID": 21, "required": false}], "overrides": "overrides"});
    let pack = read_pack(&build(
        &t.path().join("c.zip"),
        Some(manifest),
        &[("overrides/a.txt", "1")],
        "manifest.json",
    ))
    .unwrap();
    assert_eq!(
        (
            pack["format"].as_str(),
            pack["loader"].as_str(),
            pack["loader_version"].as_str()
        ),
        (Some("curseforge"), Some("forge"), Some("47.2.0"))
    );
    assert_eq!(
        pack["cf_files"]
            .as_array()
            .unwrap()
            .iter()
            .map(|f| f["required"].as_bool().unwrap())
            .collect::<Vec<_>>(),
        [true, false]
    );
}

type Mutate = fn(&mut Value);
const BAD_INDEXES: [(&str, Mutate); 6] = [
    ("unsafe", |i| i["files"][0]["path"] = json!("../evil.jar")),
    ("reserved", |i| {
        i["files"][0]["path"] = json!(".vortex/modpack.json")
    }),
    ("checksum", |i| {
        i["files"][0]["hashes"] = json!({"sha1": "zz"})
    }),
    ("link", |i| i["files"][0]["downloads"] = json!([])),
    ("format", |i| i["formatVersion"] = json!(2)),
    ("mc", |i| i["dependencies"]["minecraft"] = json!("../1")),
];

#[test]
fn bad_index_is_refused() {
    let t = tempfile::tempdir().unwrap();
    for (why, mutate) in BAD_INDEXES {
        let mut idx = index(vec![mr_entry(
            "mods/a.jar",
            &jar(),
            "https://cdn.modrinth.com/x",
            None,
        )]);
        mutate(&mut idx);
        let e = read_pack(&build(
            &t.path().join(format!("{why}.mrpack")),
            Some(idx),
            &[],
            "modrinth.index.json",
        ))
        .unwrap_err();
        assert_eq!(e.code, "validation", "{why}");
    }
}

#[test]
fn not_a_pack_or_not_a_zip() {
    let t = tempfile::tempdir().unwrap();
    assert_eq!(
        read_pack(&build(
            &t.path().join("e.mrpack"),
            None,
            &[("x.txt", "1")],
            ""
        ))
        .unwrap_err()
        .code,
        "validation"
    );
    std::fs::write(t.path().join("n.mrpack"), b"not a zip").unwrap();
    assert_eq!(
        read_pack(&t.path().join("n.mrpack")).unwrap_err().code,
        "validation"
    );
}

#[test]
fn zip_slip_override_is_refused() {
    let t = tempfile::tempdir().unwrap();
    let p = build(
        &t.path().join("s.mrpack"),
        Some(index(vec![])),
        &[("overrides/../../escape.txt", "x")],
        "modrinth.index.json",
    );
    assert_eq!(read_pack(&p).unwrap_err().code, "validation");
}

/// Every archive above, and a few more, must give Python's answer (same error text, same parsed pack).
#[test]
fn read_pack_equals_python() {
    let Some(mut py) = Oracle::start() else {
        return;
    };
    let t = tempfile::tempdir().unwrap();
    let good = index(vec![
        mr_entry(
            "mods/a.jar",
            &jar(),
            "https://cdn.modrinth.com/data/AAA/versions/v1/a.jar",
            Some(json!({"client": "optional", "server": "unsupported"})),
        ),
        mr_entry("Mods/B.jar", &lib(), "https://cdn.modrinth.com/x", None),
    ]);
    let mut cases: Vec<(String, PathBuf)> = vec![];
    let mut add = |n: &str, p: PathBuf| cases.push((n.to_string(), p));
    add(
        "good",
        build(
            &t.path().join("good.mrpack"),
            Some(good.clone()),
            &[
                ("overrides/config/a.toml", "x=1"),
                ("client-overrides/config/a.toml", "client"),
                ("overrides/Run.BAT", "z"),
                ("overrides/.vortex/x", "q"),
            ],
            "modrinth.index.json",
        ),
    );
    add(
        "good2",
        build(
            &t.path().join("good2.mrpack"),
            Some(good),
            &[
                ("overrides/config/a.toml", "x=1"),
                ("client-overrides/config/a.toml", "client"),
            ],
            "modrinth.index.json",
        ),
    );
    for (why, mutate) in BAD_INDEXES {
        let mut idx = index(vec![mr_entry(
            "mods/a.jar",
            &jar(),
            "https://cdn.modrinth.com/x",
            None,
        )]);
        mutate(&mut idx);
        add(
            why,
            build(
                &t.path().join(format!("{why}.mrpack")),
                Some(idx),
                &[],
                "modrinth.index.json",
            ),
        );
    }
    let mut dup = index(vec![
        mr_entry("mods/a.jar", &jar(), "https://cdn.modrinth.com/x", None),
        mr_entry("MODS/A.jar", &jar(), "https://cdn.modrinth.com/x", None),
    ]);
    add(
        "dup",
        build(
            &t.path().join("dup.mrpack"),
            Some(dup.clone()),
            &[],
            "modrinth.index.json",
        ),
    );
    dup["dependencies"]["quilt-loader"] = json!("0.1");
    add(
        "two-loaders",
        build(
            &t.path().join("two.mrpack"),
            Some(dup),
            &[],
            "modrinth.index.json",
        ),
    );
    let mut extra = index(vec![]);
    extra["dependencies"] =
        json!({"minecraft": "1.20.1", "weird": "1", "a": "1", "b": "2", "c": "3"});
    add(
        "unknown-deps",
        build(
            &t.path().join("unk.mrpack"),
            Some(extra),
            &[],
            "modrinth.index.json",
        ),
    );
    let cf = |loaders: Value, overrides: Value, files: Value| {
        let mut m = json!({"manifestType": "minecraftModpack", "name": "  CF  ", "version": "2", "author": "me", "minecraft": {"version": "1.20.1", "modLoaders": loaders}, "files": files});
        if !overrides.is_null() {
            m["overrides"] = overrides
        }
        m
    };
    let f2 = json!([{"projectID": 10, "fileID": 20}, {"projectID": 11, "fileID": 20}, {"projectID": 11, "fileID": 21, "required": false}]);
    add(
        "cf",
        build(
            &t.path().join("cf.zip"),
            Some(cf(
                json!([{"id": "forge-47.2.0"}, {"id": "fabric-0.1", "primary": true}]),
                json!("data"),
                f2.clone(),
            )),
            &[("data/a.txt", "1"), ("overrides/b.txt", "2")],
            "manifest.json",
        ),
    );
    add(
        "cf-bad-loader",
        build(
            &t.path().join("cfbl.zip"),
            Some(cf(json!([{"id": "liteloader-1"}]), Value::Null, f2.clone())),
            &[],
            "manifest.json",
        ),
    );
    add(
        "cf-bad-folder",
        build(
            &t.path().join("cfbf.zip"),
            Some(cf(json!([]), json!("a/b"), f2.clone())),
            &[],
            "manifest.json",
        ),
    );
    add(
        "cf-bad-file",
        build(
            &t.path().join("cfbad.zip"),
            Some(cf(
                json!([]),
                Value::Null,
                json!([{"projectID": 0, "fileID": 1}]),
            )),
            &[],
            "manifest.json",
        ),
    );
    add(
        "cf-type",
        build(
            &t.path().join("cft.zip"),
            Some(json!({"manifestType": "x", "minecraft": {"version": "1.20.1"}, "files": []})),
            &[],
            "manifest.json",
        ),
    );
    add(
        "none",
        build(&t.path().join("none.zip"), None, &[("x.txt", "1")], ""),
    );
    std::fs::write(t.path().join("n.zip"), b"nope").unwrap();
    add("not-zip", t.path().join("n.zip"));
    for (name, path) in &cases {
        let want = py.call(json!({"op": "read_pack", "path": path.to_string_lossy()}));
        let got = match read_pack(path) {
            Ok(p) => json!({"ok": p}),
            Err(e) => json!({"err": {"code": e.code, "message": e.message}}),
        };
        if want.get("ok").is_some() {
            assert_eq!(want["ok"], got["ok"], "{name}");
        } else {
            assert_eq!(want["err"]["message"], got["err"]["message"], "{name}");
            assert_eq!(want["err"]["code"], got["err"]["code"], "{name}");
        }
    }
}

// --- resolving ---
#[test]
fn attribution_reads_the_cdn_link() {
    assert_eq!(
        attribution("https://cdn.modrinth.com/data/AAA/versions/v1/a.jar"),
        ("modrinth".into(), "AAA".into(), "v1".into())
    );
    assert_eq!(
        attribution("https://example.com/data/AAA/versions/v1/a.jar"),
        ("modpack".into(), String::new(), String::new())
    );
}

struct Nothing;
impl Lookups for Nothing {
    fn titles(&self, _: &[String]) -> VxResult<std::collections::HashMap<String, String>> {
        Ok(Default::default())
    }
    fn files_by_ids(&self, _: &[String]) -> VxResult<std::collections::HashMap<String, Value>> {
        Ok(Default::default())
    }
    fn projects_by_ids(&self, _: &[String]) -> VxResult<std::collections::HashMap<String, Value>> {
        Ok(Default::default())
    }
    fn files_by_hashes(&self, _: &[String]) -> VxResult<std::collections::HashMap<String, Value>> {
        Ok(Default::default())
    }
}

#[test]
fn untrusted_download_host_is_skipped_not_fetched() {
    let t = tempfile::tempdir().unwrap();
    let pack = read_pack(&build(
        &t.path().join("h.mrpack"),
        Some(index(vec![mr_entry(
            "mods/a.jar",
            &jar(),
            "https://evil.example/a.jar",
            None,
        )])),
        &[],
        "modrinth.index.json",
    ))
    .unwrap();
    let res = resolve(
        &pack,
        &Nothing,
        &vx_content::modpack::resolve::default_host_ok,
    )
    .unwrap();
    assert_eq!(res["items"], json!([]));
    assert_eq!(res["skipped"][0]["code"], "bad_host");
}

struct CfFake;
impl Lookups for CfFake {
    fn titles(&self, _: &[String]) -> VxResult<std::collections::HashMap<String, String>> {
        Ok(Default::default())
    }
    fn files_by_ids(&self, _: &[String]) -> VxResult<std::collections::HashMap<String, Value>> {
        Ok([("10", json!({"project_id": "1", "name": "a.jar", "url": "https://edge.forgecdn.net/files/a.jar", "size": 5, "sha1": "a".repeat(40), "available": true})),
            ("11", json!({"project_id": "2", "name": "b.jar", "url": null, "size": 5, "sha1": "b".repeat(40), "available": true}))].into_iter().map(|(k, v)| (k.to_string(), v)).collect())
    }
    fn projects_by_ids(&self, _: &[String]) -> VxResult<std::collections::HashMap<String, Value>> {
        Ok([
            ("1", json!({"name": "One", "class_id": 6, "page": ""})),
            ("2", json!({"name": "Two", "class_id": 6, "page": ""})),
        ]
        .into_iter()
        .map(|(k, v)| (k.to_string(), v))
        .collect())
    }
    fn files_by_hashes(&self, _: &[String]) -> VxResult<std::collections::HashMap<String, Value>> {
        Ok(Default::default())
    }
}

#[test]
fn curseforge_manual_download_and_missing_are_skipped() {
    let pack = json!({"format": "curseforge", "cf_files": [{"project_id": "1", "file_id": "10", "required": true}, {"project_id": "2", "file_id": "11", "required": true},
        {"project_id": "3", "file_id": "12", "required": true}]});
    let res = resolve(
        &pack,
        &CfFake,
        &vx_content::modpack::resolve::default_host_ok,
    )
    .unwrap();
    assert_eq!(
        res["items"]
            .as_array()
            .unwrap()
            .iter()
            .map(|i| i["title"].as_str().unwrap())
            .collect::<Vec<_>>(),
        ["One"]
    );
    let mut codes: Vec<&str> = res["skipped"]
        .as_array()
        .unwrap()
        .iter()
        .map(|s| s["code"].as_str().unwrap())
        .collect();
    codes.sort();
    assert_eq!(codes, ["manual_download", "missing"]);
}

// --- install ---
#[test]
fn install_from_file_creates_instance_and_records() {
    let Some(r) = rig() else { return };
    let files = site(&r.w);
    let src = build(
        &r.tmp.path().join("q.mrpack"),
        Some(index(files)),
        &[("overrides/config/q.toml", "k=1")],
        "modrinth.index.json",
    );
    let handle = r.packs.pick(&src).unwrap()["handle"]
        .as_str()
        .unwrap()
        .to_string();
    let review = r.packs.review(&handle).unwrap();
    assert_eq!(review["files"], 1);
    assert_eq!(
        review["optional"]
            .as_array()
            .unwrap()
            .iter()
            .map(|o| o["path"].as_str().unwrap())
            .collect::<Vec<_>>(),
        ["mods/b.jar"]
    );
    assert_eq!(review["overrides"]["files"], 1);
    let opts = json!({"name": "Quiet", "optional": ["mods/b.jar"]})
        .as_object()
        .unwrap()
        .clone();
    let (inst, job) = r.packs.prepare_install(&handle, &opts).unwrap();
    job(&task()).unwrap();
    let game =
        r.w.instances
            .game_dir(inst["id"].as_str().unwrap())
            .unwrap();
    assert_eq!(std::fs::read(game.join("mods/a.jar")).unwrap(), jar());
    assert_eq!(std::fs::read(game.join("mods/b.jar")).unwrap(), lib());
    assert_eq!(
        std::fs::read_to_string(game.join("config/q.toml")).unwrap(),
        "k=1"
    );
    let rec = read_record(&game).unwrap();
    assert_eq!(rec["name"], "Quiet Pack");
    assert_eq!(
        rec["files"].as_object().unwrap().keys().collect::<Vec<_>>(),
        ["mods/a.jar", "mods/b.jar"]
    );
    assert_eq!(rec["overrides"]["config/q.toml"], sha1(b"k=1"));
    assert_eq!(
        r.packs.info(inst["id"].as_str().unwrap()).unwrap()["can_update"],
        false
    );
    assert!(
        r.packs.files.get(&handle).is_err(),
        "the archive is dropped after install"
    );
    assert!(!std::fs::read_dir(r.w.ctx.paths.tmp_dir())
        .unwrap()
        .flatten()
        .any(|e| e.file_name().to_string_lossy().starts_with("modpack-")));
}

#[test]
fn failed_install_removes_the_new_instance() {
    let Some(r) = rig() else { return };
    let mut files = site(&r.w);
    files[0]["hashes"] = json!({"sha1": "0".repeat(40), "sha512": "0".repeat(128)}); // wrong checksum
    let handle = r
        .packs
        .pick(&build(
            &r.tmp.path().join("bad.mrpack"),
            Some(index(files)),
            &[],
            "modrinth.index.json",
        ))
        .unwrap()["handle"]
        .as_str()
        .unwrap()
        .to_string();
    let (inst, job) = r
        .packs
        .prepare_install(&handle, &Default::default())
        .unwrap();
    assert!(job(&task()).is_err());
    let (good, _) = r.w.instances.list();
    assert!(good.iter().all(|i| i["id"] != inst["id"]));
}

#[test]
fn skipped_files_and_programs_need_confirmation() {
    let Some(r) = rig() else { return };
    let bad = mr_entry("mods/a.jar", &jar(), "https://evil.example/a.jar", None);
    let packs = packs_with(&r.w, &r.sites, Arc::new(|_, u| !u.contains("evil")));
    let handle = packs
        .pick(&build(
            &r.tmp.path().join("s.mrpack"),
            Some(index(vec![bad])),
            &[("overrides/run.bat", "x")],
            "modrinth.index.json",
        ))
        .unwrap()["handle"]
        .as_str()
        .unwrap()
        .to_string();
    let e = packs
        .prepare_install(&handle, &Default::default())
        .err()
        .unwrap();
    assert_eq!(e.details["needs"], "accept_skipped");
    let e = packs
        .prepare_install(
            &handle,
            json!({"accept_skipped": true}).as_object().unwrap(),
        )
        .err()
        .unwrap();
    assert_eq!(e.details["needs"], "accept_programs");
}

#[test]
fn handles_are_validated() {
    let Some(r) = rig() else { return };
    for bad in ["../x", "", &"g".repeat(16), &"a".repeat(15)] {
        assert_eq!(
            r.packs.files.get(bad).unwrap_err().code,
            if bad.is_empty() || bad.len() != 16 || bad.contains('/') || bad.contains('g') {
                "validation"
            } else {
                "not_found"
            }
        );
    }
}

// --- update planner ---
fn item(path: &str, body: &[u8], pid: &str, optional: bool) -> Value {
    json!({"path": path, "source": "modrinth", "project_id": pid, "optional": optional, "title": path, "kind": "mod", "version_id": "v",
        "file": {"name": path.rsplit('/').next().unwrap(), "url": "https://cdn.modrinth.com/x", "size": body.len(), "sha1": sha1(body), "sha512": null}})
}

#[test]
fn plan_keeps_player_edits_and_removals() {
    let t = tempfile::tempdir().unwrap();
    let game = t.path().join("g");
    std::fs::create_dir_all(game.join("mods")).unwrap();
    std::fs::create_dir_all(game.join("config")).unwrap();
    std::fs::write(game.join("mods/keep.jar"), b"mine").unwrap(); // player replaced it
    std::fs::write(game.join("mods/old.jar"), jar()).unwrap(); // untouched, pack drops it
    std::fs::write(game.join("mods/same.jar"), jar()).unwrap();
    std::fs::write(game.join("config/c.toml"), "player").unwrap();
    let e = |pid: &str| json!({"sha1": sha1(&jar()), "source": "modrinth", "project_id": pid});
    let old = json!({"files": {"mods/keep.jar": e("K"), "mods/old.jar": e("O"), "mods/same.jar": e("S"), "mods/gone.jar": e("G")}, "overrides": {"config/c.toml": sha1(b"pack1")}});
    let items = [
        item("mods/keep.jar", &newjar(), "K", false),
        item("mods/same.jar", &jar(), "S", false),
        item("mods/gone.jar", &newjar(), "G", false),
        item("mods/new.jar", &newjar(), "N", false),
    ];
    let plan = plan_update(
        &old,
        &items,
        &[json!({"path": "config/c.toml", "sha1": sha1(b"pack2")})],
        &game,
    )
    .unwrap();
    let inst: Vec<(&str, &str)> = plan["install"]
        .as_array()
        .unwrap()
        .iter()
        .map(|i| (i["path"].as_str().unwrap(), i["action"].as_str().unwrap()))
        .collect();
    assert_eq!(
        inst,
        [("mods/keep.jar", "replace"), ("mods/new.jar", "install")]
    );
    assert_eq!(plan["remove"], json!(["mods/old.jar"]));
    assert_eq!(
        (
            plan["removed_by_player"].as_u64(),
            plan["kept_overrides"].as_u64(),
            plan["write"].clone()
        ),
        (Some(1), Some(1), json!([]))
    );
}

#[test]
fn plan_follows_renamed_files_of_the_same_project() {
    let t = tempfile::tempdir().unwrap();
    let game = t.path().join("g");
    std::fs::create_dir_all(game.join("mods")).unwrap();
    std::fs::write(game.join("mods/lib-1.jar"), jar()).unwrap();
    let old = json!({"files": {"mods/lib-1.jar": {"sha1": sha1(&jar()), "source": "modrinth", "project_id": "L"}}, "overrides": {}});
    let plan = plan_update(
        &old,
        &[item("mods/lib-2.jar", &newjar(), "L", false)],
        &[],
        &game,
    )
    .unwrap();
    assert_eq!(plan["install"][0]["replaces"], "mods/lib-1.jar");
    assert_eq!(plan["remove"], json!([]));
}

// --- update + undo through the fake sites ---
fn mver_for(vid: &str, number: &str, body: &[u8], filename: &str, host: &str) -> Value {
    let mut v = mver(vid, "PACK", number, host);
    v.body = body.to_vec();
    v.filename = Some(filename);
    v.json()
}

fn pack_bytes(dir: &Path, files: Vec<Value>, extra: &[(&str, &str)], tag: &str) -> Vec<u8> {
    std::fs::read(build(
        &dir.join(format!("{tag}.mrpack")),
        Some(index(files)),
        extra,
        "modrinth.index.json",
    ))
    .unwrap()
}

#[test]
fn update_changes_files_and_undo_restores() {
    let Some(r) = rig() else { return };
    let (w, h) = (&r.w, r.w.server.base.clone());
    let files = site(w);
    w.server.file("/cdn/a2.jar", &newjar());
    let v1 = pack_bytes(
        r.tmp.path(),
        files[..1].to_vec(),
        &[("overrides/config/q.toml", "k=1")],
        "v1",
    );
    let v2 = pack_bytes(
        r.tmp.path(),
        vec![
            mr_entry("mods/a.jar", &newjar(), &format!("{h}/cdn/a2.jar"), None),
            files[1].clone(),
        ],
        &[("overrides/config/q.toml", "k=2")],
        "v2",
    );
    w.server.file("/cdn/pack1.mrpack", &v1);
    w.server.file("/cdn/pack2.mrpack", &v2);
    w.server.file(
        "/v2/version/v1",
        &j(mver_for("v1", "1.0", &v1, "pack1.mrpack", &h)),
    );
    w.server.file(
        "/v2/version/v2",
        &j(mver_for("v2", "2.0", &v2, "pack2.mrpack", &h)),
    );
    let (handle, fetch) = r.packs.fetch("modrinth", "PACK", "v1").unwrap();
    fetch(&task()).unwrap();
    let (inst, job) = r
        .packs
        .prepare_install(&handle, json!({"name": "Q"}).as_object().unwrap())
        .unwrap();
    job(&task()).unwrap();
    let iid = inst["id"].as_str().unwrap();
    let game = w.instances.game_dir(iid).unwrap();
    assert_eq!(r.packs.info(iid).unwrap()["can_update"], true);
    assert_eq!(std::fs::read(game.join("mods/a.jar")).unwrap(), jar());
    std::fs::write(game.join("config/q.toml"), "k=1").unwrap();
    let out = r.packs.update(iid, "v2", &task()).unwrap();
    assert_eq!(std::fs::read(game.join("mods/a.jar")).unwrap(), newjar());
    assert_eq!(
        std::fs::read_to_string(game.join("config/q.toml")).unwrap(),
        "k=2"
    );
    assert!(!game.join("mods/b.jar").exists());
    assert_eq!(read_record(&game).unwrap()["version_id"], "v2");
    let change = w.content.snapshots.list(iid).unwrap()[0].clone();
    w.content
        .snapshots
        .undo(iid, change["id"].as_str().unwrap())
        .unwrap();
    assert_eq!(std::fs::read(game.join("mods/a.jar")).unwrap(), jar());
    assert_eq!(
        std::fs::read_to_string(game.join("config/q.toml")).unwrap(),
        "k=1"
    );
    assert_eq!(out["changed"], 1);
    assert_eq!(read_record(&game).unwrap()["version_id"], "v1");
}

// --- export ---
fn exporter(r: &Rig) -> Exporter {
    let a = r.w.active.clone();
    Exporter {
        paths: Arc::new(r.w.ctx.paths.clone()),
        instances: r.w.instances.clone(),
        store: r.w.content.store.clone(),
        look: r.sites.clone(),
        is_active: Arc::new(move |i| a.lock().unwrap().iter().any(|x| x == i)),
    }
}

#[test]
fn export_mrpack_lists_known_files_and_filters_secrets() {
    let Some(r) = rig() else { return };
    let w = &r.w;
    publish_alpha(w, vec![("BBB", None, "required")]);
    install(w).unwrap();
    let iid = w.instance["id"].as_str().unwrap().to_string();
    let game = w.instances.game_dir(&iid).unwrap();
    std::fs::write(game.join("mods/hand.jar"), b"PK mine").unwrap();
    std::fs::create_dir_all(game.join("config")).unwrap();
    std::fs::write(game.join("config/a.toml"), "x=1").unwrap();
    std::fs::write(game.join("config/api_token.txt"), "secret").unwrap();
    std::fs::create_dir_all(game.join("saves")).unwrap();
    std::fs::write(game.join("saves/level.dat"), "world").unwrap();
    let h = &w.server.base;
    w.server.post("/v2/version_files", json!({sha1(&jar()): {"project_id": "AAA", "id": "a2", "files": [{"hashes": {"sha1": sha1(&jar()), "sha512": s512(&jar())}, "url": format!("{h}/cdn/AAA-2.0.jar"), "filename": "AAA-2.0.jar", "size": jar().len()}]}}));
    let ex = exporter(&r);
    let opts = json!({"format": "mrpack", "name": "My Pack", "version": "1.0"});
    let prev = ex.preview(&iid, &opts).unwrap();
    assert_eq!(
        (prev["listed"].as_u64(), prev["config_files"].as_u64()),
        (Some(1), Some(1))
    );
    assert!(prev["left_out_count"].as_u64().unwrap() >= 2);
    let out = ex.write(&iid, &opts, &task()).unwrap();
    let mut zf = zip::ZipArchive::new(
        std::fs::File::open(
            w.ctx
                .paths
                .exports_dir()
                .join(out["file"].as_str().unwrap()),
        )
        .unwrap(),
    )
    .unwrap();
    let names: Vec<String> = zf.file_names().map(String::from).collect();
    let idx: Value = serde_json::from_reader(zf.by_name("modrinth.index.json").unwrap()).unwrap();
    assert_eq!(
        idx["files"]
            .as_array()
            .unwrap()
            .iter()
            .map(|f| f["path"].as_str().unwrap())
            .collect::<Vec<_>>(),
        ["mods/AAA-2.0.jar"]
    );
    assert_eq!(
        idx["dependencies"],
        json!({"minecraft": "1.21.1", "fabric-loader": "0.16.9"})
    );
    assert!(names.contains(&"overrides/config/a.toml".to_string()));
    assert!(!names
        .iter()
        .any(|n| n.contains("token") || n.contains("saves") || n.contains("hand.jar")));
    let again = ex.write(&iid, &json!({"format": "mrpack", "name": "My Pack", "version": "1.0", "include_other": true}), &task()).unwrap();
    let z2 = zip::ZipArchive::new(
        std::fs::File::open(
            w.ctx
                .paths
                .exports_dir()
                .join(again["file"].as_str().unwrap()),
        )
        .unwrap(),
    )
    .unwrap();
    assert!(z2.file_names().any(|n| n == "overrides/mods/hand.jar"));
    assert_ne!(again["file"], out["file"]);
    assert_eq!(
        read_pack(
            &w.ctx
                .paths
                .exports_dir()
                .join(out["file"].as_str().unwrap())
        )
        .unwrap()["name"],
        "My Pack"
    );
}

#[test]
fn export_refuses_a_running_instance_and_bad_format() {
    let Some(r) = rig() else { return };
    let ex = exporter(&r);
    let iid = r.w.instance["id"].as_str().unwrap().to_string();
    r.w.active.lock().unwrap().push(iid.clone());
    assert_eq!(
        err(ex.write(&iid, &json!({"format": "mrpack"}), &task())).code,
        "validation"
    );
    assert_eq!(
        err(ex.preview(&iid, &json!({"format": "exe"}))).code,
        "validation"
    );
}

#[allow(dead_code)]
fn unused(_: Mutex<()>) {}

#[test]
fn export_curseforge_lists_cf_files_by_id_and_never_bundles_them_or_logs() {
    let Some(r) = rig() else { return };
    let w = &r.w;
    let iid = w.instance["id"].as_str().unwrap().to_string();
    let game = w.instances.game_dir(&iid).unwrap();
    std::fs::create_dir_all(game.join("mods")).unwrap();
    std::fs::create_dir_all(game.join("config")).unwrap();
    std::fs::write(game.join("mods/cf.jar"), jar()).unwrap();
    std::fs::write(game.join("mods/hand.jar"), b"PK mine").unwrap();
    std::fs::write(game.join("config/a.toml"), "x=1").unwrap();
    std::fs::write(game.join("config/debug.log"), "noise").unwrap(); // ".log" is on the secret list: never bundled
    let mut entries = serde_json::Map::new();
    entries.insert("mods/cf.jar".into(), json!({"kind": "mod", "source": "curseforge", "project_id": "123", "version_id": "456", "title": "CF mod"}));
    w.content.store.put(&iid, &entries, &[]).unwrap();
    let ex = exporter(&r);
    let opts = json!({"format": "curseforge", "name": "My CF Pack", "version": "2.0", "author": "me", "include_other": true});
    let prev = ex.preview(&iid, &opts).unwrap();
    assert_eq!(
        (
            prev["listed"].as_u64(),
            prev["bundled"].as_u64(),
            prev["config_files"].as_u64()
        ),
        (Some(1), Some(1), Some(1))
    );
    let out = ex.write(&iid, &opts, &task()).unwrap();
    assert!(out["file"].as_str().unwrap().ends_with(".zip"));
    let path = w
        .ctx
        .paths
        .exports_dir()
        .join(out["file"].as_str().unwrap());
    let mut zf = zip::ZipArchive::new(std::fs::File::open(&path).unwrap()).unwrap();
    let names: Vec<String> = zf.file_names().map(String::from).collect();
    let m: Value = serde_json::from_reader(zf.by_name("manifest.json").unwrap()).unwrap();
    assert_eq!(
        m["files"],
        json!([{"projectID": 123, "fileID": 456, "required": true}])
    );
    assert_eq!(
        (
            m["manifestType"].clone(),
            m["name"].clone(),
            m["author"].clone()
        ),
        (json!("minecraftModpack"), json!("My CF Pack"), json!("me"))
    );
    assert_eq!(
        m["minecraft"]["modLoaders"],
        json!([{"id": "fabric-0.16.9", "primary": true}])
    );
    assert!(
        names.contains(&"overrides/config/a.toml".to_string())
            && names.contains(&"overrides/mods/hand.jar".to_string())
    );
    assert!(
        !names
            .iter()
            .any(|n| n.contains("cf.jar") || n.ends_with(".log")),
        "CurseForge files travel by reference only: {names:?}"
    );
    // and the archive reads back as a pack
    let back = read_pack(&path).unwrap();
    assert_eq!(
        (
            back["format"].as_str(),
            back["loader"].as_str(),
            back["loader_version"].as_str()
        ),
        (Some("curseforge"), Some("fabric"), Some("0.16.9"))
    );
}
