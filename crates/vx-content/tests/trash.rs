//! Port of test_trash.py: move, restore, never overwrite, expiry, size cap, path safety, audit.
mod common;
use common::*;
use serde_json::{json, Value};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use vx_content::trash::Trash;
use vx_core::fsutil::write_json;

struct T {
    env: Env,
    trash: Trash,
    events: Arc<Mutex<Vec<Value>>>,
    game: PathBuf,
    iid: String,
}

fn setup(max_mb: i64) -> T {
    let env = Env::new();
    let events: Arc<Mutex<Vec<Value>>> = Arc::default();
    let bus = vx_core::events::EventBus::new();
    let e2 = events.clone();
    bus.subscribe(
        move |_, d| e2.lock().unwrap().push(d.clone()),
        Some("trash"),
    );
    let act = env.active.clone();
    let trash = Trash::new(
        env.paths.clone(),
        env.audit.clone(),
        move || json!({"keep_days": 7, "max_mb": max_mb}),
        Some(Arc::new(bus)),
        move |i| act.lock().unwrap().iter().any(|x| x == i),
    );
    let iid = Env::id(&env.a);
    let game = env.instances.game_dir(&iid).unwrap();
    T {
        env,
        trash,
        events,
        game,
        iid,
    }
}

impl T {
    fn file(&self, rel: &str, data: &[u8]) -> PathBuf {
        let p = self.game.join(rel);
        std::fs::create_dir_all(p.parent().unwrap()).unwrap();
        std::fs::write(&p, data).unwrap();
        p
    }
    fn put(&self, p: &Path, kind: &str) -> vx_core::VxResult<Value> {
        self.trash.put(
            kind,
            p,
            &p.file_name().unwrap().to_string_lossy(),
            &self.iid,
            None,
        )
    }
}

#[test]
fn put_moves_the_file_and_lists_it_with_original_path_and_size() {
    let t = setup(512);
    let p = t.file("mods/a.jar", &b"abc".repeat(50));
    let item = t.put(&p, "mod").unwrap();
    assert!(!p.exists());
    assert_eq!(item["size"], 150);
    let orig = item["original"].as_str().unwrap();
    assert!(
        orig.ends_with("minecraft/mods/a.jar")
            && orig.starts_with("instances/")
            && !Path::new(orig).is_absolute()
    );
    assert_eq!(t.trash.list()[0]["id"], item["id"]);
    assert_eq!(t.events.lock().unwrap().last().unwrap()["count"], 1);
}

#[test]
fn restore_puts_it_back_and_never_overwrites() {
    let t = setup(512);
    let p = t.file("mods/a.jar", b"old");
    let item = t.put(&p, "file").unwrap();
    t.file("mods/a.jar", b"new");
    let e = t.trash.restore(&item["id"], "ask").unwrap_err();
    assert_eq!(e.code, "trash_conflict");
    assert!(std::fs::read(&p).unwrap() == b"new" && !t.trash.list().is_empty());
    let done = t.trash.restore(&item["id"], "copy").unwrap();
    assert!(
        done["renamed"] == true
            && std::fs::read(p.parent().unwrap().join("a (restored).jar")).unwrap() == b"old"
    );
    assert_eq!(std::fs::read(&p).unwrap(), b"new");
    assert!(t.trash.list().is_empty());
    assert_eq!(
        t.trash.restore(&item["id"], "ask").unwrap_err().code,
        "not_found"
    );
}

#[test]
fn restore_a_folder_and_an_instance() {
    let t = setup(512);
    let world = t.game.join("saves/W");
    std::fs::create_dir_all(world.join("region")).unwrap();
    std::fs::write(world.join("level.dat"), b"1").unwrap();
    let item = t.put(&world, "world").unwrap();
    assert!(item["is_dir"] == true && !world.exists());
    t.trash.restore(&item["id"], "ask").unwrap();
    assert!(world.join("level.dat").is_file());
    let folder = t.env.instances.dir(&t.iid).unwrap();
    let inst = t
        .trash
        .put("instance", &folder, "Alpha", &t.iid, None)
        .unwrap();
    assert!(t.env.instances.get(&t.iid).is_err());
    t.trash.restore(&inst["id"], "ask").unwrap();
    assert_eq!(t.env.instances.get(&t.iid).unwrap()["name"], "Alpha");
}

