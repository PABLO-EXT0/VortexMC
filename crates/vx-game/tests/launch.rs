//! Phase 4b: the launch-command matrix (Rust argv equals Python's byte for byte), library resolution and rule
//! evaluation against Python, argument splitting, log parsing, and a real (fake-Java) process run.

use serde_json::{json, Value};
use std::path::PathBuf;
use vx_core::testing::Oracle;
use vx_game::launch::command::{build_command, redact, split_args, LaunchPlan};
use vx_game::launch::rules::OsInfo;

macro_rules! oracle {
    () => {
        match Oracle::start() {
            Some(o) => o,
            None => return,
        }
    };
}

fn os(name: &str) -> OsInfo {
    OsInfo {
        name: name.into(),
        arch: "x86_64".into(),
        version: "6.8.0".into(),
    }
}

fn os_json(o: &OsInfo) -> Value {
    json!({"name": o.name, "arch": o.arch, "version": o.version})
}

fn modern_meta() -> Value {
    json!({
        "id": "1.21.1", "type": "release", "mainClass": "net.minecraft.client.main.Main",
        "assetIndex": {"id": "17", "url": "https://piston-meta.mojang.com/x/17.json", "sha1": "a", "size": 1},
        "javaVersion": {"majorVersion": 21},
        "arguments": {
            "game": ["--username", "${auth_player_name}", "--version", "${version_name}", "--gameDir", "${game_directory}",
                     "--assetsDir", "${assets_root}", "--assetIndex", "${assets_index_name}", "--uuid", "${auth_uuid}",
                     "--accessToken", "${auth_access_token}", "--clientId", "${clientid}", "--xuid", "${auth_xuid}",
                     "--userType", "${user_type}", "--versionType", "${version_type}",
                     {"rules": [{"action": "allow", "features": {"is_demo_user": true}}], "value": "--demo"},
                     {"rules": [{"action": "allow", "features": {"has_custom_resolution": true}}], "value": ["--width", "${resolution_width}", "--height", "${resolution_height}"]},
                     {"rules": [{"action": "allow", "features": {"has_quick_plays_support": true}}], "value": ["--quickPlayPath", "${quickPlayPath}"]},
                     {"rules": [{"action": "allow", "features": {"is_quick_play_singleplayer": true}}], "value": ["--quickPlaySingleplayer", "${quickPlaySingleplayer}"]},
                     {"rules": [{"action": "allow", "features": {"is_quick_play_multiplayer": true}}], "value": ["--quickPlayMultiplayer", "${quickPlayMultiplayer}"]}],
            "jvm": [{"rules": [{"action": "allow", "os": {"name": "osx"}}], "value": ["-XstartOnFirstThread"]},
                    {"rules": [{"action": "allow", "os": {"name": "windows"}}], "value": "-XX:HeapDumpPath=MojangTricksIntelDriversForPerformance_javaw.exe_minecraft.exe.heapdump"},
                    {"rules": [{"action": "allow", "os": {"arch": "x86"}}], "value": "-Xss1M"},
                    "-Djava.library.path=${natives_directory}", "-Djna.tmpdir=${natives_directory}",
                    "-Dminecraft.launcher.brand=${launcher_name}", "-Dminecraft.launcher.version=${launcher_version}", "-cp", "${classpath}"],
            "default-user-jvm": [{"rules": [{"action": "allow", "os": {"name": "linux"}}], "value": ["-XX:+UseG1GC", "-XX:MaxRAMPercentage=50"]}]
        },
        "logging": {"client": {"argument": "-Dlog4j.configurationFile=${path}", "file": {"id": "client-1.12.xml", "url": "https://x/client.xml", "sha1": "b", "size": 2}}}
    })
}

fn legacy_meta() -> Value {
    json!({"id": "1.8.9", "type": "release", "mainClass": "net.minecraft.client.main.Main", "assets": "1.8",
           "assetIndex": {"id": "1.8", "url": "https://x/1.8.json"},
           "minecraftArguments": "--username ${auth_player_name} --session ${auth_session} --version ${version_name} --gameDir ${game_directory} --assetsDir ${game_assets} --assetIndex ${assets_index_name} --uuid ${auth_uuid} --accessToken ${auth_access_token} --userProperties ${user_properties} --userType ${user_type}"})
}

fn with_loader(meta: Value, main: &str, extra_jvm: Value, extra_game: Value) -> Value {
    let mut m = meta;
    m["mainClass"] = json!(main);
    let jvm = m["arguments"]["jvm"]
        .as_array()
        .unwrap()
        .iter()
        .cloned()
        .chain(extra_jvm.as_array().unwrap().iter().cloned())
        .collect::<Vec<_>>();
    m["arguments"]["jvm"] = json!(jvm);
    let game = m["arguments"]["game"]
        .as_array()
        .unwrap()
        .iter()
        .cloned()
        .chain(extra_game.as_array().unwrap().iter().cloned())
        .collect::<Vec<_>>();
    m["arguments"]["game"] = json!(game);
    m
}

fn offline() -> Value {
    json!({"name": "Steve", "uuid": "b50ad385829d3141a2167e7d7539ba7f", "token": "0", "xuid": "0", "user_type": "legacy", "online": false})
}

fn plan(meta: Value, account: Value) -> LaunchPlan {
    LaunchPlan {
        meta,
        java: "/opt/java/bin/java".into(),
        account,
        game_dir: "/data/instances/abc/minecraft".into(),
        natives_dir: "/data/shared/versions/1.21.1/natives".into(),
        classpath: vec![
            "/data/shared/libraries/a/a.jar".into(),
            "/data/shared/libraries/b/b.jar".into(),
        ],
        client_jar: "/data/shared/versions/1.21.1/1.21.1.jar".into(),
        assets_root: "/data/shared/assets".into(),
        log_arg: "-Dlog4j.configurationFile=${path}".into(),
        log_config: Some("/data/shared/assets/log_configs/client-1.12.xml".into()),
        memory_mb: 4096,
        libraries_dir: Some("/data/shared/libraries".into()),
        ..Default::default()
    }
}

fn plan_json(p: &LaunchPlan) -> Value {
    let s = |x: &PathBuf| x.to_string_lossy().to_string();
    json!({"meta": p.meta, "java": p.java, "account": p.account, "game_dir": s(&p.game_dir), "natives_dir": s(&p.natives_dir),
           "classpath": p.classpath.iter().map(s).collect::<Vec<_>>(), "client_jar": s(&p.client_jar), "assets_root": s(&p.assets_root),
           "log_arg": p.log_arg, "log_config": p.log_config.as_ref().map(s), "memory_mb": p.memory_mb, "width": p.width, "height": p.height,
           "jvm_args": p.jvm_args, "libraries_dir": p.libraries_dir.as_ref().map(s), "quick": p.quick, "agents": p.agents})
}

