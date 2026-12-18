use super::*;
use std::sync::{mpsc, Arc};
use vx_core::events::EventBus;

fn err(code: &str, message: &str, details: Value) -> ApiError {
    ApiError {
        code: code.into(),
        message: message.into(),
        details,
    }
}

#[test]
fn labels_enabled_and_kinds() {
    let all = [
        (PlayState::Idle, "Play", true, "idle"),
        (PlayState::Launching, "Launching…", true, "launching"),
        (PlayState::Running, "Stop", true, "running"),
        (PlayState::Stopping, "Stopping…", false, "stopping"),
        (PlayState::Downloading, "Downloading…", false, "downloading"),
        (
            PlayState::Busy("Backing up…".into()),
            "Backing up…",
            false,
            "busy",
        ),
        (PlayState::Broken, "Repair needed", true, "broken"),
        (PlayState::Failed("x".into()), "Try again", true, "failed"),
    ];
    for (s, label, enabled, kind) in all {
        assert_eq!(play_label(&s), label);
        assert_eq!(play_enabled(&s), enabled, "{label}");
        assert_eq!(play_kind(&s), kind);
    }
}

#[test]
fn instance_state_precedence() {
    assert_eq!(
        state_from_instance("running", true, None, true),
        PlayState::Downloading
    );
    assert_eq!(
        state_from_instance("running", false, None, true),
        PlayState::Running
    );
    assert_eq!(
        state_from_instance("preparing", false, None, false),
        PlayState::Launching
    );
    assert_eq!(
        state_from_instance("stopping", false, None, false),
        PlayState::Stopping
    );
    assert_eq!(
        state_from_instance("stopped", false, None, true),
        PlayState::Broken
    );
    assert_eq!(
        state_from_instance("stopped", false, None, false),
        PlayState::Idle
    );
    assert_eq!(state_from_instance("", false, None, false), PlayState::Idle);
}

#[test]
fn busy_task_beats_the_other_states() {
    // A busy task holds the instance even while it runs or is set to broken.
    assert_eq!(
        state_from_instance("running", false, Some("Backing up world"), false),
        PlayState::Busy("Backing up…".into())
    );
    assert_eq!(
        state_from_instance("stopped", false, Some("Repairing files"), true),
        PlayState::Busy("Repairing…".into())
    );
    // A busy task that is still in the downloading flag, but not a download, shows its own label.
    assert_eq!(
        state_from_instance("stopped", true, Some("Installing modpack Sky"), false),
        PlayState::Busy("Installing pack…".into())
    );
    // A download task keeps the plain Downloading state.
    assert_eq!(
        state_from_instance("stopped", true, Some("Downloading Java 21"), false),
        PlayState::Downloading
    );
    // Blank names count as no task.
    assert_eq!(
        state_from_instance("stopped", false, Some("  "), false),
        PlayState::Idle
    );
}

#[test]
fn busy_labels_from_task_names() {
    assert_eq!(busy_label("Installing mods in Bridge test"), "Installing…");
    assert_eq!(busy_label("Installing modpack Sky"), "Installing pack…");
    assert_eq!(busy_label("Backing up world"), "Backing up…");
    assert_eq!(busy_label("Backup of Survival"), "Backing up…");
    assert_eq!(busy_label("Repair instance"), "Repairing…");
    assert_eq!(busy_label("Verifying game files"), "Repairing…");
    assert_eq!(busy_label("Updating VortexMC"), "Updating…");
    assert_eq!(busy_label("Downloading Forge"), "Downloading…");
    assert_eq!(busy_label("Something else"), "Working…");
}

#[test]
fn busy_state_is_not_clickable() {
    let busy = PlayState::Busy("Backing up…".into());
    assert!(!play_enabled(&busy));
    assert_eq!(click_action(&busy), ClickAction::None);
    assert_eq!(play_kind(&busy), "busy");
    assert_eq!(play_label(&busy), "Backing up…");
}

