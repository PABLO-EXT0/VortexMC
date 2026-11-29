//! The review gate: finding and reviewing only read; the instances folder is untouched until an install passes every
//! check; and a failure, a cancel or a source that changes mid-copy removes the half-made instance and leaves the source
//! exactly as it was.

mod common;
use common::*;
use serde_json::{json, Map, Value};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use vx_core::events::EventBus;
use vx_core::tasks::Task;

fn opts(v: Value) -> Map<String, Value> {
    v.as_object().unwrap().clone()
}

fn task() -> Arc<Task> {
    Task::detached("import", EventBus::new())
}

/// A Prism instance with a game folder: mods, a world, options, a program outside mods, secrets.
fn prism(root: &Path, with_program: bool) -> PathBuf {
    let inst = root.join("Pack");
    put(
        &inst,
        "instance.cfg",
        b"name=Pack\nOverrideMemory=true\nMaxMemAlloc=5000\n",
    );
    put(&inst, "mmc-pack.json", json!({"formatVersion": 1, "components": [{"uid": "net.minecraft", "version": "1.20.1"}, {"uid": "net.fabricmc.fabric-loader", "version": "0.15.0"}]}).to_string().as_bytes());
    let g = inst.join("minecraft");
    put(&g, "mods/a.jar", b"jar-a");
    put(&g, "mods/b.jar.disabled", b"jar-b");
    put(&g, "mods/.index/a.toml", b"idx");
    put(&g, "config/x.toml", b"cfg");
    put(&g, "saves/World/level.dat", b"lvl");
    put(&g, "saves/World/session.lock", b"lock");
    put(&g, "options.txt", b"fov:90\n");
    put(&g, "screenshots/s.png", b"png");
    put(&g, "launcher_accounts.json", b"{\"token\": \"SECRET\"}");
    put(&g, "config/api_token.txt", b"SECRET");
    put(&g, "libraries/big.jar", b"lib");
    if with_program {
        put(&g, "config/helper.jar", b"program");
    }
    inst
}

fn sources(env: &Env, folder: &Path) -> Vec<Value> {
    env.importers.add_folder(folder).unwrap()["sources"]
        .as_array()
        .unwrap()
        .clone()
}

fn first_id(env: &Env, folder: &Path) -> String {
    sources(env, folder)[0]["id"].as_str().unwrap().to_string()
}

fn all_files(root: &Path) -> Vec<String> {
    fn walk(base: &Path, dir: &Path, out: &mut Vec<String>) {
        let Ok(rd) = std::fs::read_dir(dir) else {
            return;
        };
        for e in rd.flatten() {
            let p = e.path();
            if p.is_dir() && !p.is_symlink() {
                walk(base, &p, out)
            } else {
                out.push(p.strip_prefix(base).unwrap().to_string_lossy().into_owned())
            }
        }
    }
    let mut v = vec![];
    walk(root, root, &mut v);
    v.sort();
    v
}

#[test]
fn finding_and_reviewing_create_nothing() {
    let env = Env::new();
    let d = tempfile::tempdir().unwrap();
    let inst = prism(d.path(), false);
    let before = all_files(d.path());
    let id = first_id(&env, &inst);
    let review = env.importers.review(&id).unwrap();
    assert_eq!(review["mc_version"], "1.20.1");
    assert_eq!(review["loader"], "fabric");
    assert_eq!(review["memory_mb"], 5000);
    assert_eq!(
        env.instance_dirs(),
        Vec::<String>::new(),
        "a review must not touch the instances folder"
    );
    assert_eq!(env.tmp_leftovers(), Vec::<String>::new());
    assert_eq!(
        all_files(d.path()),
        before,
        "a review must not touch the source"
    );
    // secrets and rebuilt folders are neither listed nor counted
    let cats: Vec<&str> = review["categories"]
        .as_array()
        .unwrap()
        .iter()
        .map(|c| c["id"].as_str().unwrap())
        .collect();
    assert_eq!(cats, ["mods", "config", "saves", "options", "screenshots"]);
    assert_eq!(review["overrides"]["files"], 6); // a.jar, b.jar.disabled, x.toml, level.dat, options.txt, s.png
    assert_eq!(
        review["problems"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|p| p["message"].as_str().unwrap().contains("sign-in data"))
            .count(),
        1
    );
    assert!(!review.to_string().contains("SECRET"));
}

