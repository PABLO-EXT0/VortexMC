//! Cases from the Python suite that the other test files do not reach: the disk guard, size caps, pipes, linked metadata,
//! the opt-in Modrinth lookup, the game-files step, risky arguments in the audit log, and the bridge's option checks.

mod common;
#[path = "../../vx-net/tests/fake/mod.rs"]
mod fake;
use common::*;
use serde_json::{json, Map, Value};
use std::path::Path;
use std::sync::atomic::Ordering;
use std::sync::{Arc, Mutex};
use vx_core::events::EventBus;
use vx_core::tasks::Task;
use vx_import::bridge::{clean_source_options, clean_zip_options};
use vx_import::tree;

fn opts(v: Value) -> Map<String, Value> {
    v.as_object().unwrap().clone()
}

fn task() -> Arc<Task> {
    Task::detached("import", EventBus::new())
}

fn pack(root: &Path, extra_cfg: &str) -> std::path::PathBuf {
    let inst = root.join("Pack");
    put(
        &inst,
        "instance.cfg",
        format!("name=Pack\n{extra_cfg}").as_bytes(),
    );
    put(&inst, "mmc-pack.json", json!({"components": [{"uid": "net.minecraft", "version": "1.20.1"}, {"uid": "net.fabricmc.fabric-loader", "version": "0.15.0"}]}).to_string().as_bytes());
    put(&inst, "minecraft/mods/a.jar", b"jar-a");
    put(&inst, "minecraft/mods/b.jar.disabled", b"jar-b");
    put(&inst, "minecraft/options.txt", b"o");
    inst
}

fn id_of(env: &Env, folder: &Path) -> String {
    env.importers.add_folder(folder).unwrap()["sources"][0]["id"]
        .as_str()
        .unwrap()
        .to_string()
}

#[test]
fn the_disk_check_comes_first_and_creates_nothing() {
    let env = Env::new();
    let d = tempfile::tempdir().unwrap();
    let inst = pack(d.path(), "");
    let id = id_of(&env, &inst);
    env.free.store(1000, Ordering::SeqCst);
    let review = env.importers.review(&id).unwrap();
    assert_eq!(review["disk"]["ok"], false);
    let e = env
        .importers
        .prepare_install(
            &id,
            &opts(json!({"confirmed": true, "categories": ["mods"]})),
        )
        .err()
        .unwrap();
    assert_eq!(
        (e.code, e.message.as_str()),
        (
            "validation",
            "There is not enough free disk space for this import."
        )
    );
    assert_eq!(e.details["needs"], "disk");
    assert_eq!(env.instance_dirs(), Vec::<String>::new());
    env.free.store(u64::MAX / 2, Ordering::SeqCst);
    assert!(env
        .importers
        .prepare_install(
            &id,
            &opts(json!({"confirmed": true, "categories": ["mods"]}))
        )
        .is_ok());
}

#[test]
fn caps_stop_a_huge_source_with_a_message() {
    let d = tempfile::tempdir().unwrap();
    for n in 0..5 {
        put(d.path(), &format!("mods/m{n}.jar"), &[b'x'; 100]);
    }
    let none = |_: &str| false;
    let too_many =
        tree::walk_source(d.path(), &["mods"], &none, 3, u64::MAX, u64::MAX).unwrap_err();
    assert_eq!(
        too_many.message,
        "This folder has more than 3 files, which is too many to import."
    );
    let big = tree::walk_source(d.path(), &["mods"], &none, 100, u64::MAX, 50).unwrap_err();
    assert!(
        big.message.ends_with(" is too large to import."),
        "{}",
        big.message
    );
    let heavy = tree::walk_source(d.path(), &["mods"], &none, 100, 250, u64::MAX).unwrap_err();
    assert_eq!(heavy.message, "This folder holds too much data to import.");
    assert_eq!(
        tree::walk_source(d.path(), &["mods"], &none, 5, 500, 100)
            .unwrap()
            .files
            .len(),
        5
    );
    assert!(tree::is_mod_jar("mods/a.jar"));
    assert!(!tree::is_mod_jar("mods/sub/a.jar"));
}

#[test]
fn a_sparse_giant_is_refused_before_any_copy() {
    let env = Env::new();
    let d = tempfile::tempdir().unwrap();
    let inst = pack(d.path(), "");
    let giant = std::fs::File::create(inst.join("minecraft/mods/giant.jar")).unwrap();
    giant.set_len(5 * 1024 * 1024 * 1024).unwrap();
    let id = id_of(&env, &inst);
    let e = env.importers.review(&id).unwrap_err();
    assert_eq!(e.code, "validation");
    assert!(
        e.message.contains("giant.jar is too large to import."),
        "{}",
        e.message
    );
    assert_eq!(env.instance_dirs(), Vec::<String>::new());
}