/// The 16 matrix fixtures (12 originals, then agent and quick-play combinations with loaders) (Horizon is excluded: it does not use build_command, see horizon.py `plan`, phase 9).
fn matrix() -> Vec<(&'static str, LaunchPlan, OsInfo)> {
    let ms = json!({"name": "Notch2", "uuid": "069a79f444e94726a5befca90e38aaf5", "token": "MCTOKEN1", "xuid": "2535", "user_type": "msa", "online": true});
    let ely = json!({"name": "ElySteve", "uuid": "e".repeat(32), "token": "ELYTOKEN", "xuid": "0", "user_type": "mojang", "online": true, "injector": true});
    let mut v = vec![];
    v.push(("vanilla-new", plan(modern_meta(), offline()), os("linux")));
    let mut old = plan(legacy_meta(), offline());
    old.log_arg = String::new();
    old.log_config = None;
    v.push(("vanilla-old", old.clone(), os("linux")));
    let mut old_sized = old;
    (old_sized.width, old_sized.height) = (1280, 720);
    v.push(("vanilla-old-windows-sized", old_sized, os("windows")));
    v.push((
        "fabric",
        plan(
            with_loader(
                modern_meta(),
                "net.fabricmc.loader.impl.launch.knot.KnotClient",
                json!(["-DFabricMcEmu= net.minecraft.client.main.Main "]),
                json!([]),
            ),
            offline(),
        ),
        os("linux"),
    ));
    v.push((
        "quilt",
        plan(
            with_loader(
                modern_meta(),
                "org.quiltmc.loader.impl.launch.knot.KnotClient",
                json!([]),
                json!([]),
            ),
            offline(),
        ),
        os("osx"),
    ));
    v.push(("forge", plan(with_loader(modern_meta(), "cpw.mods.bootstraplauncher.BootstrapLauncher",
        json!(["-DlibraryDirectory=${library_directory}", "-p", "${library_directory}/cpw/mods/bootstraplauncher/2.0.2/bootstraplauncher-2.0.2.jar${classpath_separator}${library_directory}/x.jar", "--add-modules", "ALL-MODULE-PATH"]),
        json!(["--launchTarget", "forgeclient", "--fml.forgeVersion", "52.0.1"])), offline()), os("linux")));
    v.push((
        "neoforge",
        plan(
            with_loader(
                modern_meta(),
                "cpw.mods.bootstraplauncher.BootstrapLauncher",
                json!([
                    "-DignoreList=client-extra,${version_name}.jar",
                    "-DlibraryDirectory=${library_directory}"
                ]),
                json!([
                    "--fml.neoForgeVersion",
                    "21.1.77",
                    "--launchTarget",
                    "forgeclient"
                ]),
            ),
            offline(),
        ),
        os("windows"),
    ));
    v.push(("microsoft", plan(modern_meta(), ms.clone()), os("linux")));
    let mut e = plan(modern_meta(), ely);
    // the option the launcher really builds (checked against Python's agent_arg in tests/skinserver.rs)
    e.agents = vec![vx_game::launch::authlib::AuthlibInjector::agent_arg(
        std::path::Path::new("/data/authlib/authlib-injector-1.2.8.jar"),
        vx_game::launch::authlib::API_ROOT,
    )
    .unwrap()];
    v.push(("elyby", e, os("linux")));
    let mut custom_java = plan(modern_meta(), ms);
    custom_java.java = "C:\\Program Files\\Java\\jdk-21\\bin\\java.exe".into();
    custom_java.memory_mb = 8192;
    (custom_java.width, custom_java.height) = (1920, 1080);
    v.push(("custom-java-and-size", custom_java, os("windows")));
    let mut args = plan(modern_meta(), offline());
    args.jvm_args = r#"-XX:+UseZGC "-Dname=with space" '-Done=two' -Dx=a\ b"#.into();
    v.push(("custom-args", args, os("linux")));
    let mut q = plan(modern_meta(), offline());
    q.quick = Some(
        json!({"multiplayer": "play.example.org:25565"})
            .as_object()
            .unwrap()
            .clone(),
    );
    v.push(("quickplay", q, os("linux")));
    let mut qs = plan(modern_meta(), offline());
    qs.quick = Some(
        json!({"singleplayer": "My World"})
            .as_object()
            .unwrap()
            .clone(),
    );
    v.push(("quickplay-singleplayer", qs, os("windows")));
    // an offline player's launcher skin: the agent points at the local skin server
    let mut skin = plan(modern_meta(), offline());
    skin.agents = vec![vx_game::launch::authlib::AuthlibInjector::agent_arg(
        std::path::Path::new("/data/authlib/authlib-injector-1.2.8.jar"),
        "http://127.0.0.1:41999",
    )
    .unwrap()];
    v.push(("offline-skin-agent", skin, os("linux")));
    let mut fab = plan(
        with_loader(
            modern_meta(),
            "net.fabricmc.loader.impl.launch.knot.KnotClient",
            json!(["-DFabricMcEmu= net.minecraft.client.main.Main "]),
            json!([]),
        ),
        offline(),
    );
    fab.agents = vec![vx_game::launch::authlib::AuthlibInjector::agent_arg(
        std::path::Path::new("/data/authlib/authlib-injector-1.2.8.jar"),
        "http://127.0.0.1:41999",
    )
    .unwrap()];
    fab.quick = Some(
        json!({"multiplayer": "play.example.org"})
            .as_object()
            .unwrap()
            .clone(),
    );
    v.push(("fabric-skin-agent-quickplay", fab, os("osx")));
    let mut forge_ely = plan(
        with_loader(
            modern_meta(),
            "cpw.mods.bootstraplauncher.BootstrapLauncher",
            json!(["-DlibraryDirectory=${library_directory}"]),
            json!(["--launchTarget", "forgeclient"]),
        ),
        json!({"name": "ElySteve", "uuid": "e".repeat(32), "token": "ELYTOKEN", "xuid": "0", "user_type": "mojang", "online": true, "injector": true}),
    );
    forge_ely.agents = vec![vx_game::launch::authlib::AuthlibInjector::agent_arg(
        std::path::Path::new("/data/authlib/authlib-injector-1.2.8.jar"),
        vx_game::launch::authlib::API_ROOT,
    )
    .unwrap()];
    v.push(("forge-elyby", forge_ely, os("linux")));
    v
}

#[test]
fn launch_command_matrix_matches_python_byte_for_byte() {
    let mut o = oracle!();
    let m = matrix();
    assert_eq!(m.len(), 16);
    for (name, p, o_info) in m {
        let py =
            o.call(json!({"op": "build_command", "plan": plan_json(&p), "os": os_json(&o_info)}));
        let rs = build_command(&p, &o_info).unwrap();
        assert_eq!(json!({"ok": rs}), py, "fixture {name}");
        assert_eq!(
            json!(redact(&rs)),
            o.call(json!({"op": "redact_command", "command": rs})),
            "redact {name}"
        );
    }
}

