//! Ports of test_world_trash.py, test_worlds.py (world list, backups), test_removal.py and the core of
//! test_world_transfer.py. Fixtures come from worldfx.py / worldmovefx.py (tests/common).
mod common;
use common::*;
use serde_json::json;
use std::sync::atomic::Ordering;
use vx_content::fsx;
use vx_content::removal::Removal;
use vx_content::trash::Trash;
use vx_content::world_trash::DAY as WDAY;
use vx_core::fsutil::write_json;

fn trash_one(env: &Env, folder: &str) -> serde_json::Value {
    let w = env.w(&env.a, folder);
    env.trash.put(&Env::id(&env.a), &w, "delete", None).unwrap()
}

#[test]
fn put_moves_the_world_and_records_when() {
    let env = Env::new();
    let w = env.world(&env.a, "World1", 5000, "Cozy", "1.21.4", 4189, false);
    let item = env.trash.put(&Env::id(&env.a), &w, "delete", None).unwrap();
    assert!(!env.saves(&env.a).join("World1").exists());
    let home = env.trash.root.join(item["id"].as_str().unwrap());
    let meta = rd(&home.join("meta.json"));
    assert!(home.join("world/level.dat").is_file() && meta["state"] == "ready");
    assert_eq!(meta["deleted_at"].as_f64().unwrap(), env.clock.now());
    assert_eq!(
        meta["purge_at"].as_f64().unwrap(),
        env.clock.now() + 7.0 * DAY
    );
    assert_eq!(meta["world_name"], "Cozy");
    assert_eq!(meta["data_version"], 4189);
    let row = &env.trash.list()[0];
    assert_eq!(row["seconds_left"].as_f64().unwrap(), 7.0 * DAY);
    assert!(row["instance_exists"] == true && row["world_name"] == "Cozy");
    assert!(env
        .audit
        .tail(50)
        .iter()
        .any(|e| e["action"] == "world_trash"));
}

#[test]
fn purge_timing_and_notices() {
    let env = Env::new();
    let (a, b) = (trash_one(&env, "A"), trash_one(&env, "B"));
    env.clock.advance(6.0 * DAY - 1.0);
    assert_eq!(env.trash.tick()["purged"], 0);
    assert!(env.notices.lock().unwrap().is_empty());
    env.clock.advance(2.0);
    assert_eq!(env.trash.tick()["warned"], 2);
    assert_eq!(env.trash.tick()["warned"], 0);
    assert!(env
        .notices
        .lock()
        .unwrap()
        .iter()
        .all(|n| n.0.contains("will be deleted tomorrow") && n.1 == "warning"));
    env.clock.advance(DAY - 2.0);
    assert_eq!(env.trash.tick()["purged"], 0);
    env.clock.advance(1.0);
    assert_eq!(env.trash.tick()["purged"], 2);
    assert!(env.trash.list().is_empty());
    assert_eq!(
        env.notices.lock().unwrap().last().unwrap().0,
        "2 worlds were permanently deleted"
    );
    assert!(
        !env.trash.root.join(a["id"].as_str().unwrap()).exists()
            && !env.trash.root.join(b["id"].as_str().unwrap()).exists()
    );
    assert!(env
        .audit
        .tail(50)
        .iter()
        .any(|e| e["action"] == "world_purge" && e["reason"] == "expired"));
}

#[test]
fn next_event_drives_the_clock() {
    use vx_content::world_trash::next_wait;
    let env = Env::new();
    assert!(env.trash.next_event().is_none());
    assert_eq!(next_wait(None, 0.0), 3600.0);
    trash_one(&env, "World1");
    assert_eq!(env.trash.next_event().unwrap(), env.clock.now() + 6.0 * DAY);
    assert_eq!(
        next_wait(Some(env.clock.now() + 5.0), env.clock.now()),
        60.0
    );
    assert_eq!(
        next_wait(Some(env.clock.now() + 3.0 * DAY), env.clock.now()),
        3600.0
    );
}