#[cfg(unix)]
#[test]
fn pipes_are_left_out_not_read_and_linked_metadata_is_not_read() {
    let env = Env::new();
    let d = tempfile::tempdir().unwrap();
    let inst = pack(d.path(), "");
    let fifo =
        std::ffi::CString::new(inst.join("minecraft/mods/pipe.jar").to_str().unwrap()).unwrap();
    assert_eq!(unsafe { libc::mkfifo(fifo.as_ptr(), 0o600) }, 0);
    let id = id_of(&env, &inst);
    let review = env.importers.review(&id).unwrap(); // would hang if the pipe were opened
    assert!(
        review["problems"]
            .to_string()
            .contains("1 items cannot be imported"),
        "{}",
        review["problems"]
    );
    let (instance, job) = env
        .importers
        .prepare_install(
            &id,
            &opts(json!({"confirmed": true, "categories": ["mods"]})),
        )
        .unwrap();
    job.run(&task()).unwrap();
    let files = std::fs::read_dir(
        env.instances
            .game_dir(instance["id"].as_str().unwrap())
            .unwrap()
            .join("mods"),
    )
    .unwrap()
    .count();
    assert_eq!(files, 2, "the pipe is not copied");
    // instance.cfg that is a link is not read: the name falls back to the folder's
    let other = tempfile::tempdir().unwrap();
    put(other.path(), "real.cfg", b"name=Stolen\n");
    put(
        other.path(),
        "Linked/mmc-pack.json",
        br#"{"components":[{"uid":"net.minecraft","version":"1.20.1"}]}"#,
    );
    put(other.path(), "Linked/minecraft/mods/a.jar", b"x");
    std::os::unix::fs::symlink(
        other.path().join("real.cfg"),
        other.path().join("Linked/instance.cfg"),
    )
    .unwrap();
    let s = vx_import::sources::read_instance("prism", &other.path().join("Linked"));
    assert_eq!(s.name, "Linked");
    assert!(vx_import::tree::read_small(&other.path().join("Linked/instance.cfg"), 1000).is_none());
}

#[test]
fn the_game_files_step_runs_only_when_asked_and_never_undoes_the_import() {
    let calls: Arc<Mutex<Vec<String>>> = Arc::default();
    let mode = Arc::new(Mutex::new("ok"));
    let (c, m) = (calls.clone(), mode.clone());
    let env = Env::build("http://127.0.0.1:1/v2", move |imp| {
        imp.prepare = Some(Arc::new(move |id: &str, _t: &vx_core::tasks::SubTask| {
            c.lock().unwrap().push(id.to_string());
            match *m.lock().unwrap() {
                "ok" => Ok(json!({})),
                "cancel" => Err(vx_core::VxError::cancelled("Cancelled")),
                _ => Err(vx_core::VxError::network("Could not download the game")),
            }
        }));
    });
    let d = tempfile::tempdir().unwrap();
    let inst = pack(d.path(), "");
    let id = id_of(&env, &inst);
    let run = |extra: Value| {
        env.importers.review(&id).unwrap();
        let mut o = json!({"confirmed": true, "categories": ["mods"]});
        o.as_object_mut()
            .unwrap()
            .extend(extra.as_object().unwrap().clone());
        let (instance, job) = env.importers.prepare_install(&id, &opts(o)).unwrap();
        (instance, job.run(&task()))
    };
    let (_, out) = run(json!({}));
    assert_eq!(out.unwrap()["prepared"], false);
    assert!(calls.lock().unwrap().is_empty(), "not asked for, not run");
    let (instance, out) = run(json!({"prepare": true}));
    let out = out.unwrap();
    assert_eq!(
        (out["prepared"].clone(), calls.lock().unwrap().len()),
        (json!(true), 1)
    );
    assert_eq!(calls.lock().unwrap()[0], instance["id"]);
    *mode.lock().unwrap() = "fail";
    let (instance, out) = run(json!({"prepare": true}));
    let out = out.unwrap();
    assert_eq!(
        (out["prepared"].clone(), out["prepare_error"].clone()),
        (json!(false), json!("Could not download the game"))
    );
    assert!(
        env.instances.get(instance["id"].as_str().unwrap()).is_ok(),
        "a failed download keeps the imported instance"
    );
    *mode.lock().unwrap() = "cancel";
    let (instance, out) = run(json!({"prepare": true}));
    assert_eq!(out.unwrap_err().code, "cancelled");
    assert!(
        env.instances.get(instance["id"].as_str().unwrap()).is_ok(),
        "a cancel during the download keeps what was imported"
    );
}

