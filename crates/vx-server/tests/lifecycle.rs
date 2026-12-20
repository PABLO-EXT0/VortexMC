//! Server processes, with a shell script standing in for `java -jar server.jar nogui` (unix only: the scripts are sh).
#![cfg(unix)]

use std::net::TcpListener;
use std::path::PathBuf;
use std::time::{Duration, Instant};
use vx_server::eula;
use vx_server::kind::ServerKind;
use vx_server::lifecycle::{Plan, State, Supervisor};
use vx_server::manifest::ServerManifest;
use vx_server::store::{ServerStore, JAR};

const DONE: &str = r#"echo '[00:00:01] [Server thread/INFO]: Done (0.1s)! For help, type "help"'"#;
/// Echoes every console line back (so it shows in the console), and exits 0 on "stop", like a server.
const ECHO_UNTIL_STOP: &str =
    r#"while read l; do echo "$l"; if [ "$l" = stop ]; then exit 0; fi; done"#;

fn free_port() -> u16 {
    let l = TcpListener::bind("127.0.0.1:0").unwrap();
    l.local_addr().unwrap().port()
}

fn manifest(id: &str, port: u16) -> ServerManifest {
    ServerManifest {
        id: id.into(),
        name: id.into(),
        kind: ServerKind::Vanilla,
        mc_version: "1.21.4".into(),
        build: String::new(),
        port,
        ram_mb: 1024,
        offline: false,
        created: 1.0,
        java_major: 21,
    }
}

/// A server folder with a (fake) jar, and the EULA accepted or not.
fn setup(id: &str, accept: bool) -> (tempfile::TempDir, ServerStore, u16) {
    let d = tempfile::tempdir().unwrap();
    let store = ServerStore::new(d.path().join("servers"));
    let port = free_port();
    store.save(&manifest(id, port)).unwrap();
    let dir = store.dir(id).unwrap();
    std::fs::write(dir.join(JAR), b"not a real jar").unwrap();
    if accept {
        std::fs::write(dir.join(eula::FILE), eula::text(true)).unwrap();
    }
    (d, store, port)
}

fn sh(
    store: &ServerStore,
    id: &str,
    script: &str,
) -> impl FnOnce(&ServerManifest) -> vx_core::VxResult<Plan> {
    let dir: PathBuf = store.dir(id).unwrap();
    let script = script.to_string();
    move |_m| {
        Ok(Plan {
            program: PathBuf::from("/bin/sh"),
            args: vec!["-c".into(), script],
            dir,
        })
    }
}

fn wait_until(what: &str, mut ok: impl FnMut() -> bool) {
    let end = Instant::now() + Duration::from_secs(10);
    while !ok() {
        assert!(Instant::now() < end, "timed out waiting for {what}");
        std::thread::sleep(Duration::from_millis(20));
    }
}

fn script_with(rest: &str) -> String {
    format!("{DONE}; {rest}")
}

#[test]
fn start_refuses_without_an_accepted_eula_and_runs_nothing() {
    let (_d, store, _) = setup("nope", false);
    let sup = Supervisor::default();
    let err = sup
        .start_with(&store, "nope", |_| panic!("the command must not be built"))
        .unwrap_err();
    assert_eq!(err.code, "validation");
    assert!(err.message.contains("EULA"), "{}", err.message);
    assert_eq!(sup.status("nope").state, State::Stopped);
}

#[test]
fn start_refuses_a_port_in_use() {
    let (_d, store, port) = setup("busy", true);
    let _held = TcpListener::bind(("0.0.0.0", port)).unwrap();
    let sup = Supervisor::default();
    let err = sup.check_start(&store, "busy").unwrap_err();
    assert!(err.message.contains("already in use"), "{}", err.message);
    assert_eq!(sup.status("busy").state, State::Stopped);
}

#[test]
fn a_missing_jar_is_refused() {
    let (_d, store, _) = setup("nojar", true);
    std::fs::remove_file(store.dir("nojar").unwrap().join(JAR)).unwrap();
    let err = Supervisor::default()
        .check_start(&store, "nojar")
        .unwrap_err();
    assert!(err.message.contains("jar"), "{}", err.message);
}

#[test]
fn unknown_servers_are_not_found() {
    let d = tempfile::tempdir().unwrap();
    let store = ServerStore::new(d.path().join("servers"));
    let sup = Supervisor::default();
    assert_eq!(
        sup.check_start(&store, "ghost").unwrap_err().code,
        "not_found"
    );
    assert_eq!(sup.status("ghost").state, State::Stopped);
    assert!(sup.command("ghost", "list").is_err());
}