#[test]
fn library_resolution_matches_python() {
    let mut o = oracle!();
    let meta = json!({"id": "1.12.2", "libraries": [
        {"name": "com.mojang:patchy:1.1", "downloads": {"artifact": {"path": "com/mojang/patchy/1.1/patchy-1.1.jar", "url": "https://libraries.minecraft.net/com/mojang/patchy/1.1/patchy-1.1.jar", "sha1": "aa", "size": 15817}}},
        {"name": "org.lwjgl.lwjgl:lwjgl-platform:2.9.4", "natives": {"linux": "natives-linux", "windows": "natives-windows-${arch}", "osx": "natives-osx"},
         "extract": {"exclude": ["META-INF/"]},
         "downloads": {"classifiers": {"natives-linux": {"path": "org/lwjgl/n-linux.jar", "url": "https://libraries.minecraft.net/n-linux.jar", "sha1": "bb", "size": 1},
                                       "natives-windows-64": {"path": "org/lwjgl/n-win64.jar", "url": "https://libraries.minecraft.net/n-win64.jar", "sha1": "cc", "size": 2},
                                       "natives-osx": {"path": "org/lwjgl/n-osx.jar", "url": "https://libraries.minecraft.net/n-osx.jar"}}}},
        {"name": "net.fabricmc:fabric-loader:0.16.9", "url": "https://maven.fabricmc.net/"},
        {"name": "ca.weblite:java-objc-bridge:1.0.0", "rules": [{"action": "allow", "os": {"name": "osx"}}], "downloads": {"artifact": {"path": "ca/objc.jar", "url": "https://libraries.minecraft.net/ca/objc.jar"}}},
        {"name": "net.minecraftforge:forge:1.12.2:client", "downloads": {"artifact": {"path": "net/minecraftforge/forge-client.jar", "url": ""}}},
        {"name": "com.mojang:patchy:1.1", "downloads": {"artifact": {"path": "com/mojang/patchy/1.1/patchy-1.1.jar", "url": "https://libraries.minecraft.net/com/mojang/patchy/1.1/patchy-1.1.jar"}}},
        {"name": "x:rule-version:1", "rules": [{"action": "allow"}, {"action": "disallow", "os": {"name": "linux", "version": "^6\\."}}]},
        {"name": "old:range:1", "rules": [{"action": "allow", "os": {"versionRange": {"min": "6.0", "max": "7.0"}}}]}
    ]});
    let d = tempfile::tempdir().unwrap();
    let root = d.path().join("home");
    for o_info in [
        os("linux"),
        os("windows"),
        os("osx"),
        OsInfo {
            name: "linux".into(),
            arch: "x86".into(),
            version: "5.4".into(),
        },
    ] {
        let py =
            o.call(json!({"op": "libraries", "meta": meta, "os": os_json(&o_info), "root": root}));
        let paths = vx_core::paths::Paths::new(&root);
        let dl = std::sync::Arc::new(vx_net::downloader::Downloader::new(
            std::sync::Arc::new(|| 1),
            None,
            None,
        ));
        let m = vx_game::launch::mojang::Mojang::new(paths, dl, Some(o_info.clone()));
        let libs = m.libraries(&meta).unwrap();
        let s = |p: &PathBuf| p.to_string_lossy().to_string();
        let rs = json!({"items": libs.items.iter().map(|i| json!({"url": i.url, "dest": s(&i.dest), "size": i.size, "sha1": i.sha1})).collect::<Vec<_>>(),
                        "classpath": libs.classpath.iter().map(s).collect::<Vec<_>>(),
                        "natives": libs.natives.iter().map(|(j, e)| json!([s(j), e])).collect::<Vec<_>>(),
                        "local": libs.local.iter().map(s).collect::<Vec<_>>()});
        assert_eq!(rs, py, "{o_info:?}");
    }
    let bad = json!({"id": "x", "libraries": [{"name": "a:b:c", "downloads": {"artifact": {"path": "../../evil.jar", "url": "https://libraries.minecraft.net/x"}}}]});
    let py =
        o.call(json!({"op": "libraries", "meta": bad, "os": os_json(&os("linux")), "root": root}));
    let paths = vx_core::paths::Paths::new(&root);
    let dl = std::sync::Arc::new(vx_net::downloader::Downloader::new(
        std::sync::Arc::new(|| 1),
        None,
        None,
    ));
    let m = vx_game::launch::mojang::Mojang::new(paths, dl, Some(os("linux")));
    assert_eq!(json!({"err": m.libraries(&bad).unwrap_err().message}), py);
}

#[test]
fn argument_splitting_matches_python_shlex() {
    let mut o = oracle!();
    for t in [
        r#"-Xmx2G -Dx="a b""#,
        r#"'single quoted' "dq \" in" back\ slash"#,
        r#"a"b"c '' "" x"#,
        "trailing\\",
        "\"open",
        "  ",
        r#""\\path\\x" "a\$b""#,
    ] {
        let rs = match split_args(t) {
            Ok(v) => json!({"ok": v}),
            Err(e) => json!({"err": e.message}),
        };
        assert_eq!(rs, o.call(json!({"op": "split_args", "text": t})), "{t:?}");
    }
}

#[test]
fn log_parsing_and_java_versions_match_python() {
    let mut o = oracle!();
    let lines = [
        "[12:00:01] [Render thread/INFO]: Setting user: Steve",
        "<log4j:Event logger=\"net.minecraft\" timestamp=\"1\" level=\"WARN\" thread=\"Render &amp; thread\">",
        "  <log4j:Message><![CDATA[first line",
        "second line]]></log4j:Message>",
        "</log4j:Event>",
        "Exception in thread \"main\" java.lang.RuntimeException",
        "\tat net.minecraft.Main.main(Main.java:1)",
        "",
        "plain text\r\n",
        "<log4j:Event level=\"ERROR\" thread=\"x\"><log4j:Message><![CDATA[one]]></log4j:Message></log4j:Event>",
    ];
    let mut p = vx_game::launch::logparse::LogParser::default();
    let rs: Vec<Value> = lines
        .iter()
        .flat_map(|l| p.feed(l))
        .map(|l| json!([l.level, l.text]))
        .collect();
    assert_eq!(json!(rs), o.call(json!({"op": "logparse", "lines": lines})));
    let versions = ["1.8.0_392", "21.0.5", "17", "1.7", "abc", "25-ea"];
    let rs: Vec<Option<i64>> = versions
        .iter()
        .map(|v| vx_game::launch::java::major_of(v))
        .collect();
    assert_eq!(
        json!(rs),
        o.call(json!({"op": "major_of", "versions": versions}))
    );
}

#[test]
fn rules_evaluation_matches_python_through_expand_args() {
    let mut o = oracle!();
    // the same meta through build_command on every OS and feature set covers allowed() and expand_args()
    for name in ["linux", "windows", "osx"] {
        for (w, h) in [(0, 0), (800, 600)] {
            let mut p = plan(modern_meta(), offline());
            (p.width, p.height) = (w, h);
            let py = o.call(
                json!({"op": "build_command", "plan": plan_json(&p), "os": os_json(&os(name))}),
            );
            assert_eq!(
                json!({"ok": build_command(&p, &os(name)).unwrap()}),
                py,
                "{name} {w}x{h}"
            );
        }
    }
}