#[test]
fn restore_refused_when_its_instance_is_gone_or_running() {
    let t = setup(512);
    let item = t.put(&t.file("mods/a.jar", &[0; 100]), "file").unwrap();
    t.env.set_active(&t.iid);
    assert!(t
        .trash
        .restore(&item["id"], "ask")
        .unwrap_err()
        .message
        .contains("Stop the game"));
    t.env.active.lock().unwrap().clear();
    std::fs::remove_dir_all(t.env.instances.dir(&t.iid).unwrap()).unwrap();
    assert!(t
        .trash
        .restore(&item["id"], "ask")
        .unwrap_err()
        .message
        .contains("no longer exists"));
}

#[test]
fn a_tampered_meta_path_cannot_escape() {
    let t = setup(512);
    let item = t.put(&t.file("mods/a.jar", &[0; 100]), "file").unwrap();
    let id = item["id"].as_str().unwrap();
    let mf = t.env.paths.trash_dir().join(id).join("meta.json");
    for bad in [
        "../../outside.jar",
        "instances/../../outside.jar",
        "/etc/passwd",
        "backups/x/y.zip",
        "C:/Windows/x.dll",
    ] {
        let mut meta = rd(&mf);
        meta["rel"] = json!(bad);
        write_json(&mf, &meta, false).unwrap();
        assert_eq!(
            t.trash.restore(&item["id"], "copy").unwrap_err().code,
            "validation",
            "{bad}"
        );
    }
    assert!(t.env.paths.trash_dir().join(id).join("item").exists());
    assert!(!t
        .env
        .paths
        .root
        .parent()
        .unwrap()
        .join("outside.jar")
        .exists());
}

#[test]
fn bad_ids_outside_sources_links_and_kinds_are_refused() {
    let t = setup(512);
    for bad in [
        json!("../x"),
        json!(""),
        json!("a b"),
        json!(5),
        json!(null),
    ] {
        assert_eq!(
            t.trash.restore(&bad, "ask").unwrap_err().code,
            "validation",
            "{bad}"
        );
    }
    let outside = t.env._tmp.path().join("elsewhere.txt");
    std::fs::write(&outside, "x").unwrap();
    assert!(t
        .trash
        .put("file", &outside, "x", "", None)
        .unwrap_err()
        .message
        .contains("inside"));
    assert_eq!(
        t.trash
            .put("file", &t.env.paths.config_file(), "x", "", None)
            .map(|_| ())
            .unwrap_err()
            .code,
        "validation"
    );
    let a = t.file("a.txt", b"x");
    assert_eq!(
        t.trash.put("bogus", &a, "x", "", None).unwrap_err().code,
        "validation"
    );
    #[cfg(unix)]
    {
        let target = t.env._tmp.path().join("secret.txt");
        std::fs::write(&target, "s").unwrap();
        let link = t.game.join("mods/link.jar");
        std::fs::create_dir_all(link.parent().unwrap()).unwrap();
        std::os::unix::fs::symlink(&target, &link).unwrap();
        assert!(t.put(&link, "file").unwrap_err().message.contains("Links"));
        assert_eq!(std::fs::read_to_string(&target).unwrap(), "s");
    }
}

#[test]
fn expired_items_are_purged_and_fresh_ones_kept() {
    let t = setup(512);
    let (old, new) = (
        t.put(&t.file("a.bin", &[0; 100]), "file").unwrap(),
        t.put(&t.file("b.bin", &[0; 100]), "file").unwrap(),
    );
    let mf = t
        .env
        .paths
        .trash_dir()
        .join(old["id"].as_str().unwrap())
        .join("meta.json");
    let mut meta = rd(&mf);
    meta["trashed_at"] = json!(vx_core::now() - 8.0 * 86400.0);
    write_json(&mf, &meta, false).unwrap();
    assert_eq!(t.trash.enforce(""), 1);
    assert_eq!(
        t.trash
            .list()
            .iter()
            .map(|i| i["id"].clone())
            .collect::<Vec<_>>(),
        [new["id"].clone()]
    );
    assert!(t
        .env
        .audit
        .tail(50)
        .iter()
        .any(|e| e["action"] == "purge" && e["reason"] == "expired"));
}

fn sparse(p: &Path, bytes: u64) {
    std::fs::File::create(p).unwrap().set_len(bytes).unwrap();
}

