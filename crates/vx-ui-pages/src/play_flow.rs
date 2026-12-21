//! Shared Play button flow for Home, Instances, Instance, and Servers Join.
//! - [`play`] / [`play_with_server`] starts a launch; blocking health checks open the window-level dialog.
//! - [`stop`] stops the game; [`attach`] subscribes to `"game"`/`"task"` events and dialog/join callbacks.
//! - [`refresh_all`] redraws every page's Play button from the UI thread-local store.

use super::model;
use serde_json::{json, Value};
use slint::{ComponentHandle, Weak};
use std::cell::RefCell;
use std::collections::HashMap;
use vx_ui_bridge::{ApiError, Bridge};
use vx_ui_core::play::{self, LaunchFail, PlayState};
use vx_ui_core::upgrade_in_event_loop;
use vx_ui_slint::{AppWindow, BlockedFinding as DialogFinding, BlockedFix, ServersState};

/// A page's notice callback, invoked on the UI thread with the window and message.
pub type Notice = fn(&AppWindow, String);

/// Instance data fallback when no game event has arrived yet.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Base {
    pub state: String,
    pub downloading: bool,
    /// Task holding the instance, if any (backend `busy_task`).
    pub busy_task: Option<String>,
    pub broken: bool,
}

impl Base {
    pub fn new(state: &str, downloading: bool, busy_task: Option<&str>, broken: bool) -> Self {
        Self {
            state: state.to_owned(),
            downloading,
            busy_task: non_empty(busy_task),
            broken,
        }
    }

    fn is_busy(&self) -> bool {
        self.downloading || self.busy_task.is_some()
    }
}

/// Plain-language crash reason and whether a fix exists.
#[derive(Clone, Debug, PartialEq)]
pub struct Crash {
    pub line: String,
    pub has_fix: bool,
}

/// Play button text/kind plus the crash line for the Instance page.
#[derive(Clone, Debug, PartialEq)]
pub struct PlayView {
    pub kind: String,
    pub label: String,
    pub crash: Option<Crash>,
}

/// Live per-instance state (pure logic, testable without Slint).
#[derive(Default)]
pub struct Store {
    states: HashMap<String, PlayState>,
    bases: HashMap<String, Base>,
    crashes: HashMap<String, Crash>,
    server_addresses: HashMap<String, String>,
    busy_seen: bool,
}

const GAME_STATES: [&str; 4] = ["preparing", "running", "stopped", "crashed"];

fn state_fields(state: &PlayState) -> (String, String) {
    (
        play::play_kind(state).to_owned(),
        play::play_label(state).to_owned(),
    )
}

impl Store {
    /// Play state for an instance: active task wins, then live state, then instance data.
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

    pub fn forget(&mut self, id: &str) {
        self.states.remove(id);
    }

    pub fn remember(&mut self, id: &str, base: Base) {
        self.note(&base);
        self.bases.insert(id.to_owned(), base);
    }

    fn note(&mut self, base: &Base) {
        if base.is_busy() {
            self.busy_seen = true;
        }
    }

    fn take_busy_seen(&mut self) -> bool {
        std::mem::take(&mut self.busy_seen)
    }

    pub fn clear_crash(&mut self, id: &str) {
        self.crashes.remove(id);
    }

    pub fn set_server_address(&mut self, id: &str, address: Option<&str>) {
        if let Some(addr) = non_empty(address) {
            self.server_addresses.insert(id.to_owned(), addr);
        } else {
            self.server_addresses.remove(id);
        }
    }

    pub fn server_address(&self, id: &str) -> Option<String> {
        self.server_addresses.get(id).cloned()
    }

    pub fn clear_server_address(&mut self, id: &str) {
        self.server_addresses.remove(id);
    }