/// A real process run: a fake "java" script prints log lines, exits with a code; console events, state, stats.
#[cfg(unix)]
#[test]
fn game_session_runs_a_process_and_records_play() {
    use std::sync::{Arc, Mutex};
    use std::time::Duration;
    let d = tempfile::tempdir().unwrap();
    let bus = vx_core::events::EventBus::new();
    let console = Arc::new(Mutex::new(vec![]));
    let c = console.clone();
    bus.subscribe(
        move |_, v| {
            c.lock().unwrap().extend(
                v["lines"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .map(|l| l["text"].as_str().unwrap().to_string()),
            )
        },
        Some("console"),
    );
    let played = Arc::new(Mutex::new(None));
    let p2 = played.clone();
    let s = vx_game::launch::gameproc::GameSession::new(
        "abc",
        bus,
        Box::new(move |secs| *p2.lock().unwrap() = Some(secs)),
    );
    s.secrets.lock().unwrap().push("SECRETTOKEN".into());
    let cmd: Vec<String> = [
        "sh",
        "-c",
        "echo '[main/INFO] hello SECRETTOKEN'; echo oops >&2; exit 3",
    ]
    .map(String::from)
    .to_vec();
    s.attach(&cmd, d.path(), None, &[]).unwrap();
    assert!(s.wait_ended(Duration::from_secs(10)));
    assert_eq!(s.state(), "crashed");
    assert_eq!(s.to_value()["exit_code"], 3);
    let lines = console.lock().unwrap().clone();
    assert!(
        lines.contains(&"[main/INFO] hello ***".to_string()),
        "{lines:?}"
    );
    assert!(lines.contains(&"oops".to_string()));
    assert!(lines
        .iter()
        .any(|l| l == "[VortexMC] Game exited with code 3"));
    assert!(played.lock().unwrap().is_some());
}

#[cfg(unix)]
#[path = "fake/mod.rs"]
mod elyfake;
#[path = "../../vx-net/tests/fake/mod.rs"]
mod netfake;

#[cfg(unix)]
#[allow(dead_code)]
struct Rig {
    d: tempfile::TempDir,
    ctx: std::sync::Arc<vx_core::context::AppContext>,
    s: netfake::FakeServer,
    launcher: std::sync::Arc<vx_game::launch::launcher::Launcher>,
    instances: std::sync::Arc<vx_game::launch::instances::Instances>,
    accounts: std::sync::Arc<vx_game::accounts::AccountServices>,
    java: std::path::PathBuf,
    argv: std::path::PathBuf,
    hold: std::path::PathBuf,
    asset_hash: String,
}

/// The Python `game` fixture of test_launch.py: Mojang served by the fake server, a fake Java, an offline "Steve",
/// instance "abc" on 1.21.1. `body` is the part of the fake Java script that plays the game.
#[cfg(unix)]
fn rig(body: &str, no_system_java: bool) -> Option<Rig> {
    use sha1::Digest;
    use std::os::unix::fs::PermissionsExt;
    use std::sync::Arc;
    let s = netfake::FakeServer::start()?;
    let d = tempfile::tempdir().unwrap();
    std::env::set_var("VORTEXMC_TOKEN_STORE", "memory");
    let ctx = vx_core::context::AppContext::create(Some(d.path().join("home"))).unwrap();
    let sha = |b: &[u8]| hex::encode(sha1::Sha1::digest(b));
    let jar = b"client-jar-bytes".to_vec();
    let lib = b"library-bytes".to_vec();
    let asset = b"an-asset".to_vec();
    let asset_hash = sha(&asset);
    let index = serde_json::to_vec(&json!({"objects": {"minecraft/lang/en_us.json": {"hash": asset_hash, "size": asset.len()}}})).unwrap();
    let meta = json!({"id": "1.21.1", "type": "release", "mainClass": "net.minecraft.client.main.Main",
        "javaVersion": {"majorVersion": 21}, "arguments": modern_meta()["arguments"].clone(),
        "assetIndex": {"id": "17", "url": format!("{}/index.json", s.base), "sha1": sha(&index), "size": index.len()},
        "downloads": {"client": {"url": format!("{}/client.jar", s.base), "sha1": sha(&jar), "size": jar.len()}},
        "libraries": [{"name": "a:b:1", "downloads": {"artifact": {"path": "a/b/1/b-1.jar", "url": format!("{}/lib.jar", s.base), "sha1": sha(&lib), "size": lib.len()}}}]});
    let meta_bytes = serde_json::to_vec(&meta).unwrap();
    let manifest = json!({"latest": {"release": "1.21.1"}, "versions": [{"id": "1.21.1", "type": "release", "url": format!("{}/1.21.1.json", s.base), "sha1": sha(&meta_bytes)}]});
    for (p, b) in [
        ("/manifest.json", serde_json::to_vec(&manifest).unwrap()),
        ("/1.21.1.json", meta_bytes),
        ("/client.jar", jar),
        ("/lib.jar", lib),
        ("/index.json", index),
        (&*format!("/res/{}/{}", &asset_hash[..2], asset_hash), asset),
    ] {
        s.file(p, &b);
    }
    // a fake Java: answers the version probe, otherwise records its arguments
    let java = d.path().join("java");
    let argv = d.path().join("argv.txt");
    let hold = d.path().join("hold");
    std::fs::write(&java, format!("#!/bin/sh\nif [ \"$1\" = -XshowSettings:properties ]; then\n  echo '    java.version = 21.0.5' >&2\n  echo '    os.arch = amd64' >&2\n  exit 0\nfi\nfor a in \"$@\"; do printf '%s\\n' \"$a\"; done > {}\n{}", argv.display(), body.replace("HOLD", &hold.display().to_string()))).unwrap();
    std::fs::set_permissions(&java, std::fs::Permissions::from_mode(0o755)).unwrap();
    let net = vx_net::Net::new(
        &ctx,
        Arc::new(vx_core::audit::AuditLog::new(ctx.paths.audit_file())),
    );
    let accounts = vx_game::accounts::AccountServices::new(
        &ctx,
        net.audit.clone(),
        vx_game::accounts::Wiring {
            microsoft: false,
            ..Default::default()
        },
    );
    accounts.accounts.add_offline("Steve").unwrap();
    let mut mojang =
        vx_game::launch::mojang::Mojang::new(ctx.paths.clone(), net.downloader.clone(), None);
    mojang.manifest_url = format!("{}/manifest.json", s.base);
    mojang.resources_url = format!("{}/res", s.base);
    let mojang = Arc::new(mojang);
    let mut javam =
        vx_game::launch::java::JavaManager::new(ctx.paths.clone(), net.downloader.clone());
    if no_system_java {
        javam.candidates = Some(vec![]);
        javam.adoptium = format!("{}/v3", s.base); // nothing published there: a readable failure
    }
    let javam = Arc::new(javam);
    let instances = Arc::new(vx_game::launch::instances::Instances::new(
        ctx.paths.instances_dir(),
    ));
    let idir = ctx.paths.instances_dir().join("abc");
    std::fs::create_dir_all(&idir).unwrap();
    std::fs::write(idir.join("instance.json"), serde_json::to_vec(&json!({"id": "abc", "name": "Test", "mc_version": "1.21.1", "memory_mb": 2048, "java_path": java.to_string_lossy()})).unwrap()).unwrap();
    let launcher = vx_game::launch::launcher::Launcher::new(
        ctx.bus.clone(),
        ctx.tasks.clone(),
        instances.clone(),
        accounts.accounts.clone(),
        mojang.clone(),
        javam,
        accounts.sessions.clone(),
        None,
    );
    Some(Rig {
        d,
        ctx,
        s,
        launcher,
        instances,
        accounts,
        java,
        argv,
        hold,
        asset_hash,
    })
}

/// End to end: a vanilla instance launched through the Launcher with Mojang served by the Python fake server and a
/// fake Java that records its argv. The recorded argv must equal build_command for the same plan.
#[cfg(unix)]
#[test]
fn a_vanilla_instance_launches_end_to_end() {
    use std::time::{Duration, Instant};
    let Some(Rig { d: _d, ctx, s, launcher, instances, argv, hold, asset_hash, .. }) = rig(
        "echo '[main/INFO] game started'\nif [ -f HOLD ]; then sleep 60; fi\necho 'Setting user: Steve from /home/somebody/game with accessToken=abcdef123456'\nexit 0\n",
        false,
    ) else {
        return;
    };
    let started = launcher.launch("abc", false, None).unwrap();
    assert_eq!(started["state"], "preparing");
    let end = Instant::now() + Duration::from_secs(20);
    while launcher.state("abc") != "stopped"
        && launcher.state("abc") != "crashed"
        && Instant::now() < end
    {
        std::thread::sleep(Duration::from_millis(50));
    }
    let console: Vec<String> = launcher
        .console("abc", 0)
        .iter()
        .map(|l| l["text"].as_str().unwrap().to_string())
        .collect();
    assert_eq!(launcher.state("abc"), "stopped", "{console:?}");
    assert!(console.iter().any(|l| l == "[main/INFO] game started"));
    let got: Vec<String> = std::fs::read_to_string(&argv)
        .unwrap()
        .lines()
        .map(String::from)
        .collect();
    assert_eq!(got[0], "-XX:+UseG1GC");
    assert!(
        got.contains(&"-Xmx2048M".to_string())
            && got.contains(&"net.minecraft.client.main.Main".to_string())
    );
    let cp = &got[got.iter().position(|a| a == "-cp").unwrap() + 1];
    assert!(cp.ends_with("versions/1.21.1/1.21.1.jar") && cp.contains("libraries/a/b/1/b-1.jar"));
    assert!(ctx
        .paths
        .shared_dir()
        .join(format!(
            "assets/objects/{}/{}",
            &asset_hash[..2],
            asset_hash
        ))
        .is_file());
    let inst = instances.get("abc").unwrap();
    assert_eq!(inst["sessions"], 1);
    assert!(inst["last_played"].as_f64().unwrap() > 0.0);
    let exported = launcher.export_console("abc").unwrap();
    assert!(exported.contains("vortexmc-console-"));
    // test_hardening_runtime.py::test_console_export_is_redacted: the account name, the home folder and the token are gone
    let text = std::fs::read_to_string(&exported).unwrap();
    assert!(text.contains("game started"), "{text}");
    assert!(
        !text.contains("Steve") && !text.contains("somebody") && !text.contains("abcdef123456"),
        "{text}"
    );
    // test_launch.py::test_full_launch: the console ends with the exit line, is read once, and a second launch of the
    // same version downloads nothing again (shared cache)
    assert!(
        console
            .iter()
            .any(|l| l.ends_with("Game exited with code 0")),
        "{console:?}"
    );
    assert!(launcher.console("abc", 10_000).is_empty());
    let client_hits =
        |s: &netfake::FakeServer| s.seen().iter().filter(|(p, _)| p == "/client.jar").count();
    let before = client_hits(&s);
    assert!(before >= 1);
    launcher.launch("abc", false, None).unwrap();
    let end = Instant::now() + Duration::from_secs(20);
    while launcher.state("abc") != "stopped" && Instant::now() < end {
        std::thread::sleep(Duration::from_millis(30));
    }
    assert_eq!(
        client_hits(&s),
        before,
        "the client jar came from the shared cache"
    );
    // test_hardening_runtime.py::test_closing_the_launcher_stops_a_game_and_runs_its_exit_hooks: closing the launcher
    // stops a game that is still running; the exit hook (play time) ran once more.
    std::fs::write(&hold, "").unwrap();
    launcher.launch("abc", false, None).unwrap();
    let end = Instant::now() + Duration::from_secs(20);
    while launcher.state("abc") != "running" && Instant::now() < end {
        std::thread::sleep(Duration::from_millis(50));
    }
    assert_eq!(launcher.state("abc"), "running");
    launcher.shutdown();
    assert_eq!(launcher.state("abc"), "stopped");
    assert_eq!(instances.get("abc").unwrap()["sessions"], 3);
}

/// stop_instance: a running game gets TERM (to its whole process group) and ends as "stopped", not "crashed", and its
/// exit hooks (crash recorder, safe-mode restore) run once.
#[cfg(unix)]
#[test]
fn stopping_a_running_game_ends_it_as_stopped_and_runs_the_exit_hooks() {
    use std::sync::{
        atomic::{AtomicUsize, Ordering},
        Arc,
    };
    use std::time::{Duration, Instant};
    let d = tempfile::tempdir().unwrap();
    let s = vx_game::launch::gameproc::GameSession::new(
        "abc",
        vx_core::events::EventBus::new(),
        Box::new(|_| {}),
    );
    let finished = Arc::new(AtomicUsize::new(0));
    let (f2, e2) = (finished.clone(), finished.clone());
    *s.on_finish.lock().unwrap() = Some(Box::new(move |_, _, _| {
        f2.fetch_add(1, Ordering::SeqCst);
    }));
    *s.on_end.lock().unwrap() = Some(Box::new(move || {
        e2.fetch_add(10, Ordering::SeqCst);
    }));
    let cmd: Vec<String> = ["sh", "-c", "echo started; sleep 30"]
        .map(String::from)
        .to_vec();
    s.attach(&cmd, d.path(), None, &[]).unwrap();
    let end = Instant::now() + Duration::from_secs(5);
    while s.state() != "running" && Instant::now() < end {
        std::thread::sleep(Duration::from_millis(20))
    }
    assert_eq!(s.state(), "running");
    s.stop();
    assert!(s.wait_ended(Duration::from_secs(15)));
    assert_eq!(s.state(), "stopped");
    assert_eq!(
        finished.load(Ordering::SeqCst),
        11,
        "on_finish and on_end each ran once"
    );
}

// --- test_launch.py, the Launcher-level cases (a fake Java instead of a real JDK) -------------------------------------
#[cfg(unix)]
fn wait_state(r: &Rig, states: &[&str]) -> &'static str {
    let end = std::time::Instant::now() + std::time::Duration::from_secs(30);
    while std::time::Instant::now() < end {
        let st = r.launcher.state("abc");
        if states.contains(&st) {
            return st;
        }
        std::thread::sleep(std::time::Duration::from_millis(30));
    }
    panic!(
        "state never reached {states:?}: {:?}",
        r.launcher.console("abc", 0)
    );
}

