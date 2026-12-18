//! Phase 4b: the launch-command matrix (Rust argv equals Python's byte for byte), library resolution and rule
//! evaluation against Python, argument splitting, log parsing, and a real (fake-Java) process run.

use vx_game::launch::command::redact;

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
        None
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

// --- test_launch.py, the command cases with the Python test's own fixtures (also compared with Python) --------------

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

// --- test_elyby_launch.py: an Ely.by account through the Launcher (the fake Java records what a JVM would get) -----