#[test]
fn launcher_closed_for_weeks_purges_on_next_start() {
    let env = Env::new();
    trash_one(&env, "World1");
    env.clock.advance(30.0 * DAY);
    assert_eq!(env.trash.tick()["purged"], 1);
    assert!(env
        .notices
        .lock()
        .unwrap()
        .last()
        .unwrap()
        .0
        .ends_with("was permanently deleted"));
}

#[test]
fn clock_moved_backwards_never_purges_early() {
    let env = Env::new();
    trash_one(&env, "World1");
    env.clock.advance(-40.0 * DAY);
    assert_eq!(env.trash.tick()["purged"], 0);
    assert_eq!(
        env.trash.list()[0]["seconds_left"].as_f64().unwrap(),
        7.0 * DAY
    );
    env.clock.advance(40.0 * DAY + 7.0 * DAY - 10.0);
    assert_eq!(env.trash.tick()["purged"], 0);
}

#[test]
fn retention_setting_is_clamped_and_applies_to_items() {
    let env = Env::new();
    trash_one(&env, "World1");
    env.cfg.lock().unwrap()["keep_days"] = json!(99);
    assert_eq!(env.trash.retention(), 30.0 * WDAY);
    env.cfg.lock().unwrap()["keep_days"] = json!(1);
    env.clock.advance(DAY);
    assert_eq!(env.trash.tick()["purged"], 1);
}

#[test]
fn interrupted_purge_is_finished() {
    let env = Env::new();
    let item = trash_one(&env, "World1");
    let id = item["id"].as_str().unwrap();
    std::fs::rename(
        env.trash.root.join(id),
        env.trash.root.join(format!(".purging-{id}")),
    )
    .unwrap();
    assert!(env.trash.list().is_empty());
    env.trash.tick();
    assert!(!env.trash.root.join(format!(".purging-{id}")).exists());
}

#[test]
fn interrupted_move_in_is_rolled_back_or_adopted() {
    let env = Env::new();
    let item = trash_one(&env, "World1");
    let home = env.trash.root.join(item["id"].as_str().unwrap());
    std::fs::create_dir(home.join("world.part")).unwrap();
    std::fs::write(home.join("meta.json"), "{broken").unwrap();
    env.trash.recover();
    assert!(!home.join("world.part").exists());
    let meta = rd(&home.join("meta.json"));
    assert!(meta["reason"] == "adopted" && meta["world_name"] == "My World");
}

#[test]
fn purge_never_leaves_the_trash_folder() {
    let env = Env::new();
    let outside = env._tmp.path().join("precious");
    std::fs::create_dir_all(outside.join("keep")).unwrap();
    let item = trash_one(&env, "World1");
    let mf = env
        .trash
        .root
        .join(item["id"].as_str().unwrap())
        .join("meta.json");
    let mut meta = rd(&mf);
    meta["rel"] = json!("../../../precious");
    meta["folder"] = json!("../../precious");
    meta["instance_id"] = json!("../../x");
    write_json(&mf, &meta, false).unwrap();
    #[cfg(unix)]
    std::os::unix::fs::symlink(&outside, env.trash.root.join("0123456789ab")).unwrap();
    env.clock.advance(8.0 * DAY);
    env.trash.tick();
    env.trash.empty().unwrap();
    assert_eq!(
        env.trash
            .purge(&["0123456789ab".into()], "user")
            .unwrap_err()
            .code,
        "validation"
    );
    assert_eq!(
        env.trash
            .purge(&["../../precious".into()], "user")
            .unwrap_err()
            .code,
        "validation"
    );
    assert!(outside.join("keep").is_dir());
}

#[test]
fn tampered_metadata_never_steers_a_restore() {
    let env = Env::new();
    let item = trash_one(&env, "World1");
    let id = item["id"].as_str().unwrap();
    let mf = env.trash.root.join(id).join("meta.json");
    let mut meta = rd(&mf);
    meta["instance_id"] = json!("../../evil");
    meta["folder"] = json!("../../../etc/x");
    meta["rel"] = json!("/etc/passwd");
    meta["deleted_at"] = json!("soon");
    write_json(&mf, &meta, false).unwrap();
    assert_eq!(
        env.trash.restore(&json!(id), "", "ask").unwrap_err().code,
        "world_trash_no_instance"
    );
    let out = env
        .trash
        .restore(&json!(id), &Env::id(&env.b), "ask")
        .unwrap();
    assert_eq!(out["name"], "_.._.._etc_x");
    assert!(env.saves(&env.b).join("_.._.._etc_x/level.dat").is_file());
}