#[cfg(unix)]
fn console_text(r: &Rig) -> String {
    r.launcher
        .console("abc", 0)
        .iter()
        .map(|l| l["text"].as_str().unwrap_or("").to_string())
        .collect::<Vec<_>>()
        .join("\n")
}

#[cfg(unix)]
fn set_java(r: &Rig, path: &str) {
    let f = r.d.path().join("home/instances/abc/instance.json");
    let mut v: Value = serde_json::from_str(&std::fs::read_to_string(&f).unwrap()).unwrap();
    v["java_path"] = json!(path);
    std::fs::write(&f, v.to_string()).unwrap();
}

#[cfg(unix)]
#[test]
fn a_crash_is_reported_with_its_error_lines() {
    let Some(r) = rig(
        "echo 'plain startup'\necho 'Exception in thread \"main\" java.lang.RuntimeException: boom' >&2\nexit 1\n",
        false,
    ) else {
        return;
    };
    r.launcher.launch("abc", false, None).unwrap();
    assert_eq!(wait_state(&r, &["stopped", "crashed"]), "crashed");
    assert!(console_text(&r).contains("RuntimeException: boom"));
    assert!(
        r.launcher
            .console("abc", 0)
            .iter()
            .any(|l| l["level"] == "ERROR"),
        "an ERROR line is in the console"
    );
}