#[test]
fn an_install_needs_a_review_and_a_confirmation() {
    let env = Env::new();
    let d = tempfile::tempdir().unwrap();
    let inst = prism(d.path(), false);
    let id = first_id(&env, &inst);
    let ok = opts(json!({"confirmed": true, "categories": ["mods"]}));
    // no review yet
    let e = env.importers.prepare_install(&id, &ok).err().unwrap();
    assert_eq!(
        (e.code, e.message.as_str()),
        ("validation", "Review this import first.")
    );
    env.importers.review(&id).unwrap();
    // reviewed, but not confirmed
    let e = env
        .importers
        .prepare_install(&id, &opts(json!({"categories": ["mods"]})))
        .err()
        .unwrap();
    assert_eq!(e.code, "confirm_required");
    assert_eq!(e.details["needs"], "confirmed");
    // an unknown or empty selection
    assert_eq!(
        env.importers
            .prepare_install(
                &id,
                &opts(json!({"confirmed": true, "categories": ["mods", "bogus"]}))
            )
            .err()
            .unwrap()
            .message,
        "Unknown import category"
    );
    assert_eq!(
        env.importers
            .prepare_install(&id, &opts(json!({"confirmed": true, "categories": []})))
            .err()
            .unwrap()
            .message,
        "Choose at least one kind of file to import."
    );
    assert_eq!(
        env.instance_dirs(),
        Vec::<String>::new(),
        "no refused install may leave an instance"
    );
    // walking away forgets the review
    env.importers.discard(&id);
    assert!(!env.importers.has_review(&id));
    assert_eq!(
        env.importers
            .prepare_install(&id, &ok)
            .err()
            .unwrap()
            .message,
        "Review this import first."
    );
    // a source that was never listed
    assert_eq!(
        env.importers
            .prepare_install("nope", &ok)
            .err()
            .unwrap()
            .code,
        "not_found"
    );
    assert_eq!(
        env.importers.review("nope").err().unwrap().code,
        "not_found"
    );
}

#[test]
fn programs_loaders_and_versions_are_checked_before_anything_is_created() {
    let env = Env::new();
    let d = tempfile::tempdir().unwrap();
    let inst = prism(d.path(), true);
    let id = first_id(&env, &inst);
    let review = env.importers.review(&id).unwrap();
    assert_eq!(review["program_count"], 1);
    let base = json!({"confirmed": true, "categories": ["mods", "config"]});
    let e = env
        .importers
        .prepare_install(&id, &opts(base.clone()))
        .err()
        .unwrap();
    assert_eq!(
        (e.code, e.details["needs"].clone()),
        ("validation", json!("accept_programs"))
    );
    let mut with = base.clone();
    with["accept_programs"] = json!(true);
    with["loader"] = json!("bogus");
    assert_eq!(
        env.importers
            .prepare_install(&id, &opts(with.clone()))
            .err()
            .unwrap()
            .message,
        "That loader is not one VortexMC supports."
    );
    with["loader"] = json!("fabric");
    with["mc_version"] = json!("9.9.9");
    assert_eq!(
        env.importers
            .prepare_install(&id, &opts(with.clone()))
            .err()
            .unwrap()
            .code,
        "not_found"
    );
    with["mc_version"] = json!("../etc");
    assert_eq!(
        env.importers
            .prepare_install(&id, &opts(with.clone()))
            .err()
            .unwrap()
            .details["needs"],
        "mc_version"
    );
    with["mc_version"] = json!("1.20.1");
    with["loader_version"] = json!("../../x");
    assert!(env
        .importers
        .prepare_install(&id, &opts(with))
        .err()
        .unwrap()
        .message
        .contains("does not name a usable Fabric version"));
    assert_eq!(env.instance_dirs(), Vec::<String>::new());
    // declining the program category lets the rest through
    let (inst_v, job) = env
        .importers
        .prepare_install(
            &id,
            &opts(json!({"confirmed": true, "categories": ["mods"]})),
        )
        .unwrap();
    assert_eq!(inst_v["mc_version"], "1.20.1");
    assert_eq!(env.instance_dirs().len(), 1);
    drop(job);
}

#[test]
fn a_confirmed_import_copies_only_what_was_reviewed_and_leaves_the_source_alone() {
    let env = Env::new();
    let d = tempfile::tempdir().unwrap();
    let inst = prism(d.path(), false);
    let before = all_files(d.path());
    let id = first_id(&env, &inst);
    env.importers.review(&id).unwrap();
    let (instance, job) = env.importers.prepare_install(&id, &opts(json!({"confirmed": true, "categories": ["mods", "saves", "options"], "name": "Imported Pack", "identify": true}))).unwrap();
    assert_eq!(instance["name"], "Imported Pack");
    let t = task();
    let out = job.run(&t).unwrap();
    assert_eq!(out["files"], 4);
    assert_eq!(out["moved"], 0);
    assert_eq!(
        out["lookup_failed"], true,
        "the unreachable Modrinth must not fail the import"
    );
    let game = env
        .instances
        .game_dir(instance["id"].as_str().unwrap())
        .unwrap();
    let got = all_files(&game);
    assert_eq!(
        got,
        [
            "mods/a.jar",
            "mods/b.jar.disabled",
            "options.txt",
            "saves/World/level.dat"
        ]
    );
    assert_eq!(std::fs::read(game.join("mods/a.jar")).unwrap(), b"jar-a");
    assert_eq!(
        all_files(d.path()),
        before,
        "the source is read, never changed"
    );
    assert_eq!(env.tmp_leftovers(), Vec::<String>::new());
    assert!(!env.importers.has_review(instance["id"].as_str().unwrap()));
    // the audit log says what happened, never the secrets
    let log = std::fs::read_to_string(env.ctx.paths.audit_file()).unwrap_or_default();
    assert!(!log.contains("SECRET"));
}

