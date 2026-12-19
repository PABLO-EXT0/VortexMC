//! The Play button's flow, shared by Home, Instances and the Instance page.
//! - [`play`] starts a launch and shows "Launching…" at once. A health problem that blocks the launch opens the
//!   one "may not start" dialog at window level; its "Fix it" buttons and "Launch anyway" come back through
//!   [`attach`]'s callbacks.
//! - [`stop`] stops the game.
//! - [`attach`] subscribes once to the `"game"` event and keeps a per-instance state and crash line.
//! - [`refresh_all`] re-draws every page's Play button from that state.
//! - When a task ends (done, error or cancelled) after a page showed a busy instance, [`attach`] reloads the pages
//!   so the Play button comes back. The store is thread-local
//!   on the UI thread; bridge callbacks hop there with `upgrade_in_event_loop`.

use super::model;
use serde_json::{json, Value};
use slint::{ComponentHandle, Weak};
use std::cell::RefCell;
use std::collections::HashMap;
use vx_ui_bridge::{ApiError, Bridge};
use vx_ui_core::play::{self, LaunchFail, PlayState};
use vx_ui_core::upgrade_in_event_loop;
use vx_ui_slint::{AppWindow, BlockedFinding as DialogFinding, BlockedFix};

/// A page's notice callback. It runs on the UI thread with the window and the text to show.
pub type Notice = fn(&AppWindow, String);

/// What the instance data says, the fallback when no game event has arrived yet.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Base {
    pub state: String,
    pub downloading: bool,
    /// The name of the task holding the instance, if any (the backend's `busy_task`).
    pub busy_task: Option<String>,
    pub broken: bool,
}

impl Base {
    pub fn new(state: &str, downloading: bool, busy_task: Option<&str>, broken: bool) -> Self {
        Self {
            state: state.to_owned(),
            downloading,
            busy_task: busy_task
                .map(str::trim)
                .filter(|t| !t.is_empty())
                .map(str::to_owned),
            broken,
        }
    }

    /// Whether the data says a task holds the instance.
    fn is_busy(&self) -> bool {
        self.downloading || self.busy_task.is_some()
    }
}

/// The plain-language reason after a crash, and whether the game has a fix for it.
#[derive(Clone, Debug, PartialEq)]
pub struct Crash {
    pub line: String,
    pub has_fix: bool,
}

/// The Play button's text and kind, plus the crash line for the Instance page.
#[derive(Clone, Debug, PartialEq)]
pub struct PlayView {
    pub kind: String,
    pub label: String,
    pub crash: Option<Crash>,
}

/// Live state per instance. Pure logic, so it can be tested without Slint.
#[derive(Default)]
pub struct Store {
    /// Set by a click or a game event. Missing means the instance's data decides.
    states: HashMap<String, PlayState>,
    /// The last data a page showed for each instance.
    bases: HashMap<String, Base>,
    /// Set while the last game event for an instance was "crashed" with a reason.
    crashes: HashMap<String, Crash>,
    /// Set when a page showed an instance held by a task. The next task end then reloads the pages.
    busy_seen: bool,
}

const GAME_STATES: [&str; 4] = ["preparing", "running", "stopped", "crashed"];

impl Store {
    /// The Play state for an instance. A task holding it always wins; then a live state; then the data.
    pub fn play_state(&self, id: &str, base: &Base) -> PlayState {
        let from_data = play::state_from_instance(
            &base.state,
            base.downloading,
            base.busy_task.as_deref(),
            base.broken,
        );
        if matches!(from_data, PlayState::Downloading | PlayState::Busy(_)) {
            return from_data;
        }
        self.states.get(id).cloned().unwrap_or(from_data)
    }

    pub fn set(&mut self, id: &str, state: PlayState) {
        self.states.insert(id.to_owned(), state);
    }

    /// Drop the live state so the instance's data decides again.
    pub fn forget(&mut self, id: &str) {
        self.states.remove(id);
    }

    pub fn remember(&mut self, id: &str, base: Base) {
        self.note(&base);
        self.bases.insert(id.to_owned(), base);
    }

    /// Notes that a page showed a busy instance, so the next task end reloads the pages.
    fn note(&mut self, base: &Base) {
        if base.is_busy() {
            self.busy_seen = true;
        }
    }

    /// Returns whether a busy instance was shown since the last call, and clears the mark.
    fn take_busy_seen(&mut self) -> bool {
        std::mem::take(&mut self.busy_seen)
    }