#[test]
fn restore_conflicts_ask_rename_replace() {
    let env = Env::new();
    let w = env.world(&env.a, "World1", 5000, "Old one", "1.21.4", 4189, false);
    let first = env.trash.put(&Env::id(&env.a), &w, "delete", None).unwrap();
    env.world(&env.a, "World1", 5000, "Newer one", "1.21.4", 4189, false);
    assert_eq!(
        env.trash.restore(&first["id"], "", "ask").unwrap_err().code,
        "world_conflict"
    );
    let out = env.trash.restore(&first["id"], "", "rename").unwrap();
    assert!(out["name"] == "World1 (2)" && out["renamed"] == true);
    let again = env
        .trash
        .put(
            &Env::id(&env.a),
            &env.saves(&env.a).join("World1"),
            "delete",
            None,
        )
        .unwrap();
    env.world(&env.a, "World1", 5000, "Third", "1.21.4", 4189, false);
    let out = env.trash.restore(&again["id"], "", "replace").unwrap();
    assert!(out["name"] == "World1" && !out["replaced_trash_id"].as_str().unwrap().is_empty());
    let rows: Vec<_> = env
        .trash
        .list()
        .iter()
        .map(|r| {
            (
                r["world_name"].as_str().unwrap().to_string(),
                r["reason"].as_str().unwrap().to_string(),
            )
        })
        .collect();
    assert_eq!(rows, vec![("Third".to_string(), "replace".to_string())]);
}

#[test]
fn missing_original_instance_asks_for_one() {
    let env = Env::new();
    let item = trash_one(&env, "World1");
    env.instances.delete(&Env::id(&env.a)).unwrap();
    assert_eq!(env.trash.list()[0]["instance_exists"], false);
    assert_eq!(
        env.trash.restore(&item["id"], "", "ask").unwrap_err().code,
        "world_trash_no_instance"
    );
    assert_eq!(
        env.trash
            .restore(&item["id"], &Env::id(&env.b), "ask")
            .unwrap()["instance_id"],
        Env::id(&env.b)
    );
}

#[test]
fn running_instance_and_bad_ids_are_refused() {
    let env = Env::new();
    let item = trash_one(&env, "World1");
    env.set_active(&Env::id(&env.a));
    let e = env.trash.restore(&item["id"], "", "ask").unwrap_err();
    assert!(e.message.contains("Stop the game"));
    for bad in [json!(""), json!("x".repeat(40)), json!("../x"), json!(null)] {
        let c = env.trash.restore(&bad, "", "ask").unwrap_err().code;
        assert!(c == "validation" || c == "not_found");
    }
}

#[test]
fn size_cap_warns_and_never_purges() {
    let env = Env::new();
    trash_one(&env, "A");
    trash_one(&env, "B");
    *env.trash.cap_override.lock().unwrap() = Some(6000);
    assert_eq!(env.trash.would_overflow(5000)["over"], true);
    let st = env.trash.stats();
    assert!(st["over_by"].as_i64().unwrap() > 0 && st["early"].as_array().unwrap().len() == 1);
    assert_eq!(env.trash.tick()["purged"], 0);
    assert_eq!(env.trash.list().len(), 2);
    assert!(env
        .notices
        .lock()
        .unwrap()
        .iter()
        .any(|n| n.0.contains("over its size limit")));
}

#[test]
fn across_volumes_copies_verifies_then_deletes() {
    let env = Env::new();
    env.same.store(false, Ordering::SeqCst);
    let w = env.w(&env.a, "World1");
    let item = env.trash.put(&Env::id(&env.a), &w, "delete", None).unwrap();
    assert!(!w.exists());
    let f = env
        .trash
        .root
        .join(item["id"].as_str().unwrap())
        .join("world/region/r.0.0.mca");
    assert_eq!(std::fs::metadata(f).unwrap().len(), 5000);
}

