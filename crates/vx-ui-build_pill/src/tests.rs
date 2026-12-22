//! Unit tests for the build pill's tracker.

use super::*;
use serde_json::json;

const INSTANCE: &str = "horizon-7f3a21";

/// A task event as `Task::to_value` sends it, started at 1000 s.
fn event(name: &str, id: &str, state: &str, progress: Option<f64>, message: &str) -> Value {
    json!({
        "id": id, "name": name, "state": state, "progress": progress, "message": message,
        "step": null, "error": null, "started": 1000.0, "public": null
    })
}

fn mod_event(id: &str, state: &str, progress: Option<f64>, message: &str) -> Value {
    event(MOD_TASK, id, state, progress, message)
}

fn with_instance(mut ev: Value, name: &str) -> Value {
    ev["public"] = json!({"instance_id": INSTANCE, "instance_name": name});
    ev
}

fn shown(change: Change) -> Shown {
    match change {
        Change::Show(s) => s,
        other => panic!("expected a shown pill, got {other:?}"),
    }
}

#[test]
fn running_build_shows_the_instance_and_its_progress() {
    let mut t = Tracker::default();
    let ev = with_instance(
        mod_event(
            "b1",
            "running",
            Some(0.38),
            "Compiling horizon-render (205 of 540)",
        ),
        "Northstar",
    );
    let s = shown(t.task(&ev, 1030.0));
    assert_eq!(s.state(), "running");
    assert_eq!(s.title, "Building Northstar");
    assert_eq!(s.detail, "Compiling horizon-render (205 of 540)");
    assert_eq!(s.instance_id, INSTANCE);
    assert!((s.progress - 0.38).abs() < 1e-4);
    assert!(!s.playable && !s.expires);
}

#[test]
fn build_without_a_name_uses_the_fallback_title() {
    let mut t = Tracker::default();
    let s = shown(t.task(&mod_event("b1", "running", None, ""), 1000.0));
    assert_eq!(s.title, "Building your game");
    assert_eq!(s.detail, "");
    assert_eq!(s.progress, -1.0);
}

#[test]
fn elapsed_time_joins_the_detail_after_a_minute() {
    let mut t = Tracker::default();
    let ev = mod_event("b1", "running", Some(0.2), "Compiling serde (120 of 540)");
    let early = shown(t.task(&ev, 1059.0));
    assert_eq!(early.detail, "Compiling serde (120 of 540)");
    let later = shown(t.task(&ev, 1360.0));
    assert_eq!(later.detail, "Compiling serde (120 of 540), 6 min");
}

#[test]
fn progress_never_goes_back_until_it_is_unknown() {
    let mut t = Tracker::default();
    let p = |t: &mut Tracker, v: Option<f64>| {
        shown(t.task(&mod_event("b1", "running", v, ""), 1000.0)).progress
    };
    assert!((p(&mut t, Some(0.5)) - 0.5).abs() < 1e-4);
    assert!((p(&mut t, Some(0.3)) - 0.5).abs() < 1e-4);
    assert_eq!(p(&mut t, None), -1.0);
    assert!((p(&mut t, Some(0.2)) - 0.2).abs() < 1e-4);
    assert!((p(&mut t, Some(7.0)) - 1.0).abs() < 1e-4);
}

#[test]
fn sub_steps_update_the_same_build() {
    let mut t = Tracker::default();
    let mut step = mod_event("b1", "running", Some(0.1), "Linking");
    step["step"] = json!("link");
    let s = shown(t.task(&step, 1000.0));
    assert_eq!(s.detail, "Linking");
}

#[test]
fn finished_build_is_playable() {
    let mut t = Tracker::default();
    t.task(&mod_event("b1", "running", Some(0.9), ""), 1000.0);
    let s = shown(t.task(
        &with_instance(mod_event("b1", "done", None, ""), "Northstar"),
        1100.0,
    ));
    assert_eq!(s.state(), "done");
    assert_eq!(s.title, "Northstar is ready");
    assert_eq!(s.detail, "The build is finished. You can play now.");
    assert!(s.playable);
    assert!(!s.expires);
}

#[test]
fn horizon_task_is_done_without_play_and_expires() {
    let mut t = Tracker::default();
    t.task(
        &event("Preparing Horizon", "h1", "running", None, ""),
        1000.0,
    );
    let s = shown(t.task(&event("Preparing Horizon", "h1", "done", None, ""), 1100.0));
    assert_eq!(s.title, "Horizon is ready");
    assert_eq!(s.detail, "");
    assert!(!s.playable);
    assert!(s.expires);
}