#[cfg(unix)]
#[test]
fn a_running_game_can_be_stopped_and_a_second_start_is_refused() {
    let Some(r) = rig("sleep 60\n", false) else {
        return;
    };
    r.launcher.launch("abc", false, None).unwrap();
    wait_state(&r, &["running"]);
    assert!(r.launcher.is_active("abc"));
    // already running: validation, like Python's second launch_instance
    assert_eq!(
        r.launcher.launch("abc", false, None).unwrap_err().code,
        "validation"
    );
    r.launcher.stop("abc");
    assert_eq!(wait_state(&r, &["stopped", "crashed"]), "stopped");
    assert!(!r.launcher.is_active("abc"));
}

#[cfg(unix)]
#[test]
fn a_network_failure_surfaces_as_a_crash_with_the_status() {
    let Some(r) = rig("exit 0\n", false) else {
        return;
    };
    r.s.faults("/client.jar", json!([404, 404, 404, 404, 404, 404]));
    r.launcher.launch("abc", false, None).unwrap();
    assert_eq!(wait_state(&r, &["stopped", "crashed"]), "crashed");
    let text = console_text(&r);
    assert!(text.contains("404"), "{text}");
    // the console shows the crash a moment before the task records its error
    let end = std::time::Instant::now() + std::time::Duration::from_secs(5);
    while r
        .ctx
        .tasks
        .list()
        .last()
        .is_some_and(|t| t["state"] == "running")
        && std::time::Instant::now() < end
    {
        std::thread::sleep(std::time::Duration::from_millis(20));
    }
    let tasks = r.ctx.tasks.list();
    let last = tasks.last().unwrap();
    assert_eq!(last["state"], "error");
    assert!(last["error"].as_str().unwrap().contains("404"));
}

#[cfg(unix)]
#[test]
fn no_account_is_a_clear_error() {
    let Some(r) = rig("exit 0\n", false) else {
        return;
    };
    let id = r.accounts.accounts.list()["accounts"][0]["id"]
        .as_str()
        .unwrap()
        .to_string();
    r.accounts.accounts.remove(&id).unwrap();
    assert_eq!(
        r.launcher.launch("abc", false, None).unwrap_err().code,
        "no_account"
    );
}

#[cfg(unix)]
#[test]
fn a_java_that_does_not_run_crashes_the_launch_with_a_reason() {
    // Python's first half (launch_blocked before the launch) is the health gate: vx-health's java rule + the gate test.
    let Some(r) = rig("exit 0\n", false) else {
        return;
    };
    set_java(&r, "/no/such/java");
    r.launcher.launch("abc", true, None).unwrap();
    assert_eq!(wait_state(&r, &["stopped", "crashed"]), "crashed");
    assert!(
        console_text(&r).contains("does not run"),
        "{}",
        console_text(&r)
    );
}

#[cfg(unix)]
#[test]
fn a_missing_java_triggers_the_managed_install_and_its_readable_failure() {
    let Some(r) = rig("exit 0\n", true) else {
        return;
    };
    set_java(&r, "");
    r.launcher.launch("abc", false, None).unwrap();
    assert_eq!(wait_state(&r, &["stopped", "crashed"]), "crashed");
    assert!(
        console_text(&r).contains("has no Java 21 build"),
        "{}",
        console_text(&r)
    );
}

// --- test_launch.py, the command cases with the Python test's own fixtures (also compared with Python) --------------
fn py_modern() -> Value {
    json!({
        "id": "26.4", "type": "snapshot", "mainClass": "net.minecraft.client.main.Main",
        "assetIndex": {"id": "36"}, "assets": "36",
        "arguments": {
            "default-user-jvm": ["-XX:MaxRAMPercentage=25"],
            "jvm": [{"rules": [{"action": "allow", "os": {"name": "osx"}}], "value": ["-XstartOnFirstThread"]},
                    "-Djava.library.path=${natives_directory}/java", "-cp", "${classpath}"],
            "game": ["--username", "${auth_player_name}", "--accessToken", "${auth_access_token}",
                     {"rules": [{"action": "allow", "features": {"is_demo_user": true}}], "value": "--demo"},
                     {"rules": [{"action": "allow", "features": {"has_custom_resolution": true}}],
                      "value": ["--width", "${resolution_width}", "--height", "${resolution_height}"]}]}})
}

fn py_legacy() -> Value {
    json!({"id": "1.8.9", "mainClass": "net.minecraft.client.main.Main", "assets": "1.8", "assetIndex": {"id": "1.8"},
           "minecraftArguments": "--username ${auth_player_name} --session ${auth_session} --userProperties ${user_properties} --assetsDir ${game_assets}"})
}

fn py_plan(meta: Value) -> LaunchPlan {
    LaunchPlan {
        meta,
        java: "java".into(),
        account: json!({"name": "Steve", "uuid": "abc", "token": "0", "xuid": "0", "user_type": "legacy", "online": false}),
        game_dir: "/g".into(),
        natives_dir: "/n".into(),
        classpath: vec!["/l/a.jar".into()],
        client_jar: "/v/c.jar".into(),
        assets_root: "/a".into(),
        memory_mb: 4096,
        ..Default::default()
    }
}

fn linux_py() -> OsInfo {
    OsInfo {
        name: "linux".into(),
        arch: "x86_64".into(),
        version: "6.1".into(),
    }
}

/// Run Rust's command and Python's for the same plan: they must agree, and the Python test's checks run on the result.
fn both(p: &LaunchPlan, os: &OsInfo) -> Vec<String> {
    let rs = build_command(p, os).unwrap();
    if let Some(mut o) = vx_core::testing::Oracle::start() {
        let py = o.call(json!({"op": "build_command", "plan": plan_json(p), "os": os_json(os)}));
        assert_eq!(json!({"ok": rs}), py);
    }
    rs
}

/// The path as the command line spells it on this system (`\\` on Windows).
fn native(path: &str) -> String {
    vx_core::longpath::native(std::path::Path::new(path))
}

fn after(cmd: &[String], flag: &str) -> String {
    cmd[cmd.iter().position(|c| c == flag).unwrap() + 1].clone()
}

#[test]
fn modern_command() {
    let mut p = py_plan(py_modern());
    p.memory_mb = 2048;
    let cmd = both(&p, &linux_py());
    assert_eq!(cmd[..3], ["java", "-XX:MaxRAMPercentage=25", "-Xmx2048M"]);
    assert!(cmd.contains(&format!("-Djava.library.path={}/java", native("/n"))));
    assert!(!cmd.contains(&"-XstartOnFirstThread".to_string()));
    assert!(!cmd.contains(&"--demo".to_string()) && !cmd.contains(&"--width".to_string()));
    assert!(after(&cmd, "-cp").ends_with("c.jar") && after(&cmd, "--username") == "Steve");
    assert!(!cmd.iter().any(|c| c.contains("${")));
}