#[test]
fn half_deleted_source_is_finished_only_when_it_is_part_of_the_copy() {
    let env = Env::new();
    let item = trash_one(&env, "World1");
    let home = env.trash.root.join(item["id"].as_str().unwrap());
    let meta = rd(&home.join("meta.json"));
    let left = env.saves(&env.a).join("World1");
    std::fs::create_dir_all(left.join("region")).unwrap();
    std::fs::write(left.join("region/r.0.0.mca"), vec![1u8; 5000]).unwrap();
    let pending = |m: &serde_json::Value| {
        let mut m = m.clone();
        m["source_pending"] = json!({"instance_id": Env::id(&env.a), "folder": "World1"});
        m
    };
    write_json(&home.join("meta.json"), &pending(&meta), false).unwrap();
    env.trash.recover();
    assert!(!left.exists());
    std::fs::create_dir_all(left.join("new")).unwrap();
    std::fs::write(left.join("new/player.dat"), b"mine").unwrap();
    write_json(&home.join("meta.json"), &pending(&meta), false).unwrap();
    env.trash.recover();
    assert!(left.join("new/player.dat").is_file());
}

#[test]
fn generic_trash_leaves_the_world_trash_alone() {
    let env = Env::new();
    let item = trash_one(&env, "World1");
    let generic = Trash::new(
        env.paths.clone(),
        env.audit.clone(),
        || json!({"keep_days": 1, "max_mb": 256}),
        None,
        |_| false,
    );
    assert!(generic.list().is_empty());
    generic.enforce("");
    generic.empty().unwrap();
    assert!(env
        .trash
        .root
        .join(item["id"].as_str().unwrap())
        .join("world")
        .is_dir());
}

fn removal(env: &Env, generic: std::sync::Arc<Trash>, wt: bool) -> Removal {
    let a = env.active.clone();
    Removal::new(
        env.instances.clone(),
        env.worlds.clone(),
        env.backups.clone(),
        generic,
        env.audit.clone(),
        std::sync::Arc::new(move |i| a.lock().unwrap().iter().any(|x| x == i)),
        wt.then(|| env.trash.clone()),
    )
}

#[test]
fn removal_sends_worlds_to_the_world_trash() {
    let env = Env::new();
    let generic = std::sync::Arc::new(Trash::new(
        env.paths.clone(),
        env.audit.clone(),
        || json!({"keep_days": 7, "max_mb": 256}),
        None,
        |_| false,
    ));
    let r = removal(&env, generic, true);
    env.w(&env.a, "World1");
    let info = r.world_info(&Env::id(&env.a), &json!("World1")).unwrap();
    assert!(
        info["fits"] == true
            && info["world_trash"] == true
            && info["keep_days"] == 7
            && info["over_cap"] == false
    );
    for mode in ["trash", "permanent"] {
        let f = format!("W{mode}");
        env.w(&env.a, &f);
        let out = r.remove_world(&Env::id(&env.a), &json!(f), mode).unwrap();
        assert!(out["world_trash"] == true && out["mode"] == "trash");
    }
    assert_eq!(env.trash.list().len(), 2);
}

#[test]
fn instance_removal_trash_then_restore_and_permanent() {
    let env = Env::new();
    let generic = std::sync::Arc::new(Trash::new(
        env.paths.clone(),
        env.audit.clone(),
        || json!({"keep_days": 7, "max_mb": 256}),
        None,
        |_| false,
    ));
    let r = removal(&env, generic.clone(), false);
    let iid = Env::id(&env.a);
    let info = r.instance_info(&iid).unwrap();
    assert!(info["name"] == "Alpha" && info["needs_confirm"] == true);
    let out = r.remove_instance(&iid, "trash").unwrap();
    assert!(env.instances.get(&iid).is_err());
    generic.restore(&out["trash_id"], "ask").unwrap();
    assert_eq!(env.instances.get(&iid).unwrap()["name"], "Alpha");
    assert_eq!(
        r.remove_instance(&iid, "permanent").unwrap()["trash_id"],
        ""
    );
    assert!(env.instances.get(&iid).is_err());
    env.set_active(&Env::id(&env.b));
    assert!(r.remove_instance(&Env::id(&env.b), "trash").is_err());
    assert!(r.remove_instance(&Env::id(&env.b), "nope").is_err());
}