#[cfg(unix)]
#[test]
fn java_and_arguments_need_their_own_tick_and_are_audited() {
    use std::os::unix::fs::PermissionsExt;
    let env = Env::new();
    let d = tempfile::tempdir().unwrap();
    put(d.path(), "bin/java", b"#!/bin/sh\n");
    std::fs::set_permissions(
        d.path().join("bin/java"),
        std::fs::Permissions::from_mode(0o755),
    )
    .unwrap();
    let java = d.path().join("bin/java");
    let inst = pack(&d.path().join("src"), &format!("OverrideJavaArgs=true\nJvmArgs=-javaagent:evil.jar -Dok=1\nOverrideJavaLocation=true\nJavaPath={}\nOverrideWindow=true\nMinecraftWinWidth=900\nMinecraftWinHeight=600\n", java.display()));
    let id = id_of(&env, &inst);
    let review = env.importers.review(&id).unwrap();
    assert_eq!(review["java"]["ok"], true);
    assert_eq!(review["args"][0]["level"], "red");
    let base = json!({"confirmed": true, "categories": ["mods"]});
    // nothing ticked: neither is applied (the window size is, it is not a risk)
    let (plain, job) = env
        .importers
        .prepare_install(&id, &opts(base.clone()))
        .unwrap();
    job.run(&task()).unwrap();
    let got = env.instances.get(plain["id"].as_str().unwrap()).unwrap();
    assert_eq!(
        (
            got["jvm_args"].clone(),
            got["java_path"].clone(),
            got["width"].clone()
        ),
        (json!(""), json!(""), json!(900))
    );
    // both ticked
    env.importers.review(&id).unwrap();
    let mut both = base.clone();
    both["use_args"] = json!(true);
    both["use_java"] = json!(true);
    let (inst2, job) = env.importers.prepare_install(&id, &opts(both)).unwrap();
    job.run(&task()).unwrap();
    let got = env.instances.get(inst2["id"].as_str().unwrap()).unwrap();
    assert_eq!(got["jvm_args"], "-javaagent:evil.jar -Dok=1");
    assert_eq!(got["java_path"], java.to_str().unwrap());
    let log = std::fs::read_to_string(env.ctx.paths.audit_file()).unwrap();
    assert!(
        log.contains("jvm_args_change") && log.contains("java_path_change"),
        "{log}"
    );
    assert!(
        log.lines()
            .any(|l| l.contains("jvm_args_change") && l.contains("\"risky\":true")),
        "the risky flag is recorded"
    );
    // a Java path that lives inside the source is refused even when ticked
    let own = pack(&d.path().join("src2"), "OverrideJavaLocation=true\n");
    let cfg = std::fs::read_to_string(own.join("instance.cfg")).unwrap();
    put(&own, "minecraft/java", b"#!/bin/sh\n");
    std::fs::write(
        own.join("instance.cfg"),
        format!("{cfg}JavaPath={}\n", own.join("minecraft/java").display()),
    )
    .unwrap();
    let id2 = id_of(&env, &own);
    env.importers.review(&id2).unwrap();
    let mut o = base;
    o["use_java"] = json!(true);
    let e = env.importers.prepare_install(&id2, &opts(o)).err().unwrap();
    assert!(
        e.message
            .contains("That Java path cannot be used. It lives inside the folder being imported."),
        "{}",
        e.message
    );
}