#[test]
fn resolution_and_custom_jvm_replace_defaults() {
    let mut p = py_plan(py_modern());
    (p.width, p.height) = (1280, 720);
    p.jvm_args = "-Dmine=1".into();
    let cmd = both(&p, &linux_py());
    assert!(
        !cmd.contains(&"-XX:MaxRAMPercentage=25".to_string())
            && cmd.contains(&"-Dmine=1".to_string())
    );
    assert_eq!(after(&cmd, "--width"), "1280");
}

#[test]
fn mac_rule_applies() {
    let mac = OsInfo {
        name: "osx".into(),
        arch: "arm64".into(),
        version: "14".into(),
    };
    assert!(both(&py_plan(py_modern()), &mac).contains(&"-XstartOnFirstThread".to_string()));
}

#[test]
fn log_config_argument_comes_before_main_class() {
    let mut p = py_plan(py_modern());
    p.log_arg = "-Dlog4j.configurationFile=${path}".into();
    p.log_config = Some("/c.xml".into());
    let cmd = both(&p, &linux_py());
    let at = |s: &str| cmd.iter().position(|c| c == s).unwrap();
    let config = format!("-Dlog4j.configurationFile={}", native("/c.xml"));
    assert!(at(&config) < at("net.minecraft.client.main.Main"));
}

#[test]
fn legacy_command() {
    let mut p = py_plan(py_legacy());
    (p.width, p.height) = (800, 600);
    let cmd = both(&p, &linux_py());
    let natives = format!("-Djava.library.path={}", native("/n"));
    assert!(cmd.contains(&natives) && cmd.contains(&"-cp".to_string()));
    assert_eq!(after(&cmd, "--session"), "0");
    assert_eq!(after(&cmd, "--userProperties"), "{}");
    assert_eq!(after(&cmd, "--assetsDir"), native("/a/virtual/1.8"));
    assert_eq!(cmd[cmd.len() - 2..], ["--height", "600"]);
    assert!(!cmd.iter().any(|c| c.contains("${")));
}

#[test]
fn redact_hides_tokens() {
    // the matrix test above also compares redact() with Python's on all 16 fixtures
    let cmd = [
        "java",
        "--accessToken",
        "SECRET",
        "--xuid",
        "42",
        "--username",
        "Steve",
    ]
    .map(String::from);
    let shown = redact(&cmd);
    assert!(!shown.contains("SECRET") && !shown.contains("42") && shown.contains("Steve"));
}

#[test]
fn signed_in_account_reaches_the_command_line_and_stays_out_of_logs() {
    let mut meta = py_modern();
    meta["arguments"] = json!({"game": ["--accessToken", "${auth_access_token}", "--xuid", "${auth_xuid}", "--userType", "${user_type}"], "jvm": []});
    let mut p = py_plan(meta);
    p.account = json!({"name": "Alex", "uuid": "abc", "token": "MCTOKEN", "xuid": "2535", "user_type": "msa", "online": true});
    let cmd = both(&p, &linux_py());
    assert_eq!(after(&cmd, "--accessToken"), "MCTOKEN");
    assert_eq!(after(&cmd, "--userType"), "msa");
    let shown = redact(&cmd);
    assert!(!shown.contains("MCTOKEN") && !shown.contains("2535"));
}

/// test_microsoft.py::test_dead_refresh_token_asks_for_sign_in, the launch half: an account whose sign-in expired stops
/// the launch before anything is downloaded.
#[cfg(unix)]
#[test]
fn an_expired_sign_in_stops_the_launch_with_its_own_code() {
    let Some(r) = rig("exit 0\n", false) else {
        return;
    };
    std::env::set_var("VORTEX_MS_LOGIN", "1");
    std::env::set_var("VORTEX_OWNER_GATE", "1");
    let fields = json!({"name": "Notch2", "uuid": "069a79f444e94726a5befca90e38aaf5", "needs_login": true, "owner": true});
    r.accounts
        .accounts
        .save_signed_in("microsoft", fields.as_object().unwrap(), true)
        .unwrap();
    let e = r.launcher.launch("abc", false, None).unwrap_err();
    std::env::remove_var("VORTEX_OWNER_GATE");
    assert_eq!(e.code, "sign_in_expired");
    assert_eq!(r.launcher.state("abc"), "idle", "nothing was started");
}

/// test_health.py::test_red_blocks_launch_until_confirmed_amber_does_not, the Launcher half: the health gate's answer
/// decides (blocked without a yes, started with one, and the summary rides along in the reply).
#[cfg(unix)]
#[test]
fn the_health_gate_blocks_a_launch_until_confirmed_and_amber_passes() {
    let Some(r) = rig("exit 0\n", false) else {
        return;
    };
    let level = std::sync::Arc::new(std::sync::Mutex::new("amber"));
    let l2 = level.clone();
    assert!(r
        .launcher
        .gate
        .set(Box::new(move |_id, confirmed| {
            let worst = *l2.lock().unwrap();
            if worst == "red" && !confirmed {
                return Err(vx_core::VxError::new(
                    "launch_blocked",
                    "1 problem will probably stop the game from starting",
                ));
            }
            Ok(json!({"worst": worst}))
        }))
        .is_ok());
    let out = r.launcher.launch("abc", false, None).unwrap();
    assert_eq!(out["health"]["worst"], "amber");
    wait_state(&r, &["stopped", "crashed"]);
    *level.lock().unwrap() = "red";
    let e = r.launcher.launch("abc", false, None).unwrap_err();
    assert_eq!(e.code, "launch_blocked");
    assert_eq!(r.launcher.state("abc"), "stopped", "nothing was started");
    let out = r.launcher.launch("abc", true, None).unwrap();
    assert_eq!(out["health"]["worst"], "red");
    wait_state(&r, &["stopped", "crashed"]);
}

// --- test_elyby_launch.py: an Ely.by account through the Launcher (the fake Java records what a JVM would get) -----
#[cfg(unix)]
const AGENT: &[u8] = b"a-stand-in-agent-jar";

#[cfg(unix)]
struct ElyRig {
    r: Rig,
    ely: elyfake::Fake,
    launcher: std::sync::Arc<vx_game::launch::launcher::Launcher>,
    services: std::sync::Arc<vx_game::accounts::AccountServices>,
}

#[cfg(unix)]
fn ely_rig() -> Option<ElyRig> {
    use sha2::Digest;
    use std::sync::Arc;
    let r = rig("echo \"$@\"\nexit 0\n", false)?;
    let ely = elyfake::Fake::start("ely")?;
    r.s.file("/agent.jar", AGENT);
    let net = vx_net::Net::new(
        &r.ctx,
        Arc::new(vx_core::audit::AuditLog::new(r.ctx.paths.audit_file())),
    );
    let accounts = vx_game::accounts::AccountServices::new(
        &r.ctx,
        net.audit.clone(),
        vx_game::accounts::Wiring {
            microsoft: false,
            ely_base: ely.base(),
            skin_system: ely.base(),
            ring: Some(Box::new(vx_game::accounts::vault::MemoryRing::default())),
            ..Default::default()
        },
    );
    let a = accounts
        .sessions
        .ely
        .sign_in("steve@example.org", "hunter2", &Value::Null, None)
        .unwrap();
    accounts
        .accounts
        .set_active(a["id"].as_str().unwrap())
        .unwrap();
    let mut mojang =
        vx_game::launch::mojang::Mojang::new(r.ctx.paths.clone(), net.downloader.clone(), None);
    mojang.manifest_url = format!("{}/manifest.json", r.s.base);
    mojang.resources_url = format!("{}/res", r.s.base);
    let launcher = vx_game::launch::launcher::Launcher::new(
        r.ctx.bus.clone(),
        r.ctx.tasks.clone(),
        r.instances.clone(),
        accounts.accounts.clone(),
        Arc::new(mojang),
        Arc::new(vx_game::launch::java::JavaManager::new(
            r.ctx.paths.clone(),
            net.downloader.clone(),
        )),
        accounts.sessions.clone(),
        None,
    );
    let mut injector = vx_game::launch::authlib::AuthlibInjector::new(
        r.ctx.paths.root.join("authlib"),
        net.downloader.clone(),
    );
    injector.url = format!("{}/agent.jar", r.s.base);
    injector.sha256 = hex::encode(sha2::Sha256::digest(AGENT));
    injector.size = AGENT.len() as u64;
    assert!(launcher.injector.set(injector).is_ok());
    Some(ElyRig {
        r,
        ely,
        launcher,
        services: accounts,
    })
}