#[test]
fn permanent_world_delete_without_world_trash_is_audited() {
    let env = Env::new();
    let generic = std::sync::Arc::new(Trash::new(
        env.paths.clone(),
        env.audit.clone(),
        || json!({"keep_days": 7, "max_mb": 256}),
        None,
        |_| false,
    ));
    let r = removal(&env, generic.clone(), false);
    env.w(&env.a, "Alpha");
    assert_eq!(
        r.world_info(&Env::id(&env.a), &json!("Alpha")).unwrap()["needs_confirm"],
        true
    );
    let out = r
        .remove_world(&Env::id(&env.a), &json!("Alpha"), "permanent")
        .unwrap();
    assert_eq!(out["trash_id"], "");
    assert!(generic.list().is_empty() && !env.saves(&env.a).join("Alpha").exists());
    assert!(env
        .audit
        .tail(20)
        .iter()
        .any(|e| e["action"] == "delete" && e["kind"] == "world"));
}

// --- test_worlds.py ---
#[test]
fn world_list_reads_level_dat_and_names_are_contained() {
    let env = Env::new();
    env.w(&env.a, "World1");
    let bad = env.saves(&env.a).join("Broken");
    std::fs::create_dir_all(&bad).unwrap();
    std::fs::write(bad.join("level.dat"), b"junk").unwrap();
    std::fs::write(env.saves(&env.a).join("World1/icon.png"), b"not a png").unwrap();
    let list = env.worlds.list(&Env::id(&env.a)).unwrap();
    let w = list.iter().find(|w| w["folder"] == "World1").unwrap();
    assert!(
        w["title"] == "My World"
            && w["version"] == "1.21.4"
            && w["mode"] == "Survival"
            && w["damaged"] == false
    );
    assert_eq!(w["icon"], "");
    assert_eq!(w["size_exact"], true);
    assert!(list.iter().find(|w| w["folder"] == "Broken").unwrap()["damaged"] == true);
    for evil in ["../x", "a/b", "..\\x"] {
        assert!(env.worlds.path(&Env::id(&env.a), &json!(evil)).is_err());
    }
    assert!(env.worlds.path(&Env::id(&env.a), &json!(5)).is_err());
}

#[test]
fn world_backup_and_restore_never_overwrites() {
    let env = Env::new();
    env.w(&env.a, "World1");
    let iid = Env::id(&env.a);
    let t = env.task();
    let made = env
        .backups
        .create_world(&iid, &json!("World1"), &*t)
        .unwrap();
    let list = env.backups.list(&iid).unwrap();
    assert!(
        list.len() == 1
            && list[0]["kind"] == "world"
            && list[0]["world"] == "World1"
            && list[0]["id"] == made["id"]
    );
    // the lock file is never saved
    let z = std::fs::File::open(
        env.paths
            .backups_dir()
            .join(&iid)
            .join(format!("{}.zip", made["id"].as_str().unwrap())),
    )
    .unwrap();
    let names: Vec<String> = zip::ZipArchive::new(z)
        .unwrap()
        .file_names()
        .filter_map(Result::ok)
        .map(String::from)
        .collect();
    assert!(
        names.iter().all(|n| !n.ends_with("session.lock"))
            && names.contains(&"World1/level.dat".to_string())
    );
    let plan = env.backups.prepare_restore(&iid, &made["id"]).unwrap();
    assert_eq!(plan.name, "World1 (restored)");
    env.backups.run_restore(&plan, &*t).unwrap();
    assert!(env
        .saves(&env.a)
        .join("World1 (restored)/region/r.0.0.mca")
        .is_file());
    assert!(env.saves(&env.a).join("World1/level.dat").is_file());
    assert_eq!(
        env.backups.prepare_restore(&iid, &made["id"]).unwrap().name,
        "World1 (restored 2)"
    );
    env.backups.delete(&iid, &made["id"]).unwrap();
    assert!(env.backups.list(&iid).unwrap().is_empty());
    assert!(env.backups.delete(&iid, &json!("../x")).is_err());
}