    pub fn clear_crash(&mut self, id: &str) {
        self.crashes.remove(id);
    }

    /// Apply one `"game"` event. Returns the instance id when the event names one.
    pub fn apply_game(&mut self, ev: &Value) -> Option<String> {
        let id = ev
            .get("instance_id")
            .and_then(Value::as_str)
            .filter(|s| !s.is_empty())?
            .to_owned();
        let state = ev.get("state").and_then(Value::as_str).unwrap_or("");
        if GAME_STATES.contains(&state) {
            // Known states give a fixed result, so the previous value does not matter.
            self.states
                .insert(id.clone(), play::on_game_event(&PlayState::Idle, ev));
        }
        match play::crash_line(ev) {
            Some((line, fix)) => {
                self.crashes.insert(
                    id.clone(),
                    Crash {
                        line,
                        has_fix: fix.is_some(),
                    },
                );
            }
            None => {
                self.crashes.remove(&id);
            }
        }
        Some(id)
    }

    fn view(&self, id: &str) -> PlayView {
        let base = self.bases.get(id).cloned().unwrap_or_default();
        let state = self.play_state(id, &base);
        PlayView {
            kind: play::play_kind(&state).to_owned(),
            label: play::play_label(&state).to_owned(),
            crash: self.crashes.get(id).cloned(),
        }
    }
}

thread_local! {
    static STORE: RefCell<Store> = RefCell::new(Store::default());
}

fn with<R>(f: impl FnOnce(&mut Store) -> R) -> R {
    STORE.with(|s| f(&mut s.borrow_mut()))
}

fn read<R>(f: impl FnOnce(&Store) -> R) -> R {
    STORE.with(|s| f(&s.borrow()))
}

/// The button's kind and label for an instance with the data a page holds. The data is kept, so a redraw
/// can use [`cached_fields`] without the page's rows.
pub fn play_fields(id: &str, base: &Base) -> (String, String) {
    with(|s| {
        s.remember(id, base.clone());
        let state = s.play_state(id, base);
        (
            play::play_kind(&state).to_owned(),
            play::play_label(&state).to_owned(),
        )
    })
}

/// The button's kind and label from the data last given to [`play_fields`] for this instance.
pub fn cached_fields(id: &str) -> (String, String) {
    read(|s| {
        let base = s.bases.get(id).cloned().unwrap_or_default();
        let state = s.play_state(id, &base);
        (
            play::play_kind(&state).to_owned(),
            play::play_label(&state).to_owned(),
        )
    })
}

/// The line for the last crash of an instance, if its last game event was a crash.
pub fn crash_line_for(id: &str) -> Option<String> {
    read(|s| s.crashes.get(id).map(|c| c.line.clone()))
}

/// Remember the data a page just showed, for the Instance page's refreshes.
pub fn remember(id: &str, base: Base) {
    with(|s| s.remember(id, base));
}

/// What the Instance page shows for an instance it has remembered.
pub fn remembered_view(id: &str) -> PlayView {
    read(|s| s.view(id))
}

/// A task ended. If a page was showing a busy instance, reload the pages so their Play buttons update.
fn on_task_end(ui: &AppWindow, bridge: &Bridge) {
    if !with(|s| s.take_busy_seen()) {
        return;
    }
    super::home::reload(ui, bridge);
    super::instances::reload(ui, bridge);
    super::instance::refresh_busy(ui, bridge);
}

/// Re-draw every page's Play buttons from the store. Call after any change to it.
pub fn refresh_all(ui: &AppWindow) {
    super::home::refresh_play(ui);
    super::instances::refresh_play(ui);
    super::instance::refresh_play(ui);
}

/// Play was clicked: show "Launching…" and start the launch.
pub fn play(ui: &AppWindow, bridge: &Bridge, id: &str, notice: Notice) {
    with(|s| {
        s.set(id, PlayState::Launching);
        s.clear_crash(id);
    });
    refresh_all(ui);
    attempt(ui.as_weak(), bridge.clone(), id.to_owned(), false, notice);
}

/// Stop was clicked. A failure gives the page its notice and hands the button back to the data.
pub fn stop(ui: &AppWindow, bridge: &Bridge, id: &str, notice: Notice) {
    with(|s| s.set(id, PlayState::Stopping));
    refresh_all(ui);
    let (w, id) = (ui.as_weak(), id.to_owned());
    play::stop(bridge, &id.clone(), move |result| {
        if let Err(e) = result {
            upgrade_in_event_loop(w, move |ui| {
                with(|s| s.forget(&id));
                refresh_all(&ui);
                notice(&ui, e.message);
            });
        }
    });
}

