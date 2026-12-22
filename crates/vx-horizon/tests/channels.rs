//! Choosing a build for an instance (`HorizonChannels::use_build`) and reading the base a Native game plays
//! (`HorizonNative::playing_base`). Builds are written by hand and marked prepared, so nothing is downloaded or compiled.
use serde_json::{json, Value};
use std::sync::{mpsc, Arc};
use vx_core::audit::AuditLog;
use vx_core::events::EventBus;
use vx_core::paths::Paths;
use vx_core::tasks::TaskManager;
use vx_core::VxResult;
use vx_game::instances::{CreateSpec, Instances, DEFAULT_MEMORY};
use vx_game::launch::java::JavaManager;
use vx_game::launch::mojang::Mojang;
use vx_horizon::build::{RECORD, VERSION};
use vx_horizon::channels::HorizonChannels;
use vx_horizon::native::{HorizonNative, IsActive, STATE};
use vx_horizon::runtime::{Horizon, BUILD_FILE, RESOURCES_MARK};
use vx_horizon::Span;
use vx_net::downloader::Downloader;

const VERSION_A: &str = "native-abcdef1-0123456789ab";
const VERSION_B: &str = "native-abcdef2-0123456789ab";

struct Rig {
    _dir: tempfile::TempDir,
    horizon: Arc<Horizon>,
    native: Arc<HorizonNative>,
    instances: Arc<Instances>,
    channels: Arc<HorizonChannels>,
    tasks: TaskManager,
}

fn rig() -> Rig {
    let dir = tempfile::tempdir().unwrap();
    let paths = Paths::new(dir.path().to_path_buf());
    let dl = Arc::new(Downloader::new(Arc::new(|| 1), None, None));
    let mojang = Arc::new(Mojang::new(paths.clone(), dl.clone(), None));
    let java = Arc::new(JavaManager::new(paths.clone(), dl.clone()));
    let horizon = Horizon::new(&paths, dl.clone(), mojang, java);
    let instances = Arc::new(Instances::new(dir.path().join("instances")));
    let audit = Arc::new(AuditLog::new(dir.path().join("audit.log")));
    let is_active: IsActive = Arc::new(|_| false);
    let native = HorizonNative::new(
        &paths,
        horizon.clone(),
        instances.clone(),
        dl,
        audit.clone(),
        is_active.clone(),
    );
    let channels = HorizonChannels::new(
        horizon.clone(),
        native.clone(),
        instances.clone(),
        audit,
        is_active,
    );
    Rig {
        _dir: dir,
        horizon,
        native,
        instances,
        channels,
        tasks: TaskManager::new(EventBus::new()),
    }
}

/// An installed, prepared build. `order` decides which one is the newest (higher is newer).
fn install(h: &Horizon, id: &str, order: u32) {
    let dir = h.root.join("builds").join(id);
    std::fs::create_dir_all(&dir).unwrap();
    let record = json!({"id": id, "title": format!("Build {id}"), "installed": order});
    std::fs::write(dir.join(BUILD_FILE), record.to_string()).unwrap();
    let prepared = h.root.join("prepared").join(id);
    std::fs::create_dir_all(&prepared).unwrap();
    std::fs::write(prepared.join(RESOURCES_MARK), b"{}").unwrap();
}

fn make_instance(r: &Rig, channel: &str) -> String {
    let made = r
        .instances
        .create(CreateSpec {
            name: &json!(format!("Test {channel}")),
            mc_version: "26.3",
            memory_mb: &json!(DEFAULT_MEMORY),
            kind: "horizon",
            loader: "",
            loader_version: "",
            channel,
            fast: false,
        })
        .unwrap();
    made["id"].as_str().unwrap().to_string()
}

/// Runs `use_build` the way the bridge does: inside a task, with its span.
fn use_build(r: &Rig, instance_id: &str, build_id: &str) -> VxResult<Value> {
    let (tx, rx) = mpsc::channel();
    let (c, iid, bid) = (
        r.channels.clone(),
        instance_id.to_string(),
        build_id.to_string(),
    );
    r.tasks.start("Preparing Horizon", true, move |t| {
        let _ = tx.send(c.use_build(&iid, &bid, &Span::whole(t)));
        Ok(Value::Null)
    });
    rx.recv().unwrap()
}

/// A built modded game on `base`, recorded the way the native builder writes it.
fn built_game(r: &Rig, version: &str, base: &str) {
    let dir = r.native.builder.at.versions().join(version);
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(
        dir.join(RECORD),
        json!({"base": base, "mods": []}).to_string(),
    )
    .unwrap();
    std::fs::write(dir.join(".installed"), b"").unwrap();
}