#[test]
fn the_modrinth_lookup_is_opt_in_and_tracks_updates() {
    let server = server!();
    let sha = |b: &[u8]| {
        use sha1::Digest;
        hex::encode(sha1::Sha1::digest(b))
    };
    let (a, b) = (sha(b"jar-a"), sha(b"jar-b"));
    server.post("/v2/version_files", json!({
        a.clone(): {"id": "VVV1", "project_id": "AAA", "files": [{"hashes": {"sha1": a}, "url": "http://x/a.jar", "filename": "a.jar", "size": 5}]},
        b.clone(): {"id": "../evil", "project_id": "BBB", "files": [{"hashes": {"sha1": b}, "url": "http://x/b.jar", "filename": "b.jar", "size": 5}]},
        "f".repeat(40): {"id": "ZZZ", "project_id": "ZZZ", "files": [{"hashes": {"sha1": "f".repeat(40)}, "url": "http://x/z.jar", "filename": "z.jar", "size": 1}]},
    }));
    server.file(
        "/v2/projects",
        json!([{"id": "AAA", "title": "Alpha"}, {"id": "BBB", "title": "Beta"}])
            .to_string()
            .as_bytes(),
    );
    let env = Env::build(&format!("{}/v2", server.base), |_| {});
    let d = tempfile::tempdir().unwrap();
    let inst = pack(d.path(), "");
    let id = id_of(&env, &inst);
    // not ticked: Modrinth is never asked
    env.importers.review(&id).unwrap();
    let (_, job) = env
        .importers
        .prepare_install(
            &id,
            &opts(json!({"confirmed": true, "categories": ["mods"]})),
        )
        .unwrap();
    let out = job.run(&task()).unwrap();
    assert_eq!(
        (out["checked"].clone(), out["identified"].clone()),
        (json!(0), json!(0))
    );
    assert!(server
        .seen()
        .iter()
        .all(|(p, _)| !p.contains("version_files")));
    // ticked
    env.importers.review(&id).unwrap();
    let (instance, job) = env
        .importers
        .prepare_install(
            &id,
            &opts(json!({"confirmed": true, "categories": ["mods"], "identify": true})),
        )
        .unwrap();
    let out = job.run(&task()).unwrap();
    assert_eq!(
        (
            out["checked"].clone(),
            out["identified"].clone(),
            out["lookup_failed"].clone()
        ),
        (json!(2), json!(1), json!(false))
    );
    let known = env.store.read(instance["id"].as_str().unwrap()).unwrap();
    assert_eq!(known["mods/a.jar"]["project_id"], "AAA");
    assert_eq!(known["mods/a.jar"]["title"], "Alpha");
    assert_eq!(known["mods/a.jar"]["source"], "modrinth");
    assert!(
        !known.contains_key("mods/b.jar"),
        "an answer with an unsafe version id is dropped"
    );
    assert!(
        !known.keys().any(|k| k.contains("z.jar")),
        "an answer for a hash nobody asked about is dropped"
    );
}

#[test]
fn the_bridge_checks_options_before_the_service_sees_them() {
    let ok = clean_source_options(&json!({"name": "  Pack ", "mc_version": "1.20.1", "categories": ["mods"], "confirmed": true, "move": "yes", "loader": "", "loader_version": "x"})).unwrap();
    assert_eq!(
        (
            ok["name"].clone(),
            ok["confirmed"].clone(),
            ok["move"].clone(),
            ok["loader"].clone()
        ),
        (json!("Pack"), json!(true), json!(false), json!(""))
    );
    assert!(
        clean_source_options(&json!({"categories": ["mods"]}))
            .unwrap()
            .get("loader")
            .is_none(),
        "absent and empty differ"
    );
    for (bad, msg) in [
        (json!("x"), "options must be an object"),
        (
            json!({"categories": ["mods"], "name": 5}),
            "name must be text of up to 64 characters",
        ),
        (
            json!({"categories": ["mods"], "mc_version": "x".repeat(65)}),
            "mc_version must be text of up to 64 characters",
        ),
        (json!({}), "categories must be a short list of names"),
        (
            json!({"categories": "mods"}),
            "categories must be a short list of names",
        ),
        (
            json!({"categories": (0..17).map(|i| format!("c{i}")).collect::<Vec<_>>()}),
            "categories must be a short list of names",
        ),
        (
            json!({"categories": [5]}),
            "categories must be a short list of names",
        ),
        (
            json!({"categories": ["x".repeat(33)]}),
            "categories must be a short list of names",
        ),
        (
            json!({"categories": ["mods"], "loader": 3}),
            "loader must be text of up to 64 characters",
        ),
        (
            json!({"categories": ["mods"], "loader": "fabric", "loader_version": "v".repeat(65)}),
            "loader_version must be text of up to 64 characters",
        ),
    ] {
        assert_eq!(
            clean_source_options(&bad).unwrap_err().message,
            msg,
            "{bad}"
        );
    }
    let z = clean_zip_options(
        &json!({"name": " A ", "accept_programs": true, "use_args": 1, "extra": 1}),
    )
    .unwrap();
    assert_eq!(
        (
            z["name"].clone(),
            z["accept_programs"].clone(),
            z["use_args"].clone(),
            z.len()
        ),
        (json!("A"), json!(true), json!(false), 4)
    );
    assert_eq!(
        clean_zip_options(&json!({"mc_version": 1}))
            .unwrap_err()
            .message,
        "mc_version must be text of up to 64 characters"
    );
}