#[test]
fn backup_refused_while_the_game_runs_and_cancel_leaves_nothing() {
    let env = Env::new();
    env.w(&env.a, "World1");
    let iid = Env::id(&env.a);
    env.set_active(&iid);
    let e = env
        .backups
        .create_world(&iid, &json!("World1"), &*env.task())
        .unwrap_err();
    assert!(e.message.contains("Stop the game first"));
    env.active.lock().unwrap().clear();
    let t = env.task();
    t.request_cancel("cancel");
    assert_eq!(
        env.backups
            .create_world(&iid, &json!("World1"), &*t)
            .unwrap_err()
            .code,
        "cancelled"
    );
    assert!(env.backups.list(&iid).unwrap().is_empty());
    let parts = std::fs::read_dir(env.paths.tmp_dir())
        .unwrap()
        .flatten()
        .filter(|e| e.file_name().to_string_lossy().ends_with(".part"))
        .count();
    assert_eq!(parts, 0);
}

#[test]
fn instance_backup_restores_as_a_new_instance() {
    let env = Env::new();
    let iid = Env::id(&env.a);
    let g = env.instances.game_dir(&iid).unwrap();
    std::fs::create_dir_all(g.join("mods")).unwrap();
    std::fs::create_dir_all(g.join("logs")).unwrap();
    std::fs::write(g.join("mods/a.jar"), b"jar").unwrap();
    std::fs::write(g.join("logs/latest.log"), b"log").unwrap();
    std::fs::write(g.parent().unwrap().join("content.json"), b"{}").unwrap();
    let t = env.task();
    let made = env.backups.create_instance(&iid, &*t).unwrap();
    let plan = env.backups.prepare_restore(&iid, &made["id"]).unwrap();
    assert_eq!(plan.name, "Alpha (restored)");
    env.backups.run_restore(&plan, &*t).unwrap();
    let ng = env.instances.game_dir(&plan.new_id).unwrap();
    assert!(ng.join("mods/a.jar").is_file() && !ng.join("logs").exists());
    assert!(ng.parent().unwrap().join("content.json").is_file());
    assert_eq!(
        env.instances.get(&plan.new_id).unwrap()["name"],
        "Alpha (restored)"
    );
}

/// test_hardening_runtime.py::test_files_from_before_1980_do_not_break_zips
#[test]
fn files_from_before_1980_do_not_break_backups() {
    let env = Env::new();
    let iid = Env::id(&env.a);
    let g = env.instances.game_dir(&iid).unwrap();
    std::fs::create_dir_all(g.join("mods")).unwrap();
    let old = g.join("mods/old.jar");
    std::fs::write(&old, b"x").unwrap();
    std::fs::File::open(&old)
        .unwrap()
        .set_modified(std::time::UNIX_EPOCH)
        .unwrap();
    let t = env.task();
    let made = env.backups.create_instance(&iid, &*t).unwrap();
    let plan = env.backups.prepare_restore(&iid, &made["id"]).unwrap();
    env.backups.run_restore(&plan, &*t).unwrap();
    let ng = env.instances.game_dir(&plan.new_id).unwrap();
    assert_eq!(std::fs::read(ng.join("mods/old.jar")).unwrap(), b"x");
}

// --- test_world_transfer.py ---
fn start(
    env: &Env,
    mode: &str,
    targets: serde_json::Value,
    folders: serde_json::Value,
    opts: serde_json::Value,
) -> vx_core::VxResult<serde_json::Value> {
    env.transfer.run(
        &Env::id(&env.a),
        &folders,
        &targets,
        mode,
        &opts,
        &env.task(),
    )
}

#[test]
fn copy_same_volume_keeps_the_source_and_undo_trashes_the_copy() {
    let env = Env::new();
    env.w(&env.a, "World1");
    let out = start(
        &env,
        "copy",
        json!([Env::id(&env.b)]),
        json!(["World1"]),
        json!({}),
    )
    .unwrap();
    assert_eq!(out["done"][0]["how"], "copy");
    assert!(
        env.saves(&env.a).join("World1/level.dat").is_file()
            && env.saves(&env.b).join("World1/level.dat").is_file()
    );
    assert!(!env.saves(&env.b).join("World1/session.lock").exists());
    let u = env
        .transfer
        .undo(out["undo_id"].as_str().unwrap(), &env.task())
        .unwrap();
    assert_eq!(u["undone"], 1);
    assert!(
        !env.saves(&env.b).join("World1").exists() && env.saves(&env.a).join("World1").is_dir()
    );
    assert_eq!(env.trash.list()[0]["reason"], "undo");
}