/// Points a Native instance at a built game without any mod being touched.
fn play(r: &Rig, instance_id: &str, version: &str) {
    let game: std::path::PathBuf = r.instances.game_dir(instance_id).unwrap();
    let state = game.join(STATE);
    std::fs::create_dir_all(state.parent().unwrap()).unwrap();
    std::fs::write(state, json!({"version": version}).to_string()).unwrap();
}

#[test]
fn nightly_pins_the_instance_to_the_chosen_build_and_refuses_the_rest() {
    let r = rig();
    install(&r.horizon, "nightly-1", 1);
    install(&r.horizon, "nightly-2", 2);
    let id = make_instance(&r, "nightly");

    let out = use_build(&r, &id, "nightly-1").unwrap();
    assert_eq!(out["id"], "nightly-1");
    assert_eq!(out["channel"], "nightly");
    assert_eq!(out["rebuild"], false);
    assert_eq!(r.instances.get(&id).unwrap()["horizon_build"], "nightly-1");

    let unknown = use_build(&r, &id, "nightly-9").unwrap_err();
    assert!(
        unknown.message.contains("not installed"),
        "{}",
        unknown.message
    );
    let empty = use_build(&r, &id, "").unwrap_err();
    assert_eq!(empty.message, "Pick a build first");
    // a refused pick changes nothing
    assert_eq!(r.instances.get(&id).unwrap()["horizon_build"], "nightly-1");
}

#[test]
fn native_moves_its_base_and_says_when_its_game_needs_a_rebuild() {
    let r = rig();
    install(&r.horizon, "nightly-1", 1);
    install(&r.horizon, "nightly-2", 2);
    let id = make_instance(&r, "native");

    let moved = use_build(&r, &id, "nightly-1").unwrap();
    assert_eq!(moved["channel"], "native");
    assert_eq!(r.native.base_of(&id).unwrap()["id"], "nightly-1");

    // a modded game built on nightly-1 is still played: moving the base asks for a rebuild
    built_game(&r, VERSION_A, "nightly-1");
    play(&r, &id, VERSION_A);
    assert_eq!(r.native.playing_base(&id).as_deref(), Some("nightly-1"));
    let out = use_build(&r, &id, "nightly-2").unwrap();
    assert_eq!(out["rebuild"], true);
    assert_eq!(r.native.base_of(&id).unwrap()["id"], "nightly-2");
    // the game it plays is untouched until the mods are built again
    assert_eq!(r.native.playing_base(&id).as_deref(), Some("nightly-1"));

    let unknown = use_build(&r, &id, "nightly-9").unwrap_err();
    assert!(
        unknown.message.contains("not installed"),
        "{}",
        unknown.message
    );
    assert_eq!(r.native.base_of(&id).unwrap()["id"], "nightly-2");
}

#[test]
fn playing_base_reads_the_record_of_the_game_the_instance_plays() {
    let r = rig();
    install(&r.horizon, "nightly-1", 1);
    let id = make_instance(&r, "native");

    // nothing built and nothing chosen: no base to report
    assert_eq!(r.native.playing_base(&id), None);
    // a state that names a game without a record: still none
    play(&r, &id, VERSION_A);
    assert_eq!(r.native.playing_base(&id), None);

    built_game(&r, VERSION_A, "nightly-1");
    assert_eq!(r.native.playing_base(&id).as_deref(), Some("nightly-1"));

    // a chosen game in the instance wins over the one the state names
    built_game(&r, VERSION_B, "nightly-2");
    let mut patch = serde_json::Map::new();
    patch.insert("horizon_build".into(), json!(VERSION_B));
    r.instances.update(&id, &patch).unwrap();
    assert_eq!(r.native.playing_base(&id).as_deref(), Some("nightly-2"));

    // an unknown instance has no base either
    assert_eq!(r.native.playing_base("no-such-instance"), None);
}

#[test]
fn a_record_is_only_a_game_when_its_version_name_and_installed_mark_are_there() {
    let r = rig();
    let id = make_instance(&r, "native");
    let dir = r.native.builder.at.versions().join(VERSION_A);
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join(RECORD), json!({"base": "nightly-1"}).to_string()).unwrap();
    // no .installed mark: the build is not finished, so it is not a game
    play(&r, &id, VERSION_A);
    assert_eq!(r.native.playing_base(&id), None);
    assert!(VERSION.is_match(VERSION_A));
}

#[test]
fn nightly_view_shows_the_pinned_build_not_the_newest() {
    let r = rig();
    install(&r.horizon, "nightly-1", 1);
    install(&r.horizon, "nightly-2", 2);
    let id = make_instance(&r, "nightly");

    // no pin yet: the newest build is the one the instance plays
    assert_eq!(r.native.view(&id).unwrap()["base_title"], "Build nightly-2");

    use_build(&r, &id, "nightly-1").unwrap();
    assert_eq!(r.native.view(&id).unwrap()["base_title"], "Build nightly-1");
}