#[test]
fn game_events_drive_the_button() {
    let ev = |s: &str| json!({"instance_id": "i", "state": s});
    assert_eq!(
        on_game_event(&PlayState::Idle, &ev("preparing")),
        PlayState::Launching
    );
    assert_eq!(
        on_game_event(&PlayState::Launching, &ev("running")),
        PlayState::Running
    );
    assert_eq!(
        on_game_event(&PlayState::Stopping, &ev("stopped")),
        PlayState::Idle
    );
    assert_eq!(
        on_game_event(&PlayState::Running, &ev("bogus")),
        PlayState::Running
    );
    assert_eq!(
        on_game_event(&PlayState::Running, &ev("crashed")),
        PlayState::Failed(CRASH_DEFAULT.into())
    );
    let with_reason = json!({
        "state": "crashed",
        "reason": {"line": "Missing library foo", "kind": "crash"}
    });
    assert_eq!(
        on_game_event(&PlayState::Running, &with_reason),
        PlayState::Failed("Missing library foo".into())
    );
}

#[test]
fn click_maps_to_action() {
    assert_eq!(click_action(&PlayState::Idle), ClickAction::Launch);
    assert_eq!(click_action(&PlayState::Broken), ClickAction::Launch);
    assert_eq!(
        click_action(&PlayState::Failed("x".into())),
        ClickAction::Launch
    );
    assert_eq!(click_action(&PlayState::Launching), ClickAction::Stop);
    assert_eq!(click_action(&PlayState::Running), ClickAction::Stop);
    assert_eq!(click_action(&PlayState::Stopping), ClickAction::None);
    assert_eq!(click_action(&PlayState::Downloading), ClickAction::None);
}

#[test]
fn blocked_launch_keeps_findings_and_useful_fixes() {
    let e = err(
        "launch_blocked",
        "2 problems will probably stop the game from starting",
        json!({
            "total": 2,
            "type": "launch_blocked",
            "findings": [
                {
                    "id": "f1", "title": "Java is too old", "detail": "Needs 17",
                    "severity": "red",
                    "fixes": [
                        {"type": "find", "label": "Show details"},
                        {"type": "install_java", "label": "Install Java 17"},
                        {"type": "noop", "label": ""}
                    ]
                },
                {"id": "f2", "title": "Broken mod", "severity": "amber", "fixes": []}
            ]
        }),
    );
    match parse_launch_error(&e) {
        LaunchFail::Blocked {
            title,
            message,
            findings,
            total,
        } => {
            assert_eq!(title, "The game may not start");
            assert_eq!(
                message,
                "2 problems will probably stop the game from starting"
            );
            assert_eq!(total, 2);
            assert_eq!(findings.len(), 2);
            assert_eq!(findings[0].id, "f1");
            assert_eq!(findings[0].severity, "red");
            assert_eq!(
                findings[0].fixes,
                vec![FixButton {
                    index: 1,
                    label: "Install Java 17".into(),
                    kind: "install_java".into()
                }]
            );
            assert!(findings[1].fixes.is_empty());
        }
        other => panic!("expected Blocked, got {other:?}"),
    }
}

#[test]
fn confirm_required_uses_risks_and_its_own_title() {
    let e = err(
        "confirm_required",
        "Please confirm",
        json!({"risks": [{"id": "r1", "title": "Unsigned mod"}]}),
    );
    match parse_launch_error(&e) {
        LaunchFail::Blocked {
            title,
            findings,
            total,
            ..
        } => {
            assert_eq!(title, "This launch needs your OK");
            assert_eq!(findings[0].title, "Unsigned mod");
            assert_eq!(total, 1);
        }
        other => panic!("expected Blocked, got {other:?}"),
    }
}

#[test]
fn other_errors_are_plain_messages() {
    assert_eq!(
        parse_launch_error(&err("no_account", "Add an account first", json!({}))),
        LaunchFail::Message("Add an account first".into())
    );
}

#[test]
fn crash_line_only_for_crashed() {
    assert_eq!(crash_line(&json!({"state": "running"})), None);
    assert_eq!(crash_line(&json!({})), None);
    assert_eq!(
        crash_line(&json!({"state": "crashed"})),
        Some((CRASH_DEFAULT.into(), None))
    );
    assert_eq!(
        crash_line(&json!({"state": "crashed", "reason": {"line": "Out of memory", "fix": null}})),
        Some(("Out of memory".into(), None))
    );
    assert_eq!(
        crash_line(
            &json!({"state": "crashed", "reason": {"line": "Out of memory", "fix": {"label": "More RAM"}}})
        ),
        Some(("Out of memory".into(), Some(json!({"label": "More RAM"}))))
    );
}