#[test]
fn errors_show_the_task_error() {
    let mut t = Tracker::default();
    t.task(
        &with_instance(mod_event("b1", "running", None, ""), "Northstar"),
        1000.0,
    );
    let mut ev = with_instance(mod_event("b1", "error", None, ""), "Northstar");
    ev["error"] = json!("Out of disk space");
    let s = shown(t.task(&ev, 1100.0));
    assert_eq!(s.state(), "error");
    assert_eq!(s.title, "Northstar did not build");
    assert_eq!(s.detail, "Out of disk space");
    assert!(!s.playable && !s.expires);

    let mut h = Tracker::default();
    h.task(
        &event("Updating Horizon", "h1", "running", None, ""),
        1000.0,
    );
    let mut ev = event("Updating Horizon", "h1", "error", None, "");
    ev["error"] = json!({"message": "Network down"});
    let s = shown(h.task(&ev, 1100.0));
    assert_eq!(s.title, "Horizon was not prepared");
    assert_eq!(s.detail, "Network down");
}

#[test]
fn cancelled_hides_only_the_shown_task() {
    let mut t = Tracker::default();
    t.task(&mod_event("b1", "running", None, ""), 1000.0);
    assert_eq!(
        t.task(&mod_event("other", "cancelled", None, ""), 1000.0),
        Change::Keep
    );
    assert_eq!(
        t.task(&mod_event("b1", "cancelled", None, ""), 1000.0),
        Change::Hide
    );
    assert_eq!(
        t.task(&mod_event("b1", "done", None, ""), 1000.0),
        Change::Keep
    );
}

#[test]
fn an_ended_task_that_is_not_shown_changes_nothing() {
    let mut t = Tracker::default();
    t.task(&mod_event("b1", "running", None, ""), 1000.0);
    assert_eq!(
        t.task(&mod_event("b2", "done", None, ""), 1000.0),
        Change::Keep
    );
    let s = shown(t.task(&mod_event("b1", "running", Some(0.4), ""), 1000.0));
    assert_eq!(s.task, "b1");
}

#[test]
fn running_task_replaces_a_finished_one_and_the_mod_build_wins() {
    let mut t = Tracker::default();
    let s = shown(t.task(
        &event("Installing Horizon", "h1", "running", None, ""),
        1000.0,
    ));
    assert_eq!(s.title, "Installing Horizon");
    let s = shown(t.task(&mod_event("b1", "running", None, ""), 1000.0));
    assert_eq!(s.task, "b1");
    assert_eq!(
        t.task(
            &event("Preparing Horizon", "h2", "running", None, ""),
            1000.0
        ),
        Change::Keep
    );
    t.task(&mod_event("b1", "done", None, ""), 1000.0);
    let s = shown(t.task(
        &event("Preparing Horizon", "h3", "running", None, ""),
        1000.0,
    ));
    assert_eq!(s.task, "h3");
    assert_eq!(s.title, "Preparing Horizon");
}

#[test]
fn instance_arrives_with_the_last_event() {
    let mut t = Tracker::default();
    let s = shown(t.task(&mod_event("b1", "running", None, ""), 1000.0));
    assert_eq!(s.title, "Building your game");
    let s = shown(t.task(
        &with_instance(mod_event("b1", "done", None, ""), "Northstar"),
        1100.0,
    ));
    assert_eq!(s.title, "Northstar is ready");
    assert!(s.playable);
}

#[test]
fn dismiss_only_removes_the_same_finished_task() {
    let mut t = Tracker::default();
    t.task(&event("Preparing Horizon", "h1", "done", None, ""), 1000.0);
    assert_eq!(t.dismiss("h1"), Change::Keep);
    t.task(
        &event("Preparing Horizon", "h1", "running", None, ""),
        1000.0,
    );
    t.task(&event("Preparing Horizon", "h1", "done", None, ""), 1000.0);
    assert_eq!(t.dismiss("other"), Change::Keep);
    assert_eq!(t.dismiss("h1"), Change::Hide);
    assert_eq!(
        shown(t.task(&mod_event("b1", "running", None, ""), 1000.0)).task,
        "b1"
    );
}