#[test]
fn move_deletes_only_unchanged_copied_files() {
    let env = Env::new();
    let d = tempfile::tempdir().unwrap();
    let inst = prism(d.path(), false);
    let id = first_id(&env, &inst);
    env.importers.review(&id).unwrap();
    let (_, job) = env
        .importers
        .prepare_install(
            &id,
            &opts(json!({"confirmed": true, "categories": ["mods", "options"], "move": true})),
        )
        .unwrap();
    // a file changes after the review: it is still copied (the new bytes) but never deleted from the source
    std::fs::write(inst.join("minecraft/options.txt"), b"fov:110\n").unwrap();
    let out = job.run(&task()).unwrap();
    assert_eq!(
        (
            out["moved"].as_u64().unwrap(),
            out["kept"].as_u64().unwrap()
        ),
        (2, 1)
    );
    let g = inst.join("minecraft");
    assert!(!g.join("mods/a.jar").exists() && !g.join("mods").join("b.jar.disabled").exists());
    assert!(g.join("options.txt").exists(), "a changed file stays");
    assert!(
        g.join("saves/World/level.dat").exists() && g.join("config/x.toml").exists(),
        "unselected files stay"
    );
    assert!(
        g.join("launcher_accounts.json").exists(),
        "secrets are never touched"
    );
}

#[cfg(unix)]
#[test]
fn a_source_that_turns_into_a_link_stops_the_import_and_the_instance_is_removed() {
    // (link target inside the source, the refusal's wording): a link out of the folder is stopped by the path check,
    // a link that stays inside by the "still a regular file" check
    for (inside, wording) in [
        (false, "That path leaves its folder"),
        (true, "changed into something that is not a file"),
    ] {
        let env = Env::new();
        let d = tempfile::tempdir().unwrap();
        let inst = prism(d.path(), false);
        let secret = d.path().join("outside-secret.txt");
        std::fs::write(&secret, b"TOP SECRET").unwrap();
        let id = first_id(&env, &inst);
        env.importers.review(&id).unwrap();
        let (_, job) = env
            .importers
            .prepare_install(
                &id,
                &opts(json!({"confirmed": true, "categories": ["mods", "config"]})),
            )
            .unwrap();
        assert_eq!(env.instance_dirs().len(), 1);
        // between the review and the copy a file is swapped for a link
        let target = inst.join("minecraft/config/x.toml");
        std::fs::remove_file(&target).unwrap();
        std::os::unix::fs::symlink(
            if inside {
                inst.join("minecraft/mods/a.jar")
            } else {
                secret.clone()
            },
            &target,
        )
        .unwrap();
        let e = job.run(&task()).unwrap_err();
        assert_eq!(e.code, "validation");
        assert!(e.message.contains(wording), "{}", e.message);
        assert_eq!(
            env.instance_dirs(),
            Vec::<String>::new(),
            "the unfinished instance is removed"
        );
        assert_eq!(env.tmp_leftovers(), Vec::<String>::new());
        assert_eq!(std::fs::read(&secret).unwrap(), b"TOP SECRET");
    }
}

#[test]
fn a_cancel_removes_the_unfinished_instance_and_keeps_the_source() {
    let env = Env::new();
    let d = tempfile::tempdir().unwrap();
    let inst = prism(d.path(), false);
    let before = all_files(d.path());
    let id = first_id(&env, &inst);
    env.importers.review(&id).unwrap();
    let (_, job) = env
        .importers
        .prepare_install(
            &id,
            &opts(json!({"confirmed": true, "categories": ["mods", "saves"], "move": true})),
        )
        .unwrap();
    let t = task();
    t.request_cancel("cancel");
    assert_eq!(job.run(&t).unwrap_err().code, "cancelled");
    assert_eq!(env.instance_dirs(), Vec::<String>::new());
    assert_eq!(env.tmp_leftovers(), Vec::<String>::new());
    assert_eq!(
        all_files(d.path()),
        before,
        "a cancelled move deletes nothing"
    );
}