#[test]
fn start_reaches_running_then_stops_through_its_console() {
    let (_d, store, port) = setup("world", true);
    let sup = Supervisor::default();
    let script = script_with(ECHO_UNTIL_STOP);
    let started = sup
        .start_with(&store, "world", sh(&store, "world", &script))
        .unwrap();
    assert_eq!(started.state, State::Starting);
    assert!(started.pid.is_some());

    wait_until("Done", || sup.status("world").state == State::Running);
    let status = sup.status("world");
    assert!(status.started.is_some());
    assert!(status.players.is_empty());

    // a second start while it runs is refused
    let again = sup.start_with(&store, "world", |_| panic!("not built twice"));
    assert!(again.unwrap_err().message.contains("already running"));

    // players come from the console lines the server writes
    sup.command(
        "world",
        "[00:00:05] [Server thread/INFO]: Alex joined the game",
    )
    .unwrap();
    sup.command(
        "world",
        "[00:00:06] [Server thread/INFO]: Sam joined the game",
    )
    .unwrap();
    wait_until("two players", || sup.status("world").players.len() == 2);
    assert_eq!(sup.status("world").players, ["Alex", "Sam"]);
    sup.command(
        "world",
        "[00:01:00] [Server thread/INFO]: Alex left the game",
    )
    .unwrap();
    wait_until("one player", || sup.status("world").players == ["Sam"]);

    // stop writes "stop" to stdin; the script exits 0 on it, well inside the grace
    let t = Instant::now();
    let stopped = sup.stop("world", Duration::from_secs(20));
    assert_eq!(stopped.state, State::Stopped);
    assert_eq!(stopped.exit_code, Some(0));
    assert!(
        stopped.players.is_empty(),
        "the player list clears when it stops"
    );
    assert!(
        t.elapsed() < Duration::from_secs(10),
        "a clean stop does not wait out the grace"
    );

    let (lines, _) = sup.console("world", 0);
    let texts: Vec<&str> = lines.iter().map(|l| l.text.as_str()).collect();
    assert!(texts.iter().any(|t| t.contains("Done (0.1s)")));
    assert!(texts
        .iter()
        .any(|t| t.contains("[VortexMC] Stopping the server")));
    assert!(texts.iter().any(|t| t.contains("exited with code 0")));
    assert!(!sup.is_running("world"));
    assert_eq!(store.get("world").unwrap().port, port);
    // a stopped server can start again
    sup.start_with(&store, "world", sh(&store, "world", &script))
        .unwrap();
    wait_until("running again", || {
        sup.status("world").state == State::Running
    });
    sup.kill("world");
}

#[test]
fn the_console_is_polled_by_sequence_number() {
    let (_d, store, _) = setup("poll", true);
    let sup = Supervisor::default();
    let script = script_with(ECHO_UNTIL_STOP);
    sup.start_with(&store, "poll", sh(&store, "poll", &script))
        .unwrap();
    wait_until("Done", || sup.status("poll").state == State::Running);
    sup.command("poll", "first").unwrap();
    wait_until("first", || {
        sup.console("poll", 0).0.iter().any(|l| l.text == "first")
    });
    let (_, seq) = sup.console("poll", 0);
    sup.command("poll", "second").unwrap();
    wait_until("second", || {
        sup.console("poll", seq)
            .0
            .iter()
            .any(|l| l.text == "second")
    });
    let (new, last) = sup.console("poll", seq);
    assert!(new.iter().all(|l| l.seq > seq));
    assert!(new.iter().all(|l| l.text != "first"));
    assert!(last > seq);
    let (none, same) = sup.console("poll", last);
    assert!(none.is_empty());
    assert_eq!(same, last);
    sup.kill("poll");
}

#[test]
fn an_exit_without_a_stop_is_a_crash() {
    let (_d, store, _) = setup("boom", true);
    let sup = Supervisor::default();
    sup.start_with(
        &store,
        "boom",
        sh(&store, "boom", "echo 'Exception in thread main'; exit 3"),
    )
    .unwrap();
    wait_until("crash", || sup.status("boom").state == State::Crashed);
    let s = sup.status("boom");
    assert_eq!(s.exit_code, Some(3));
    assert!(s.pid.is_none());
    assert!(!sup.is_running("boom"));
    // a crashed server can be started again
    assert!(sup.check_start(&store, "boom").is_ok());
}

#[test]
fn an_exit_before_done_is_a_crash_even_with_code_zero() {
    let (_d, store, _) = setup("early", true);
    let sup = Supervisor::default();
    sup.start_with(&store, "early", sh(&store, "early", "exit 0"))
        .unwrap();
    wait_until("crash", || sup.status("early").state == State::Crashed);
}

#[test]
fn kill_is_immediate() {
    let (_d, store, _) = setup("hard", true);
    let sup = Supervisor::default();
    sup.start_with(&store, "hard", sh(&store, "hard", &script_with("sleep 30")))
        .unwrap();
    wait_until("Done", || sup.status("hard").state == State::Running);
    let t = Instant::now();
    let s = sup.kill("hard");
    assert_eq!(s.state, State::Stopped);
    assert!(t.elapsed() < Duration::from_secs(5));
}