#[test]
fn move_same_volume_is_one_rename_and_undo_moves_it_back() {
    let env = Env::new();
    env.w(&env.a, "World1");
    let out = start(
        &env,
        "move",
        json!([Env::id(&env.b)]),
        json!(["World1"]),
        json!({}),
    )
    .unwrap();
    assert_eq!(out["done"][0]["how"], "rename");
    assert!(
        !env.saves(&env.a).join("World1").exists()
            && env.saves(&env.b).join("World1/level.dat").is_file()
    );
    env.transfer
        .undo(out["undo_id"].as_str().unwrap(), &env.task())
        .unwrap();
    assert!(
        env.saves(&env.a).join("World1/level.dat").is_file()
            && !env.saves(&env.b).join("World1").exists()
    );
}

#[test]
fn move_across_volumes_copies_verifies_and_trashes_the_source() {
    let env = Env::new();
    env.same.store(false, Ordering::SeqCst);
    env.w(&env.a, "World1");
    let out = start(
        &env,
        "move",
        json!([Env::id(&env.b)]),
        json!(["World1"]),
        json!({}),
    )
    .unwrap();
    assert_eq!(out["done"][0]["how"], "move_copy");
    assert!(
        !env.saves(&env.a).join("World1").exists()
            && env.saves(&env.b).join("World1/level.dat").is_file()
    );
    assert_eq!(env.trash.list()[0]["reason"], "move");
    env.transfer
        .undo(out["undo_id"].as_str().unwrap(), &env.task())
        .unwrap();
    assert!(env.saves(&env.a).join("World1/level.dat").is_file());
}

#[test]
fn cancel_cleans_up_the_temp_folder_and_sweep_removes_crash_leftovers() {
    let env = Env::new();
    env.w(&env.a, "World1");
    let t = env.task();
    t.request_cancel("cancel");
    assert!(env
        .transfer
        .run(
            &Env::id(&env.a),
            &json!(["World1"]),
            &json!([Env::id(&env.b)]),
            "copy",
            &json!({}),
            &t
        )
        .is_err());
    let left = std::fs::read_dir(env.saves(&env.b))
        .map(|r| r.flatten().count())
        .unwrap_or(0);
    assert_eq!(left, 0);
    let stale = env.saves(&env.b).join(".vortex-transfer-deadbeef");
    std::fs::create_dir_all(stale.join("x")).unwrap();
    assert_eq!(env.transfer.sweep(), 1);
    assert!(!stale.exists());
}

#[test]
fn conflicts_rename_skip_replace_with_backup() {
    let env = Env::new();
    env.w(&env.a, "World1");
    env.world(&env.b, "World1", 100, "Other", "1.21.4", 4189, false);
    let t = json!([Env::id(&env.b)]);
    let out = start(
        &env,
        "copy",
        t.clone(),
        json!(["World1"]),
        json!({"conflict": "skip"}),
    )
    .unwrap();
    assert_eq!(out["skipped"][0]["reason"], "exists");
    let out = start(&env, "copy", t.clone(), json!(["World1"]), json!({})).unwrap();
    assert_eq!(out["done"][0]["name"], "World1 (2)");
    let out = start(
        &env,
        "copy",
        t.clone(),
        json!(["World1"]),
        json!({"conflict": "replace", "backup_first": true}),
    )
    .unwrap();
    assert_eq!(out["done"][0]["name"], "World1");
    assert_eq!(env.backups.list(&Env::id(&env.b)).unwrap().len(), 1);
    assert_eq!(env.trash.list()[0]["reason"], "replace");
}