#[test]
fn a_file_that_vanished_is_skipped_and_counted() {
    let env = Env::new();
    let d = tempfile::tempdir().unwrap();
    let inst = prism(d.path(), false);
    let id = first_id(&env, &inst);
    env.importers.review(&id).unwrap();
    let (instance, job) = env
        .importers
        .prepare_install(
            &id,
            &opts(json!({"confirmed": true, "categories": ["mods"]})),
        )
        .unwrap();
    std::fs::remove_file(inst.join("minecraft/mods/a.jar")).unwrap();
    let out = job.run(&task()).unwrap();
    assert_eq!(
        (
            out["files"].as_u64().unwrap(),
            out["missing"].as_u64().unwrap()
        ),
        (1, 1)
    );
    assert!(env
        .instances
        .game_dir(instance["id"].as_str().unwrap())
        .unwrap()
        .join("mods/b.jar.disabled")
        .exists());
}

#[cfg(unix)]
#[test]
fn links_in_a_source_are_listed_and_never_followed() {
    let env = Env::new();
    let d = tempfile::tempdir().unwrap();
    let inst = prism(d.path(), false);
    let outside = d.path().join("outside");
    put(&outside, "stolen.txt", b"x");
    std::os::unix::fs::symlink(&outside, inst.join("minecraft/saves/Linked")).unwrap();
    std::os::unix::fs::symlink(
        outside.join("stolen.txt"),
        inst.join("minecraft/mods/stolen.jar"),
    )
    .unwrap();
    let id = first_id(&env, &inst);
    let review = env.importers.review(&id).unwrap();
    assert_eq!(review["link_count"], 2);
    assert!(review["problems"]
        .to_string()
        .contains("2 linked items are left out"));
    let (instance, job) = env
        .importers
        .prepare_install(
            &id,
            &opts(json!({"confirmed": true, "categories": ["mods", "saves"]})),
        )
        .unwrap();
    job.run(&task()).unwrap();
    let files = all_files(
        &env.instances
            .game_dir(instance["id"].as_str().unwrap())
            .unwrap(),
    );
    assert!(
        files
            .iter()
            .all(|f| !f.contains("stolen") && !f.contains("Linked")),
        "{files:?}"
    );
}

#[test]
fn vortexmcs_own_instances_are_not_a_source_and_unknown_versions_block_the_install() {
    let env = Env::new();
    let own = env.existing_instance("Mine");
    let game = env.instances.game_dir(own["id"].as_str().unwrap()).unwrap();
    put(&game, "mods/x.jar", b"x");
    let found = env.importers.add_folder(&game).unwrap_err();
    assert_eq!(found.code, "validation");
    assert!(found.message.starts_with("No Minecraft data here"));
    // a profile that names a Minecraft version Mojang does not list cannot be installed
    let d = tempfile::tempdir().unwrap();
    put(
        d.path(),
        "launcher_profiles.json",
        json!({"profiles": {"p": {"name": "Future", "lastVersionId": "9.9.9", "gameDir": "g"}}})
            .to_string()
            .as_bytes(),
    );
    put(d.path(), "g/mods/a.jar", b"x");
    let id = first_id(&env, d.path());
    let review = env.importers.review(&id).unwrap();
    assert!(
        review["blocked"]
            .as_str()
            .unwrap()
            .contains("VortexMC cannot install this version"),
        "{review}"
    );
    assert_eq!(
        env.importers
            .prepare_install(
                &id,
                &opts(json!({"confirmed": true, "categories": ["mods"]}))
            )
            .err()
            .unwrap()
            .code,
        "validation"
    );
}

#[test]
fn java_paths_from_a_source_are_only_used_when_safe_and_asked_for() {
    use vx_import::importers::check_java;
    assert_eq!(check_java("", None)["reason"], "");
    assert_eq!(check_java("java", None)["reason"], "It is not a full path.");
    assert_eq!(
        check_java("/usr/bin/python3", None)["reason"],
        "It does not point at a Java program."
    );
    assert_eq!(
        check_java("/no/such/java", None)["reason"],
        "That file does not exist on this computer."
    );
    let d = tempfile::tempdir().unwrap();
    put(d.path(), "pack/java", b"#!/bin/sh");
    let inside = d.path().join("pack/java");
    let r = check_java(inside.to_str().unwrap(), Some(&d.path().join("pack")));
    assert_eq!(
        (r["ok"].clone(), r["reason"].clone()),
        (
            json!(false),
            json!("It lives inside the folder being imported.")
        )
    );
    assert_eq!(check_java(inside.to_str().unwrap(), None)["ok"], true);
}