#[test]
fn game_start_hides_the_finished_build_of_that_instance() {
    let mut t = Tracker::default();
    t.task(&mod_event("b1", "running", None, ""), 1000.0);
    t.task(
        &with_instance(mod_event("b1", "done", None, ""), "Northstar"),
        1000.0,
    );
    let other = json!({"instance_id": "other", "state": "preparing"});
    assert_eq!(t.game(&other), Change::Keep);
    let stopped = json!({"instance_id": INSTANCE, "state": "stopped"});
    assert_eq!(t.game(&stopped), Change::Keep);
    let preparing = json!({"instance_id": INSTANCE, "state": "preparing"});
    assert_eq!(t.game(&preparing), Change::Hide);
    assert_eq!(t.game(&preparing), Change::Keep);
}

#[test]
fn list_tasks_shows_a_build_already_running() {
    let mut t = Tracker::default();
    let list = json!([
        event("Preparing Horizon", "h0", "done", None, ""),
        mod_event("b1", "running", Some(0.3), "Compiling")
    ]);
    let s = shown(t.seed(&list, 1000.0));
    assert_eq!(s.task, "b1");
    assert_eq!(
        t.seed(
            &json!([event("Preparing Horizon", "h0", "done", None, "")]),
            1000.0
        ),
        Change::Keep
    );
    assert_eq!(t.seed(&Value::Null, 1000.0), Change::Keep);
}

#[test]
fn other_tasks_and_bad_events_are_ignored() {
    let mut t = Tracker::default();
    assert_eq!(
        t.task(
            &event("Downloading Fabric", "d1", "running", None, ""),
            1000.0
        ),
        Change::Keep
    );
    assert_eq!(t.task(&Value::Null, 1000.0), Change::Keep);
    assert_eq!(
        t.task(&mod_event("b1", "weird", None, ""), 1000.0),
        Change::Keep
    );
}

fn switch_event(id: &str, state: &str, error: Option<&str>) -> Value {
    let mut ev = with_instance(event(SWITCH_TASK, id, state, None, ""), "Northstar");
    ev["public"]["build_title"] = json!("Nightly 2026-12-15");
    if let Some(e) = error {
        ev["error"] = json!(e);
    }
    ev
}

#[test]
fn switching_a_build_names_the_instance_and_never_plays() {
    let mut t = Tracker::default();
    let s = shown(t.task(&switch_event("s1", "running", None), 1000.0));
    assert_eq!(s.title, "Switching Northstar to another build");
    assert_eq!(s.state(), "running");
    assert!(!s.playable && !s.expires);

    let s = shown(t.task(&switch_event("s1", "done", None), 1100.0));
    assert_eq!(s.title, "Northstar switched builds");
    assert_eq!(s.detail, "It now uses Nightly 2026-12-15.");
    assert!(!s.playable);
    assert!(s.expires);
}

#[test]
fn a_failed_switch_says_so_with_its_error() {
    let mut t = Tracker::default();
    t.task(&switch_event("s1", "running", None), 1000.0);
    let s = shown(t.task(&switch_event("s1", "error", Some("Disk full")), 1100.0));
    assert_eq!(s.state(), "error");
    assert_eq!(s.title, "Northstar did not switch builds");
    assert_eq!(s.detail, "Disk full");
    assert!(!s.playable);
    assert!(!s.expires);
}

#[test]
fn a_switch_without_a_name_or_build_uses_the_fallbacks() {
    let mut t = Tracker::default();
    let ev = event(SWITCH_TASK, "s1", "running", None, "");
    let s = shown(t.task(&ev, 1000.0));
    assert_eq!(s.title, "Switching to another build");
    let s = shown(t.task(&event(SWITCH_TASK, "s1", "done", None, ""), 1100.0));
    assert_eq!(s.title, "Build switched");
    assert_eq!(s.detail, "");
    let s = shown(t.task(&event(SWITCH_TASK, "s2", "running", None, ""), 1100.0));
    assert_eq!(s.task, "s2");
    let s = shown(t.task(&event(SWITCH_TASK, "s2", "error", None, ""), 1100.0));
    assert_eq!(s.title, "The build was not switched");
}

#[test]
fn a_switch_is_a_horizon_task_for_the_pill() {
    assert_eq!(kind_of(SWITCH_TASK), Some(Kind::Horizon));
}

#[test]
fn kinds_follow_the_task_names() {
    assert_eq!(kind_of(MOD_TASK), Some(Kind::Mod));
    assert_eq!(kind_of("Updating Horizon"), Some(Kind::Horizon));
    assert_eq!(kind_of("Installing Horizon mods"), None);
}