    /// Apply one `"game"` event; returns the instance id when present.
    pub fn apply_game(&mut self, ev: &Value) -> Option<String> {
        let id = ev
            .get("instance_id")
            .and_then(Value::as_str)
            .filter(|s| !s.is_empty())?
            .to_owned();
        let state = ev.get("state").and_then(Value::as_str).unwrap_or("");
        if GAME_STATES.contains(&state) {
            // Known states ignore the prior state.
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

    fn fields(&self, id: &str) -> (String, String) {
        let base = self.bases.get(id).cloned().unwrap_or_default();
        state_fields(&self.play_state(id, &base))
    }

    fn view(&self, id: &str) -> PlayView {
        let (kind, label) = self.fields(id);
        PlayView {
            kind,
            label,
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

/// Button kind and label for `base`, caching `base` for later [`cached_fields`] redraws.
pub fn play_fields(id: &str, base: &Base) -> (String, String) {
    with(|s| {
        s.remember(id, base.clone());
        state_fields(&s.play_state(id, base))
    })
}

/// Button kind and label from the last [`play_fields`] data for this instance.
pub fn cached_fields(id: &str) -> (String, String) {
    read(|s| s.fields(id))
}

/// The crash of an instance if its last game event was one.
pub fn crash_for(id: &str) -> Option<Crash> {
    read(|s| s.crashes.get(id).cloned())
}

/// Forgets the crash of an instance; its pages go back to normal.
pub fn dismiss_crash(ui: &AppWindow, id: &str) {
    with(|s| s.clear_crash(id));
    refresh_all(ui);
}

pub fn remember(id: &str, base: Base) {
    with(|s| s.remember(id, base));
}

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

/// Redraw every page's Play buttons from the store.
pub fn refresh_all(ui: &AppWindow) {
    super::home::refresh_play(ui);
    super::instances::refresh_play(ui);
    super::instance::refresh_play(ui);
}

fn non_empty(text: Option<&str>) -> Option<String> {
    text.map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_owned)
}

/// Arguments for `launch_instance`. Includes the 4th quick-play server address only when joining a server.
pub(crate) fn launch_args(id: &str, confirmed: bool, server_address: Option<&str>) -> Vec<Value> {
    match non_empty(server_address) {
        Some(addr) => vec![json!(id), json!(confirmed), Value::Null, json!(addr)],
        None => vec![json!(id), json!(confirmed), Value::Null],
    }
}

fn servers_notice(ui: &AppWindow, message: String) {
    ui.global::<ServersState>().set_notice(message.into());
}

/// Play was clicked: show "Launching…" and start the launch.
pub fn play(ui: &AppWindow, bridge: &Bridge, id: &str, notice: Notice) {
    play_with_server(ui, bridge, id, None, notice);
}

/// Play or Join was clicked: when `server_address` is non-empty, launches straight onto that server.
pub fn play_with_server(
    ui: &AppWindow,
    bridge: &Bridge,
    id: &str,
    server_address: Option<&str>,
    notice: Notice,
) {
    let addr = non_empty(server_address);
    with(|s| {
        s.set(id, PlayState::Launching);
        s.clear_crash(id);
        s.set_server_address(id, addr.as_deref());
    });
    refresh_all(ui);
    attempt(
        ui.as_weak(),
        bridge.clone(),
        id.to_owned(),
        false,
        addr,
        notice,
    );
}

/// Continue was clicked on a world's sign: launches straight into the world.
pub fn play_world(ui: &AppWindow, bridge: &Bridge, id: &str, folder: &str, notice: Notice) {
    with(|s| {
        s.set(id, PlayState::Launching);
        s.clear_crash(id);
    });
    refresh_all(ui);
    let (w, done_id) = (ui.as_weak(), id.to_owned());
    bridge.spawn(
        "launch_instance",
        vec![
            json!(id),
            json!(false),
            json!({"kind": "world", "folder": folder}),
        ],
        move |result| {
            upgrade_in_event_loop(w, move |ui| {
                on_launch_result(&ui, done_id, None, result, notice)
            });
        },
    );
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
fn attempt(
    ui: Weak<AppWindow>,
    bridge: Bridge,
    id: String,
    confirmed: bool,
    server_address: Option<String>,
    notice: Notice,
) {
    let done_id = id.clone();
    let done_addr = server_address.clone();
    let done = move |result| {
        upgrade_in_event_loop(ui, move |ui| {
            on_launch_result(&ui, done_id, done_addr, result, notice);
        });
    };
    match server_address.as_deref() {
        Some(addr) => bridge.spawn(
            "launch_instance",
            launch_args(&id, confirmed, Some(addr)),
            done,
        ),
        None => play::launch(&bridge, &id, confirmed, done),
    }
}

fn on_launch_result(
    ui: &AppWindow,
    id: String,
    server_address: Option<String>,
    result: Result<Value, ApiError>,
    notice: Notice,
) {
    match result {
        // The "game" events take it from here: preparing, then running.
        Ok(_) => {
            with(|s| s.clear_server_address(&id));
            close_dialog(ui);
            if let Some(addr) = server_address {
                servers_notice(ui, format!("Launching to {addr}."));
            }
        }
        Err(e) => match play::parse_launch_error(&e) {
            LaunchFail::Blocked {
                title,
                message,
                findings,
                ..
            } => {
                with(|s| s.forget(&id));
                if server_address.is_some() {
                    servers_notice(ui, String::new());
                }
                open_dialog(ui, &id, &title, &message, &findings);
            }
            LaunchFail::Message(text) => {
                with(|s| {
                    s.forget(&id);
                    s.clear_server_address(&id);
                });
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

fn retry_launch(ui: &AppWindow, bridge: Bridge, id: String, confirmed: bool) {
    let server_address = with(|s| {
        s.set(&id, PlayState::Launching);
        s.server_address(&id)
    });
    refresh_all(ui);
    attempt(
        ui.as_weak(),
        bridge,
        id,
        confirmed,
        server_address,
        dialog_notice,
    );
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
                retry_launch(&ui, b, fixed_id, false);
            }
            Err(e) => dialog_notice(&ui, e.message),
        });
    });
}

fn on_launch_anyway(ui: &AppWindow, bridge: &Bridge) {
    let id = ui.get_play_blocked_instance().to_string();
    ui.set_play_blocked_busy(true);
    ui.set_play_blocked_status("".into());
    retry_launch(ui, bridge.clone(), id, true);
}

fn on_close(ui: &AppWindow) {
    let id = ui.get_play_blocked_instance().to_string();
    let had_server = with(|s| {
        s.forget(&id);
        let had = s.server_address(&id).is_some();
        s.clear_server_address(&id);
        had
    });
    if had_server {
        servers_notice(ui, String::new());
    }
    close_dialog(ui);
    refresh_all(ui);
}

fn on_game(ui: &AppWindow, ev: &Value) {
    if with(|s| s.apply_game(ev)).is_some() {
        refresh_all(ui);
    }
}

/// Wires the dialog's callbacks, Servers' Join callback, and `"game"` / `"task"` subscriptions.
pub fn attach(ui: &AppWindow, bridge: &Bridge) {
    let (w, b) = (ui.as_weak(), bridge.clone());
    ui.global::<ServersState>()
        .on_join_requested(move |address, instance| {
            if let Some(ui) = w.upgrade() {
                let (addr, id) = (address.trim().to_owned(), instance.trim().to_owned());
                if id.is_empty() || addr.is_empty() {
                    return;
                }
                servers_notice(&ui, format!("Starting the game to join {addr}…"));
                play_with_server(&ui, &b, &id, Some(&addr), servers_notice);
            }
        });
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
    // Dropping the subscription keeps it running (see `Subscription`).
    let w = ui.as_weak();
    let _ = play::subscribe_game(bridge, move |ev| {
        let ev = ev.clone();
        upgrade_in_event_loop(w.clone(), move |ui| on_game(&ui, &ev));
    });
    let (w, b) = (ui.as_weak(), bridge.clone());
    let _ = bridge.on("task", move |ev| {
        if matches!(
            ev.get("state").and_then(Value::as_str),
            Some("done" | "error" | "cancelled")
        ) {
            let (w, b) = (w.clone(), b.clone());
            upgrade_in_event_loop(w, move |ui| on_task_end(&ui, &b));
        }
    });
}

#[cfg(test)]
mod tests {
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
}