#[test]
fn group_numbers() {
    assert_eq!(group(0), "0");
    assert_eq!(group(999), "999");
    assert_eq!(group(1234), "1,234");
    assert_eq!(group(1234567), "1,234,567");
    assert_eq!(group(-1500), "-1,500");
}

#[test]
fn plurals() {
    assert_eq!(plural("file", 1), "file");
    assert_eq!(plural("file", 2), "files");
    assert_eq!(plural("library", 2), "libraries");
    assert_eq!(plural("key", 2), "keys");
}

#[test]
fn summary_clean_and_empty() {
    assert_eq!(verify_summary(&Value::Null), "No file check has run yet.");
    assert_eq!(
        verify_summary(
            &json!({"ok": true, "files": {"checked": 1234, "damaged": [], "damaged_count": 0}, "mods": {"checked": 5, "modified_count": 0}})
        ),
        "All 1,234 game files are fine."
    );
    assert_eq!(
        verify_summary(&json!({"ok": true, "files": {"checked": 0}})),
        "All game files are fine."
    );
    assert_eq!(
        verify_summary(&json!({"ok": false, "files": {"checked": 10, "damaged_count": 0}})),
        "The file check found problems."
    );
}

#[test]
fn summary_damaged_with_breakdown() {
    let report = json!({
        "ok": false,
        "files": {
            "checked": 1000,
            "damaged_count": 3,
            "damaged": [
                {"name": "a.jar", "kind": "library", "reason": "hash"},
                {"name": "b.jar", "kind": "library", "reason": "hash"},
                {"name": "c.ogg", "kind": "asset", "reason": "missing"}
            ]
        },
        "mods": {"checked": 4, "modified_count": 0}
    });
    assert_eq!(
        verify_summary(&report),
        "3 files are damaged (2 libraries, 1 asset)."
    );
}

#[test]
fn summary_single_damaged_and_mods() {
    let report = json!({
        "ok": false,
        "files": {"checked": 10, "damaged": [{"name": "x", "kind": "asset"}]},
        "mods": {"checked": 2, "modified_count": 2}
    });
    assert_eq!(
        verify_summary(&report),
        "1 file is damaged (1 asset). 2 mods were modified."
    );
    assert_eq!(
        verify_summary(&json!({"files": {"checked": 10}, "mods": {"modified_count": 1}})),
        "1 mod was modified."
    );
}

#[test]
fn wrappers_send_the_backend_arguments() {
    let (tx, rx) = mpsc::channel::<(String, Vec<Value>)>();
    let tx = std::sync::Mutex::new(tx);
    let bridge = Bridge::new(
        Arc::new(move |name, args| {
            let _ = tx.lock().unwrap().send((name.to_owned(), args));
            json!({"ok": true, "data": null})
        }),
        Arc::new(EventBus::new()),
        vec![],
    );
    let (done_tx, done_rx) = mpsc::channel::<()>();
    let d = move || {
        let _ = done_tx.send(());
    };
    launch(&bridge, "inst", true, move |_| d());
    let (name, args) = rx.recv().unwrap();
    done_rx.recv().unwrap();
    assert_eq!(name, "launch_instance");
    assert_eq!(args, vec![json!("inst"), json!(true), Value::Null]);

    let (done_tx, done_rx) = mpsc::channel::<()>();
    apply_fix(&bridge, "inst", "f1", 2, move |_| {
        let _ = done_tx.send(());
    });
    let (name, args) = rx.recv().unwrap();
    done_rx.recv().unwrap();
    assert_eq!(name, "fix_health_issue");
    assert_eq!(args, vec![json!("inst"), json!("f1"), json!(2)]);

    let (done_tx, done_rx) = mpsc::channel::<()>();
    verify_report(&bridge, "inst", move |_| {
        let _ = done_tx.send(());
    });
    let (name, args) = rx.recv().unwrap();
    done_rx.recv().unwrap();
    assert_eq!(name, "get_verify_report");
    assert_eq!(args, vec![json!("inst")]);
}
