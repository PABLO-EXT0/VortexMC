use super::*;

fn ev(id: &str, state: &str) -> Value {
    json!({"instance_id": id, "state": state})
}

fn base(state: &str) -> Base {
    Base::new(state, false, None, false)
}

#[test]
fn downloading_wins_then_live_state_then_data() {
    let mut s = Store::default();
    let stopped = base("stopped");
    assert_eq!(s.play_state("a", &stopped), PlayState::Idle);
    assert_eq!(s.play_state("a", &base("running")), PlayState::Running);
    s.set("a", PlayState::Launching);
    assert_eq!(s.play_state("a", &stopped), PlayState::Launching);
    assert_eq!(
        s.play_state("a", &Base::new("stopped", true, None, false)),
        PlayState::Downloading
    );
    s.forget("a");
    assert_eq!(s.play_state("a", &stopped), PlayState::Idle);
    assert_eq!(
        s.play_state("a", &Base::new("stopped", false, None, true)),
        PlayState::Broken
    );
}

#[test]
fn busy_task_holds_the_button_until_the_data_clears_it() {
    let mut s = Store::default();
    s.set("a", PlayState::Launching);
    let busy = Base::new("stopped", false, Some("Backing up world"), false);
    assert_eq!(
        s.play_state("a", &busy),
        PlayState::Busy("Backing up…".into())
    );
    assert_eq!(s.play_state("a", &base("stopped")), PlayState::Launching);
}

#[test]
fn busy_seen_is_set_by_busy_rows_and_taken_once() {
    let mut s = Store::default();
    s.note(&base("stopped"));
    assert!(!s.take_busy_seen());
    s.note(&Base::new("stopped", false, Some("Repairing files"), false));
    assert!(s.take_busy_seen());
    assert!(!s.take_busy_seen());
    s.remember("a", Base::new("stopped", true, None, false));
    assert!(s.take_busy_seen());
}

#[test]
fn game_events_walk_launch_to_stop() {
    let mut s = Store::default();
    let stopped = base("stopped");
    assert_eq!(s.apply_game(&ev("a", "preparing")), Some("a".into()));
    assert_eq!(s.play_state("a", &stopped), PlayState::Launching);
    s.apply_game(&ev("a", "running"));
    assert_eq!(s.play_state("a", &stopped), PlayState::Running);
    s.apply_game(&ev("a", "stopped"));
    assert_eq!(s.play_state("a", &stopped), PlayState::Idle);
}

#[test]
fn the_stopwatch_runs_only_while_launching() {
    let mut s = Store::default();
    let text = |s: &Store, kind: &str, secs: u64| {
        let now = Instant::now() + Duration::from_secs(secs);
        s.clocked("a", kind, "Launching…".into(), now)
    };
    s.set("a", PlayState::Launching);
    let start = s.launch_starts["a"];
    s.apply_game(&ev("a", "preparing"));
    assert_eq!(s.launch_starts["a"], start, "the clock does not restart");
    assert_eq!(text(&s, "launching", 7), "Launching… 0:07");
    assert_eq!(text(&s, "launching", 75), "Launching… 1:15");
    assert_eq!(text(&s, "busy", 7), "Launching…");
    for end in ["running", "stopped", "crashed"] {
        s.set("a", PlayState::Launching);
        s.apply_game(&ev("a", end));
        assert!(s.launch_starts.is_empty(), "{end}");
    }
    s.set("a", PlayState::Launching);
    s.forget("a"); // the launch failed
    assert_eq!(text(&s, "launching", 7), "Launching…");
}

#[test]
fn events_without_an_instance_are_ignored() {
    let mut s = Store::default();
    assert_eq!(s.apply_game(&json!({"state": "running"})), None);
    assert_eq!(s.apply_game(&ev("", "running")), None);
    s.apply_game(&ev("a", "bogus"));
    assert!(s.states.is_empty());
}

#[test]
fn crash_line_is_kept_until_the_next_event() {
    let mut s = Store::default();
    s.remember("a", base("stopped"));
    let crash = json!({
        "instance_id": "a",
        "state": "crashed",
        "reason": {"line": "Out of memory", "fix": {"label": "More RAM"}}
    });
    s.apply_game(&crash);
    let view = s.view("a");
    assert_eq!(view.kind, "failed");
    assert_eq!(view.label, "Try again");
    assert_eq!(
        view.crash,
        Some(Crash {
            line: "Out of memory".into(),
            has_fix: true
        })
    );
    s.apply_game(&ev("a", "preparing"));
    assert_eq!(s.view("a").crash, None);
}

#[test]
fn crash_without_reason_uses_the_default_line_and_no_fix() {
    let mut s = Store::default();
    s.apply_game(&ev("a", "crashed"));
    assert_eq!(
        s.view("a").crash,
        Some(Crash {
            line: "The game stopped with an error.".into(),
            has_fix: false
        })
    );
    s.clear_crash("a");
    assert_eq!(s.view("a").crash, None);
}

#[test]
fn view_uses_remembered_base() {
    let mut s = Store::default();
    assert_eq!(s.view("x").label, "Play");
    s.remember("x", base("running"));
    assert_eq!(s.view("x").label, "Stop");
    assert_eq!(s.view("x").kind, "running");
}

#[test]
fn message_of_falls_back() {
    assert_eq!(
        message_of(&json!({"message": "Done"}), "Fix applied."),
        "Done"
    );
    assert_eq!(
        message_of(&json!({"message": ""}), "Fix applied."),
        "Fix applied."
    );
    assert_eq!(message_of(&Value::Null, "Fix applied."), "Fix applied.");
}

#[test]
fn launch_args_and_store_handle_optional_server_address() {
    let args = |confirmed, addr| launch_args("northstar", confirmed, addr);
    assert_eq!(
        args(false, None),
        [json!("northstar"), json!(false), Value::Null]
    );
    assert_eq!(
        args(false, Some("   ")),
        [json!("northstar"), json!(false), Value::Null]
    );
    assert_eq!(
        args(true, Some(" play.example.net:25565 ")),
        [
            json!("northstar"),
            json!(true),
            Value::Null,
            json!("play.example.net:25565")
        ]
    );

    let mut s = Store::default();
    s.set_server_address("northstar", Some(" play.example.net "));
    assert_eq!(
        s.server_address("northstar").as_deref(),
        Some("play.example.net")
    );
    s.set_server_address("northstar", None);
    assert_eq!(s.server_address("northstar"), None);
}