/// "Fix it" for the crash line. The result message goes to `notice`; the line is cleared.
pub fn fix_crash(ui: &AppWindow, bridge: &Bridge, id: &str, notice: Notice) {
    let (w, id) = (ui.as_weak(), id.to_owned());
    bridge.spawn("apply_crash_fix", vec![json!(id)], move |result| {
        upgrade_in_event_loop(w, move |ui| {
            let message = match result {
                Ok(v) => {
                    with(|s| s.clear_crash(&id));
                    message_of(&v, "Fix applied.")
                }
                Err(e) => e.message,
            };
            refresh_all(&ui);
            notice(&ui, message);
        });
    });
}

/// One launch request. Runs the result on the UI thread.
fn attempt(ui: Weak<AppWindow>, bridge: Bridge, id: String, confirmed: bool, notice: Notice) {
    play::launch(&bridge, &id.clone(), confirmed, move |result| {
        upgrade_in_event_loop(ui, move |ui| on_launch_result(&ui, id, result, notice));
    });
}

fn on_launch_result(ui: &AppWindow, id: String, result: Result<Value, ApiError>, notice: Notice) {
    match result {
        // The "game" events take it from here: preparing, then running.
        Ok(_) => close_dialog(ui),
        Err(e) => match play::parse_launch_error(&e) {
            LaunchFail::Blocked {
                title,
                message,
                findings,
                ..
            } => {
                with(|s| s.forget(&id));
                open_dialog(ui, &id, &title, &message, &findings);
            }
            LaunchFail::Message(text) => {
                with(|s| s.forget(&id));
                notice(ui, text);
            }
        },
    }
    refresh_all(ui);
}

fn message_of(v: &Value, fallback: &str) -> String {
    v.get("message")
        .and_then(Value::as_str)
        .filter(|s| !s.is_empty())
        .unwrap_or(fallback)
        .to_owned()
}

fn finding_rows(findings: &[play::BlockedFinding]) -> slint::ModelRc<DialogFinding> {
    model(
        findings
            .iter()
            .map(|f| DialogFinding {
                id: f.id.clone().into(),
                title: f.title.clone().into(),
                detail: f.detail.clone().into(),
                severity: f.severity.clone().into(),
                fixes: model(
                    f.fixes
                        .iter()
                        .map(|x| BlockedFix {
                            index: x.index,
                            label: x.label.clone().into(),
                        })
                        .collect(),
                ),
            })
            .collect(),
    )
}

fn open_dialog(
    ui: &AppWindow,
    id: &str,
    title: &str,
    message: &str,
    findings: &[play::BlockedFinding],
) {
    ui.set_play_blocked_instance(id.into());
    ui.set_play_blocked_title(title.into());
    ui.set_play_blocked_message(message.into());
    ui.set_play_blocked_findings(finding_rows(findings));
    ui.set_play_blocked_busy(false);
    ui.set_play_blocked_shown(true);
}

fn close_dialog(ui: &AppWindow) {
    ui.set_play_blocked_shown(false);
    ui.set_play_blocked_busy(false);
    ui.set_play_blocked_status("".into());
}

/// Errors in the dialog stay in its status line, so the person can read them and try again.
fn dialog_notice(ui: &AppWindow, message: String) {
    ui.set_play_blocked_status(message.into());
    ui.set_play_blocked_busy(false);
}

fn on_fix(ui: &AppWindow, bridge: &Bridge, finding: &str, index: i32) {
    let id = ui.get_play_blocked_instance().to_string();
    ui.set_play_blocked_busy(true);
    ui.set_play_blocked_status("Fixing…".into());
    let (w, b) = (ui.as_weak(), bridge.clone());
    let fixed_id = id.clone();
    play::apply_fix(bridge, &id, finding, index, move |result| {
        upgrade_in_event_loop(w, move |ui| match result {
            Ok(v) => {
                ui.set_play_blocked_status(message_of(&v, "Fix applied.").into());
                // Try the launch again without confirming: the dialog refreshes if it is still blocked.
                with(|s| s.set(&fixed_id, PlayState::Launching));
                refresh_all(&ui);
                attempt(ui.as_weak(), b, fixed_id, false, dialog_notice);
            }
            Err(e) => dialog_notice(&ui, e.message),
        });
    });
}