#[test]
fn size_cap_purges_oldest_first_and_oversize_is_refused() {
    let t = setup(256);
    let mb = 1024u64 * 1024;
    let mut ids = vec![];
    for n in 0..3 {
        let p = t.game.join(format!("f{n}.bin"));
        sparse(&p, 100 * mb);
        ids.push(t.put(&p, "file").unwrap()["id"].clone());
        std::thread::sleep(std::time::Duration::from_millis(10));
    }
    let left: Vec<Value> = t.trash.list().iter().map(|i| i["id"].clone()).collect();
    assert!(!left.contains(&ids[0]) && left.contains(&ids[1]) && left.contains(&ids[2]));
    assert!(t.trash.stats()["size"].as_u64().unwrap() <= 256 * mb);
    let big = t.game.join("big.bin");
    sparse(&big, 257 * mb);
    let e = t.put(&big, "file").unwrap_err();
    assert_eq!(e.code, "trash_too_big");
    assert!(big.exists());
}

#[test]
fn purge_empty_audit_orphans_and_tree_size() {
    let t = setup(512);
    let (a, b) = (
        t.put(&t.file("a.bin", &[0; 100]), "file").unwrap(),
        t.put(&t.file("b.bin", &[0; 100]), "file").unwrap(),
    );
    let _ = b;
    t.trash.purge(&a["id"]).unwrap();
    assert!(
        !t.env
            .paths
            .trash_dir()
            .join(a["id"].as_str().unwrap())
            .exists()
            && t.trash.list().len() == 1
    );
    assert_eq!(t.trash.empty().unwrap(), 1);
    let actions: Vec<String> = t
        .env
        .audit
        .tail(20)
        .iter()
        .map(|e| e["action"].as_str().unwrap().to_string())
        .collect();
    assert!(
        actions.iter().filter(|a| *a == "trash").count() == 2
            && actions.contains(&"purge".into())
            && actions.contains(&"empty".into())
    );
    let item = t.put(&t.file("mods/a.jar", &[0; 10]), "mod").unwrap();
    t.trash.restore(&item["id"], "ask").unwrap();
    let text = std::fs::read_to_string(t.env.paths.audit_file()).unwrap();
    assert!(
        text.contains("\"action\":\"trash\"")
            && text.contains("\"action\":\"restore\"")
            && !text.contains(t.env.paths.root.to_str().unwrap())
    );
    let orphan = t.env.paths.trash_dir().join("deadbeef");
    std::fs::create_dir_all(&orphan).unwrap();
    std::fs::write(orphan.join("item"), "x").unwrap();
    std::fs::File::open(&orphan)
        .unwrap()
        .set_modified(std::time::SystemTime::now() - std::time::Duration::from_secs(7200))
        .unwrap();
    t.trash.enforce("");
    assert!(!orphan.exists());
}

#[test]
fn a_server_folder_goes_to_the_trash_and_comes_back_to_the_same_path() {
    let t = setup(512);
    let dir = t.env.paths.servers_dir().join("abc");
    std::fs::create_dir_all(dir.join("world")).unwrap();
    std::fs::write(dir.join("server.json"), b"{}").unwrap();
    let item = t.put(&dir, "server").unwrap();
    assert!(!dir.exists());
    assert_eq!(item["kind"], "server");
    t.trash.restore(&item["id"], "ask").unwrap();
    assert!(dir.join("server.json").is_file() && dir.join("world").is_dir());
    assert!(t.trash.list().is_empty());
}

#[test]
fn a_server_is_never_restored_under_a_renamed_folder() {
    let t = setup(512);
    let dir = t.env.paths.servers_dir().join("abc");
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("server.json"), b"old").unwrap();
    let item = t.put(&dir, "server").unwrap();
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("server.json"), b"new").unwrap();
    for mode in ["ask", "copy"] {
        let e = t.trash.restore(&item["id"], mode).unwrap_err();
        assert_eq!(e.code, "trash_conflict");
        assert_eq!(e.message, "A server with this folder already exists");
    }
    assert!(t.trash.check_restorable(&item["id"]).is_err());
    assert_eq!(std::fs::read(dir.join("server.json")).unwrap(), b"new");
    assert!(!t.env.paths.servers_dir().join("abc (restored)").exists());
    assert_eq!(t.trash.list().len(), 1);
}