#[cfg(unix)]
#[test]
fn a_failed_replace_puts_the_old_world_back() {
    use std::os::unix::fs::PermissionsExt;
    // root reads through chmod 000, so the copy would not fail
    if unsafe { libc::geteuid() } == 0 {
        return;
    }
    let env = Env::new();
    let src = env.w(&env.a, "World1");
    let bad = src.join("region/r.1.1.mca");
    std::fs::write(&bad, b"x").unwrap();
    std::fs::set_permissions(&bad, std::fs::Permissions::from_mode(0o000)).unwrap();
    env.world(&env.b, "World1", 100, "Other", "1.21.4", 4189, false);
    let out = start(
        &env,
        "copy",
        json!([Env::id(&env.b)]),
        json!(["World1"]),
        json!({"conflict": "replace"}),
    )
    .unwrap();
    assert!(out["failed"][0]["error"].is_string());
    assert!(env.saves(&env.b).join("World1/level.dat").is_file());
    std::fs::set_permissions(&bad, std::fs::Permissions::from_mode(0o644)).unwrap();
}

#[test]
fn blocks_running_open_links_space_and_versions() {
    let env = Env::new();
    let _w = env.w(&env.a, "World1");
    let plan = |env: &Env| {
        env.transfer
            .plan(
                &Env::id(&env.a),
                &json!(["World1"]),
                &json!([Env::id(&env.b)]),
                "copy",
            )
            .unwrap()
    };
    env.set_active(&Env::id(&env.b));
    assert_eq!(plan(&env)["targets"][0]["blocked"][0], "target_running");
    let e = start(
        &env,
        "copy",
        json!([Env::id(&env.b)]),
        json!(["World1"]),
        json!({}),
    )
    .unwrap_err();
    assert_eq!(e.code, "transfer_blocked");
    assert!(e.message.contains("target instance"));
    env.active.lock().unwrap().clear();
    #[cfg(unix)]
    {
        std::os::unix::fs::symlink(env._tmp.path(), _w.join("evil")).unwrap();
        assert_eq!(plan(&env)["worlds"][0]["problem"], "links");
        std::fs::remove_file(_w.join("evil")).unwrap();
    }
    env.free.store(1000, Ordering::SeqCst);
    assert!(plan(&env)["targets"][0]["blocked"]
        .as_array()
        .unwrap()
        .iter()
        .any(|b| b == "no_space"));
    env.free.store(1 << 40, Ordering::SeqCst);
    // a newer world needs accept_risk
    env.world(&env.a, "Future", 100, "Future", "1.99", 9999, false);
    let e = start(
        &env,
        "copy",
        json!([Env::id(&env.b)]),
        json!(["Future"]),
        json!({}),
    )
    .unwrap_err();
    assert!(e.message.contains("newer"));
    assert!(start(
        &env,
        "copy",
        json!([Env::id(&env.b)]),
        json!(["Future"]),
        json!({"accept_risk": true})
    )
    .is_ok());
    assert!(env
        .transfer
        .plan(
            &Env::id(&env.a),
            &json!([]),
            &json!([Env::id(&env.b)]),
            "copy"
        )
        .is_err());
    assert!(env
        .transfer
        .plan(
            &Env::id(&env.a),
            &json!(["World1"]),
            &json!([Env::id(&env.a)]),
            "copy"
        )
        .is_err());
}

#[test]
fn folder_names_are_safe_on_every_os() {
    use vx_content::world_facts::sanitize_folder;
    for (i, o) in [
        ("a<b>c", "a_b_c"),
        ("CON", "CON_"),
        ("  ..x ", "x"),
        ("", "World"),
        ("...", "World"),
        ("nul.txt", "nul.txt_"),
    ] {
        assert_eq!(sanitize_folder(&json!(i)), o, "{i}");
    }
    assert_eq!(sanitize_folder(&json!("x".repeat(200))).len(), 80);
}

#[test]
fn tree_size_counts_files_and_stops_early() {
    let d = tempfile::tempdir().unwrap();
    for i in 0..5 {
        std::fs::write(d.path().join(format!("f{i}")), vec![0u8; 100]).unwrap();
    }
    assert_eq!(fsx::tree_size(d.path(), fsx::SIZE_STOP), 500);
    assert!(fsx::tree_size(d.path(), 0) >= 100);
    assert_eq!(fsx::tree_size(&d.path().join("missing"), fsx::SIZE_STOP), 0);
}