#[test]
fn a_stop_that_is_ignored_is_killed_after_the_grace() {
    let (_d, store, _) = setup("stubborn", true);
    let sup = Supervisor::default();
    // ignores stdin and TERM: only the kill ends it
    let script = script_with("trap '' TERM; while true; do sleep 1; done");
    sup.start_with(&store, "stubborn", sh(&store, "stubborn", &script))
        .unwrap();
    wait_until("Done", || sup.status("stubborn").state == State::Running);
    let t = Instant::now();
    let s = sup.stop("stubborn", Duration::from_secs(1));
    assert_eq!(s.state, State::Stopped);
    assert!(t.elapsed() >= Duration::from_secs(1));
    assert!(t.elapsed() < Duration::from_secs(10));
}

#[test]
fn a_typed_stop_counts_as_a_stop_and_stop_all_ends_everything() {
    let (_d, store, _) = setup("typed", true);
    let (_d2, store2, _) = setup("other", true);
    let sup = Supervisor::default();
    let script = script_with(ECHO_UNTIL_STOP);
    sup.start_with(&store, "typed", sh(&store, "typed", &script))
        .unwrap();
    sup.start_with(&store2, "other", sh(&store2, "other", &script))
        .unwrap();
    wait_until("both up", || {
        sup.status("typed").state == State::Running && sup.status("other").state == State::Running
    });
    sup.command("typed", "stop").unwrap();
    wait_until("typed stopped", || {
        sup.status("typed").state == State::Stopped
    });
    assert_eq!(
        sup.status("typed").exit_code,
        Some(0),
        "a stop typed in the console is not a crash"
    );

    sup.stop_all(Duration::from_secs(20));
    assert_eq!(sup.status("other").state, State::Stopped);
}

#[test]
fn commands_need_a_running_server() {
    let (_d, store, _) = setup("quiet", true);
    let sup = Supervisor::default();
    assert!(sup.command("quiet", "list").is_err());
    sup.start_with(
        &store,
        "quiet",
        sh(&store, "quiet", &script_with(ECHO_UNTIL_STOP)),
    )
    .unwrap();
    wait_until("Done", || sup.status("quiet").state == State::Running);
    sup.stop("quiet", Duration::from_secs(20));
    assert!(
        sup.command("quiet", "list").is_err(),
        "a stopped server takes no commands"
    );
}

#[test]
fn a_running_server_blocks_delete_and_settings_through_the_shared_supervisor() {
    let (_d, store, _) = setup("shared-busy", true);
    let sup = Supervisor::shared();
    let script = script_with(ECHO_UNTIL_STOP);
    sup.start_with(&store, "shared-busy", sh(&store, "shared-busy", &script))
        .unwrap();
    wait_until("Done", || sup.status("shared-busy").state == State::Running);
    assert!(vx_server::lifecycle::is_running("shared-busy"));
    let trash = vx_content::trash::Trash::new(
        std::sync::Arc::new(vx_core::paths::Paths::new(_d.path())),
        std::sync::Arc::new(vx_core::audit::AuditLog::new(_d.path().join("audit.log"))),
        || serde_json::json!({"keep_days": 7, "max_mb": 512}),
        None,
        |_| false,
    );
    let del = store.delete("shared-busy", false, &trash).unwrap_err();
    assert!(del.message.contains("Stop the server"), "{}", del.message);
    let upd = store
        .update(
            "shared-busy",
            &vx_server::store::Settings {
                motd: Some("hi".into()),
                ..Default::default()
            },
        )
        .unwrap_err();
    assert!(upd.message.contains("Stop the server"), "{}", upd.message);
    sup.stop("shared-busy", Duration::from_secs(20));
    assert!(!vx_server::lifecycle::is_running("shared-busy"));
    assert!(store.delete("shared-busy", false, &trash).is_ok());
}

#[test]
fn the_status_json_has_what_the_ui_reads() {
    let (_d, store, port) = setup("json", true);
    let sup = Supervisor::default();
    sup.start_with(
        &store,
        "json",
        sh(&store, "json", &script_with(ECHO_UNTIL_STOP)),
    )
    .unwrap();
    wait_until("Done", || sup.status("json").state == State::Running);
    let v = sup.status("json").to_json("json", port);
    assert_eq!(v["state"], "running");
    assert!(v["uptime"].as_i64().unwrap() >= 0);
    assert_eq!(v["port"], port);
    assert_eq!(v["players"], serde_json::json!([]));
    sup.kill("json");
    let v = sup.status("json").to_json("json", port);
    assert_eq!(v["state"], "stopped");
    assert!(v["uptime"].is_null());
}