fn on_launch_anyway(ui: &AppWindow, bridge: &Bridge) {
    let id = ui.get_play_blocked_instance().to_string();
    ui.set_play_blocked_busy(true);
    ui.set_play_blocked_status("".into());
    with(|s| s.set(&id, PlayState::Launching));
    refresh_all(ui);
    attempt(ui.as_weak(), bridge.clone(), id, true, dialog_notice);
}

fn on_close(ui: &AppWindow) {
    let id = ui.get_play_blocked_instance().to_string();
    with(|s| s.forget(&id));
    close_dialog(ui);
    refresh_all(ui);
}

fn on_game(ui: &AppWindow, ev: &Value) {
    if with(|s| s.apply_game(ev)).is_some() {
        refresh_all(ui);
    }
}

/// Wires the dialog's three callbacks and the one `"game"` subscription. Call once at startup.
pub fn attach(ui: &AppWindow, bridge: &Bridge) {
    let (w, b) = (ui.as_weak(), bridge.clone());
    ui.on_play_blocked_fix(move |finding, index| {
        if let Some(ui) = w.upgrade() {
            on_fix(&ui, &b, finding.as_str(), index);
        }
    });
    let (w, b) = (ui.as_weak(), bridge.clone());
    ui.on_play_blocked_launch_anyway(move || {
        if let Some(ui) = w.upgrade() {
            on_launch_anyway(&ui, &b);
        }
    });
    let w = ui.as_weak();
    ui.on_play_blocked_close(move || {
        if let Some(ui) = w.upgrade() {
            on_close(&ui);
        }
    });
    // Dropping the subscription keeps it running (see `Subscription`), so it is not stored.
    let w = ui.as_weak();
    let _ = play::subscribe_game(bridge, move |ev| {
        let ev = ev.clone();
        upgrade_in_event_loop(w.clone(), move |ui| on_game(&ui, &ev));
    });
    let (w, b) = (ui.as_weak(), bridge.clone());
    let _ = bridge.on("task", move |ev| {
        if !matches!(
            ev.get("state").and_then(Value::as_str),
            Some("done" | "error" | "cancelled")
        ) {
            return;
        }
        let (w, b) = (w.clone(), b.clone());
        upgrade_in_event_loop(w, move |ui| on_task_end(&ui, &b));
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ev(id: &str, state: &str) -> Value {
        json!({"instance_id": id, "state": state})
    }

    #[test]
    fn downloading_wins_then_live_state_then_data() {
        let mut s = Store::default();
        let stopped = Base::new("stopped", false, None, false);
        assert_eq!(s.play_state("a", &stopped), PlayState::Idle);
        assert_eq!(
            s.play_state("a", &Base::new("running", false, None, false)),
            PlayState::Running
        );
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
        // A live launch state does not override a task that holds the instance.
        s.set("a", PlayState::Launching);
        let busy = Base::new("stopped", false, Some("Backing up world"), false);
        assert_eq!(
            s.play_state("a", &busy),
            PlayState::Busy("Backing up…".into())
        );
        // Once the data no longer names a task, the live state shows again.
        let free = Base::new("stopped", false, None, false);
        assert_eq!(s.play_state("a", &free), PlayState::Launching);
    }

    #[test]
    fn busy_seen_is_set_by_busy_rows_and_taken_once() {
        let mut s = Store::default();
        s.note(&Base::new("stopped", false, None, false));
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
        let base = Base::new("stopped", false, None, false);
        assert_eq!(s.apply_game(&ev("a", "preparing")), Some("a".into()));
        assert_eq!(s.play_state("a", &base), PlayState::Launching);
        s.apply_game(&ev("a", "running"));
        assert_eq!(s.play_state("a", &base), PlayState::Running);
        s.apply_game(&ev("a", "stopped"));
        assert_eq!(s.play_state("a", &base), PlayState::Idle);
    }

    #[test]
    fn events_without_an_instance_are_ignored() {
        let mut s = Store::default();
        assert_eq!(s.apply_game(&json!({"state": "running"})), None);
        assert_eq!(s.apply_game(&ev("", "running")), None);
        // An unknown state keeps the data's answer.
        s.apply_game(&ev("a", "bogus"));
        assert!(s.states.is_empty());
    }

    #[test]
    fn crash_line_is_kept_until_the_next_event() {
        let mut s = Store::default();
        s.remember("a", Base::new("stopped", false, None, false));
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
        let view = s.view("a");
        assert_eq!(
            view.crash,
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
        s.remember("x", Base::new("running", false, None, false));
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
}