#[cfg(unix)]
fn run(e: &ElyRig) -> (&'static str, Vec<String>, String) {
    e.launcher.launch("abc", false, None).unwrap();
    let end = std::time::Instant::now() + std::time::Duration::from_secs(30);
    let state = loop {
        let s = e.launcher.state("abc");
        if s == "stopped" || s == "crashed" {
            break s;
        }
        assert!(
            std::time::Instant::now() < end,
            "{:?}",
            e.launcher.console("abc", 0)
        );
        std::thread::sleep(std::time::Duration::from_millis(30));
    };
    let argv = std::fs::read_to_string(&e.r.argv)
        .unwrap_or_default()
        .lines()
        .map(String::from)
        .collect();
    let text = e
        .launcher
        .console("abc", 0)
        .iter()
        .map(|l| l["text"].as_str().unwrap_or("").to_string())
        .collect::<Vec<_>>()
        .join("\n");
    (state, argv, text)
}

#[cfg(unix)]
#[test]
fn an_ely_by_account_starts_java_with_the_pinned_agent() {
    let Some(e) = ely_rig() else { return };
    let (state, argv, text) = run(&e);
    assert_eq!(state, "stopped", "{text}");
    let at = argv
        .iter()
        .position(|a| a.starts_with("-javaagent:"))
        .unwrap();
    assert!(argv[at].ends_with("=ely.by"));
    assert!(
        at < argv
            .iter()
            .position(|a| a.ends_with("client.main.Main"))
            .unwrap()
    );
    let jar = &argv[at]["-javaagent:".len()..argv[at].len() - "=ely.by".len()];
    assert_eq!(std::fs::read(jar).unwrap(), AGENT);
    let after = |flag: &str| argv[argv.iter().position(|a| a == flag).unwrap() + 1].clone();
    assert_eq!(after("--username"), "ElySteve");
    assert_eq!(after("--uuid"), "e".repeat(32));
    assert_eq!(after("--userType"), "mojang");
    let token = after("--accessToken");
    assert!(token.starts_with("ELYTOKEN"));
    assert!(!text.contains(&token), "the console never shows the token");
    assert!(text.contains("Signed in with Ely.by"), "{text}");
}

#[cfg(unix)]
#[test]
fn an_ely_by_outage_starts_the_game_without_the_agent_and_says_so() {
    let Some(e) = ely_rig() else { return };
    e.ely.setitem("status", "/auth/validate", json!(503));
    let (state, argv, text) = run(&e);
    assert_eq!(state, "stopped", "{text}");
    assert!(!argv.iter().any(|a| a.starts_with("-javaagent:")));
    assert!(argv.iter().any(|a| a == "--username"));
    assert!(text.contains("Could not renew the sign-in"), "{text}");
}

#[cfg(unix)]
#[test]
fn a_tampered_agent_stops_the_launch() {
    let Some(e) = ely_rig() else { return };
    e.r.s.file("/agent.jar", b"a-stand-in-agent-jarx");
    let (state, argv, _) = run(&e);
    assert_eq!(state, "crashed");
    assert!(argv.is_empty(), "Java never ran: {argv:?}");
}

#[cfg(unix)]
#[test]
fn the_agent_is_downloaded_once_and_checked_every_time() {
    let Some(e) = ely_rig() else { return };
    let inj = e.launcher.injector.get().unwrap();
    let jar = inj.ensure(None, (0.0, 1.0)).unwrap();
    assert_eq!(
        jar.file_name().unwrap().to_str().unwrap(),
        format!("authlib-injector-{}.jar", vx_game::launch::authlib::VERSION)
    );
    // same size, other bytes: caught by the hash and fetched again
    std::fs::write(&jar, vec![b'x'; AGENT.len()]).unwrap();
    inj.ensure(None, (0.0, 1.0)).unwrap();
    assert_eq!(std::fs::read(&jar).unwrap(), AGENT);
    let real = vx_game::launch::authlib::url();
    assert!(real.starts_with("https://github.com/yushijinhun/authlib-injector/releases/download/"));
    assert_eq!(vx_game::launch::authlib::SHA256.len(), 64);
    assert!(real.contains(vx_game::launch::authlib::VERSION));
    assert_eq!(vx_game::launch::authlib::API_ROOT, "ely.by");
}

/// test_skin_override.py at the launch: a skin mod in the instance wins over an offline player's launcher skin.
#[cfg(unix)]
#[test]
fn a_skin_mod_wins_over_the_launchers_skin_for_an_offline_player() {
    let Some(e) = ely_rig() else { return };
    let all = e.services.accounts.add_offline("Alex").unwrap();
    let alex = all["accounts"]
        .as_array()
        .unwrap()
        .iter()
        .find(|a| a["name"] == "Alex")
        .unwrap();
    e.services
        .accounts
        .set_active(alex["id"].as_str().unwrap())
        .unwrap();
    let picture = e.r.ctx.paths.root.join("skin.png");
    std::fs::write(&picture, b"png").unwrap();
    let look = json!({"skin": picture.to_string_lossy(), "model": "classic"});
    assert!(e.launcher.look.set(Box::new(move |_| look.clone())).is_ok());
    assert!(e
        .launcher
        .skin_mod
        .set(Box::new(|game| game
            .join("mods/csl.jar")
            .is_file()
            .then(|| "CustomSkinLoader".to_string())))
        .is_ok());
    let (state, argv, text) = run(&e);
    assert_eq!(state, "stopped", "{text}");
    assert!(
        argv.iter().any(|a| a.starts_with("-javaagent:")),
        "{argv:?}"
    );
    assert!(text.contains("Launcher skin applied"), "{text}");
    let mods = e.r.instances.game_dir("abc").unwrap().join("mods");
    std::fs::create_dir_all(&mods).unwrap();
    std::fs::write(mods.join("csl.jar"), b"x").unwrap();
    let (state, argv, text) = run(&e);
    assert_eq!(state, "stopped", "{text}");
    assert!(
        !argv.iter().any(|a| a.starts_with("-javaagent:")),
        "{argv:?}"
    );
    assert!(
        text.contains("CustomSkinLoader is installed: its skin is used instead"),
        "{text}"
    );
}
