//! The Horizon controls on the Content tab (horizon_bar.slint): the base build menu, and the Check base,
//! Prepare game and Build mods actions. Each action is one bridge flow; progress and errors go to the status
//! line under the controls. The runtime and profile menus need nothing here: the profile choice goes through
//! the existing select-profile wiring in instance.rs.
//!
//! Build mods is the trust gate: review (the mods, under a fingerprint), confirm (the person's yes, with that
//! fingerprint), then build (with the token the confirm gave). Nothing compiles before the confirm.
use crate::confirm;
use crate::page::open_id;
use crate::task_lines::{failure_line, progress_line};
use serde_json::{json, Value};
use slint::{ComponentHandle, SharedString};
use std::cell::RefCell;
use vx_core::events::SubscriptionGuard;
use vx_ui_bridge::Bridge;
use vx_ui_core::{model, upgrade_in_event_loop};
use vx_ui_slint::{AppWindow, InstanceState};

/// The mods the build confirmation lists by name; the rest are counted.
const MODS_SHOWN: usize = 6;

/// One row of the base build menu: the build's id, its name and its version.
#[derive(Debug, Clone, PartialEq)]
pub struct BuildRow {
    pub id: String,
    pub name: String,
    pub version: String,
}

/// The rows of a `horizon_instance_builds` reply, in the backend's order. A row without an id is left out.
pub fn build_rows(reply: &Value) -> Vec<BuildRow> {
    reply["options"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|o| {
            let id = o["value"].as_str().filter(|v| !v.is_empty())?;
            Some(BuildRow {
                id: id.to_owned(),
                name: o["label"]
                    .as_str()
                    .filter(|l| !l.is_empty())
                    .unwrap_or(id)
                    .to_owned(),
                version: o["version"].as_str().unwrap_or("").to_owned(),
            })
        })
        .collect()
}

/// The build the menu checks: the one the instance is set to, else the newest (the first row).
pub fn current_build(reply: &Value, rows: &[BuildRow]) -> String {
    reply["value"]
        .as_str()
        .filter(|v| !v.is_empty())
        .map(str::to_owned)
        .or_else(|| rows.first().map(|r| r.id.clone()))
        .unwrap_or_default()
}

/// The build Prepare game prepares. A Nightly instance prepares the build it is set to; a Native one prepares
/// the newest installed build ("" is that default), since its versions are not Horizon builds.
pub fn prepare_build_id(reply: &Value) -> String {
    match reply["channel"].as_str() {
        Some("nightly") => reply["value"].as_str().unwrap_or("").to_owned(),
        _ => String::new(),
    }
}

/// The status line after Check base: the base build, and whether a newer one is out.
pub fn base_status_line(status: &Value) -> String {
    let base = status["base"]["title"]
        .as_str()
        .filter(|t| !t.is_empty())
        .or(status["base"]["id"].as_str().filter(|i| !i.is_empty()))
        .unwrap_or("Unknown");
    if status["newer"] == true {
        let latest = status["latest"]["title"]
            .as_str()
            .filter(|t| !t.is_empty())
            .or(status["latest"]["id"].as_str())
            .unwrap_or("a newer build");
        format!("Base build {base}. {latest} is out, and the next build can use it.")
    } else {
        format!("Base build {base} is the newest.")
    }
}

/// The text of the build confirmation: what the review found, then the mods by name.
pub fn review_message(review: &Value) -> String {
    let mut lines = Vec::new();
    for key in ["sentence", "warning", "try_warning", "note"] {
        if let Some(text) = review[key].as_str().filter(|t| !t.is_empty()) {
            lines.push(text.to_owned());
        }
    }
    let base = review["base"].as_str().unwrap_or("");
    let profile = review["profile"].as_str().unwrap_or("");
    if !base.is_empty() || !profile.is_empty() {
        lines.push(format!("Base build: {base}. Profile: {profile}."));
    }
    let rows = review["mods"].as_array().map(Vec::as_slice).unwrap_or(&[]);
    let names: Vec<String> = rows
        .iter()
        .take(MODS_SHOWN)
        .map(|r| {
            let id = r["id"].as_str().unwrap_or("mod");
            match r["version"].as_str().filter(|v| !v.is_empty()) {
                Some(v) => format!("{id} {v}"),
                None => id.to_owned(),
            }
        })
        .collect();
    if !names.is_empty() {
        let hidden = rows.len().saturating_sub(names.len());
        let tail = if hidden > 0 {
            format!(" and {hidden} more")
        } else {
            String::new()
        };
        lines.push(format!("Mods: {}{tail}.", names.join(", ")));
    }
    lines.join("\n")
}

/// What the page does on the UI thread, passed in by the page wiring: `reload` redraws the open instance, and
/// `call` runs one bridge method for it (`reload` says whether the page reloads after a success).
#[derive(Clone, Copy)]
pub struct Hooks {
    pub reload: fn(&AppWindow, &Bridge),
    pub call: fn(&AppWindow, &Bridge, &str, Vec<Value>, bool),
}

/// What a watched task says when it ends: the line on success, the line when it failed, and whether the page
/// reloads (its mods or build changed).
#[derive(Clone, Copy)]
struct Ending {
    done: &'static str,
    fallback: &'static str,
    reload: bool,
}

/// The task the status line follows. Its subscription lives here so the events keep coming, and the bridge
/// lives here too, so the event handler on the UI thread can reload the page.
struct Watch {
    task_id: String,
    bridge: Bridge,
    hooks: Hooks,
    _sub: SubscriptionGuard,
}

thread_local! {
    static WATCH: RefCell<Option<Watch>> = const { RefCell::new(None) };
}

fn set_status(ui: &AppWindow, text: &str, error: bool) {
    let s = ui.global::<InstanceState>();
    s.set_horizon_status_text(text.into());
    s.set_horizon_status_error(error);
}

fn set_busy(ui: &AppWindow, state: &str) {
    ui.global::<InstanceState>()
        .set_operation_state(state.into());
}

/// Starts one bridge call and hands its answer to `then` on the UI thread. The error is the message.
fn request(
    ui: &AppWindow,
    bridge: &Bridge,
    method: &str,
    args: Vec<Value>,
    then: impl FnOnce(&AppWindow, &Bridge, Result<Value, String>) + Send + 'static,
) {
    let (w, b) = (ui.as_weak(), bridge.clone());
    bridge.spawn(method, args, move |result| {
        let result = result.map_err(|e| e.message);
        upgrade_in_event_loop(w, move |ui| then(&ui, &b, result));
    });
}

/// Fills the base build menu from `horizon_instance_builds` for the open instance.
fn load_builds(ui: &AppWindow, bridge: &Bridge) {
    let id = open_id(ui);
    if id.is_empty() {
        return;
    }
    let shown = id.clone();
    request(
        ui,
        bridge,
        "horizon_instance_builds",
        vec![json!(id)],
        move |ui, _, result| {
            if open_id(ui) != shown {
                return;
            }
            match result {
                Ok(reply) => show_builds(ui, &reply),
                Err(message) => set_status(ui, &message, true),
            }
        },
    );
}

fn show_builds(ui: &AppWindow, reply: &Value) {
    let rows = build_rows(reply);
    let current = current_build(reply, &rows);
    let s = ui.global::<InstanceState>();
    let strings = |f: fn(&BuildRow) -> &str| -> Vec<SharedString> {
        rows.iter().map(|r| f(r).into()).collect()
    };
    s.set_base_build_ids(model(strings(|r| r.id.as_str())));
    s.set_base_build_names(model(strings(|r| r.name.as_str())));
    s.set_base_build_versions(model(strings(|r| r.version.as_str())));
    s.set_base_build_current(current.as_str().into());
}

/// Check base: asks the backend for the base build and the newest one.
fn check_base(ui: &AppWindow, bridge: &Bridge) {
    let id = open_id(ui);
    if id.is_empty() {
        return;
    }
    set_busy(ui, "checking-base");
    set_status(ui, "Checking the base build…", false);
    let shown = id.clone();
    request(
        ui,
        bridge,
        "horizon_native_base_status",
        vec![json!(id)],
        move |ui, _, result| {
            set_busy(ui, "");
            if open_id(ui) != shown {
                return;
            }
            match result {
                Ok(status) => set_status(ui, &base_status_line(&status), false),
                Err(message) => set_status(ui, &message, true),
            }
        },
    );
}

/// Prepare game: reads which build the instance is set to, then prepares that build as a task.
fn prepare_game(ui: &AppWindow, bridge: &Bridge, hooks: Hooks) {
    let id = open_id(ui);
    if id.is_empty() {
        return;
    }
    set_busy(ui, "preparing");
    set_status(ui, "Preparing the game…", false);
    request(
        ui,
        bridge,
        "horizon_instance_builds",
        vec![json!(id)],
        move |ui, b, result| {
            let started = result.map(|reply| prepare_build_id(&reply));
            match started {
                Ok(build) => request(
                    ui,
                    b,
                    "horizon_prepare",
                    vec![json!(build)],
                    move |ui, b, result| start_task(ui, b, result, ending_prepare(), hooks),
                ),
                Err(message) => finish(ui, &message, true),
            }
        },
    );
}

fn ending_prepare() -> Ending {
    Ending {
        done: "The game is prepared.",
        fallback: "The game could not be prepared.",
        reload: false,
    }
}

/// Build mods, step one: the review of the mods, which the confirm step then shows.
fn build_mods(ui: &AppWindow, bridge: &Bridge, hooks: Hooks) {
    let id = open_id(ui);
    if id.is_empty() {
        return;
    }
    set_busy(ui, "reviewing");
    set_status(ui, "Reviewing the mods…", false);
    let shown = id.clone();
    request(
        ui,
        bridge,
        "horizon_native_review",
        vec![json!(id.clone()), Value::Null],
        move |ui, _, result| {
            if open_id(ui) != shown {
                set_busy(ui, "");
                return;
            }
            match result {
                Ok(review) => ask_build(ui, id, review, hooks),
                Err(message) => finish(ui, &message, true),
            }
        },
    );
}

/// Build mods, step two: the confirm dialog, which shows what the review found. Only its Build runs step three.
fn ask_build(ui: &AppWindow, id: String, review: Value, hooks: Hooks) {
    set_busy(ui, "");
    let review_id = review["review_id"].as_str().unwrap_or("").to_owned();
    let fingerprint = review["fingerprint"].as_str().unwrap_or("").to_owned();
    if review_id.is_empty() || fingerprint.is_empty() {
        set_status(ui, "Nothing to build. Turn on a native mod first.", true);
        return;
    }
    set_status(ui, "", false);
    let message = review_message(&review);
    confirm::ask(
        ui,
        "Build the modded game?",
        &message,
        "Build",
        move |ui, b| confirm_build(ui, b, id, review_id, fingerprint, hooks),
    );
}

/// Build mods, step three: the confirm gives its token, and the build starts with it.
fn confirm_build(
    ui: &AppWindow,
    bridge: &Bridge,
    id: String,
    review_id: String,
    fingerprint: String,
    hooks: Hooks,
) {
    set_busy(ui, "building");
    set_status(ui, "Building the modded game…", false);
    request(
        ui,
        bridge,
        "horizon_native_confirm",
        vec![json!(review_id), json!(fingerprint), json!(true)],
        move |ui, b, result| match result {
            Err(message) => finish(ui, &message, true),
            Ok(token) => request(
                ui,
                b,
                "horizon_native_build",
                vec![json!(id), token, Value::Null],
                move |ui, b, result| start_task(ui, b, result, ending_build(), hooks),
            ),
        },
    );
}

fn ending_build() -> Ending {
    Ending {
        done: "The modded game is ready.",
        fallback: "The build did not finish.",
        reload: true,
    }
}

/// Ends an action: clears the busy state and shows the line.
fn finish(ui: &AppWindow, message: &str, error: bool) {
    set_busy(ui, "");
    set_status(ui, message, error);
}

/// A bridge call that started a task: follow it to its end. A failure to start shows its message.
fn start_task(
    ui: &AppWindow,
    bridge: &Bridge,
    result: Result<Value, String>,
    ending: Ending,
    hooks: Hooks,
) {
    match result {
        Ok(task) => watch(ui, bridge, &task, ending, hooks),
        Err(message) => finish(ui, &message, true),
    }
}

/// Follows a task: its progress goes to the status line, and `ending` runs when it ends. The task may end before
/// the subscription exists, so its final state is also read from the task list once.
fn watch(ui: &AppWindow, bridge: &Bridge, task: &Value, ending: Ending, hooks: Hooks) {
    let task_id = task["id"].as_str().unwrap_or("").to_owned();
    let w = ui.as_weak();
    let watched = task_id.clone();
    let sub = bridge.on("task", move |event| {
        if event["id"].as_str() == Some(watched.as_str()) {
            let (w, event, id) = (w.clone(), event.clone(), watched.clone());
            upgrade_in_event_loop(w, move |ui| on_event(&ui, &id, &event, ending));
        }
    });
    WATCH.with(|slot| {
        *slot.borrow_mut() = Some(Watch {
            task_id: task_id.clone(),
            bridge: bridge.clone(),
            hooks,
            _sub: sub.guard(),
        })
    });
    let w = ui.as_weak();
    crate::list_tasks(bridge, move |result| {
        let Some(ended) = result
            .ok()
            .and_then(|list| crate::task_from_list(&list, &task_id))
            .filter(crate::task_ended)
        else {
            return;
        };
        upgrade_in_event_loop(w, move |ui| on_event(&ui, &task_id, &ended, ending));
    });
}

/// Handles one event of the followed task. An event for any other task, or after this one ended, does nothing.
fn on_event(ui: &AppWindow, task_id: &str, event: &Value, ending: Ending) {
    let Some((bridge, hooks)) = WATCH.with(|slot| {
        slot.borrow()
            .as_ref()
            .filter(|x| x.task_id == task_id)
            .map(|x| (x.bridge.clone(), x.hooks))
    }) else {
        return;
    };
    if !crate::task_ended(event) {
        set_status(ui, &progress_line(event), false);
        return;
    }
    WATCH.with(|slot| slot.borrow_mut().take());
    set_busy(ui, "");
    if event["state"].as_str() == Some("done") {
        set_status(ui, ending.done, false);
        if ending.reload {
            (hooks.reload)(ui, &bridge);
        }
    } else {
        set_status(ui, &failure_line(event, ending.fallback), true);
    }
}

/// Wires the Horizon controls of InstanceState to their flows. Called from instance.rs attach().
pub fn attach(ui: &AppWindow, bridge: &Bridge, hooks: Hooks) {
    let s = ui.global::<InstanceState>();
    let (w, b) = (ui.as_weak(), bridge.clone());
    s.on_load_base_builds(move || {
        if let Some(ui) = w.upgrade() {
            load_builds(&ui, &b);
        }
    });
    let (w, b) = (ui.as_weak(), bridge.clone());
    s.on_select_base_build(move |build| {
        let Some(ui) = w.upgrade() else { return };
        let id = open_id(&ui);
        if id.is_empty() {
            return;
        }
        let patch = json!({ "horizon_build": build.as_str() });
        set_status(&ui, "", false);
        (hooks.call)(
            &ui,
            &b,
            "update_instance",
            vec![json!(id), patch, json!(false)],
            true,
        );
    });
    let (w, b) = (ui.as_weak(), bridge.clone());
    s.on_check_base(move || {
        if let Some(ui) = w.upgrade() {
            check_base(&ui, &b);
        }
    });
    let (w, b) = (ui.as_weak(), bridge.clone());
    s.on_prepare_game(move || {
        if let Some(ui) = w.upgrade() {
            prepare_game(&ui, &b, hooks);
        }
    });
    let (w, b) = (ui.as_weak(), bridge.clone());
    s.on_build_mods(move || {
        if let Some(ui) = w.upgrade() {
            build_mods(&ui, &b, hooks);
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn build_rows_keep_the_backend_order_and_skip_rows_without_an_id() {
        let reply = json!({"value": "", "options": [
            {"value": "nightly-184", "label": "Nightly 184", "version": "1.21.4"},
            {"value": "", "label": "broken"},
            {"value": "nightly-183", "label": "", "version": ""}
        ]});
        let rows = build_rows(&reply);
        assert_eq!(rows.len(), 2);
        assert_eq!(rows[0].id, "nightly-184");
        assert_eq!(rows[0].name, "Nightly 184");
        assert_eq!(rows[1].name, "nightly-183");
    }

    #[test]
    fn the_checked_build_is_the_instance_setting_or_else_the_newest() {
        let reply = json!({"value": "nightly-183", "options": [
            {"value": "nightly-184"}, {"value": "nightly-183"}
        ]});
        let rows = build_rows(&reply);
        assert_eq!(current_build(&reply, &rows), "nightly-183");
        let unset = json!({"value": "", "options": [{"value": "nightly-184"}]});
        assert_eq!(current_build(&unset, &build_rows(&unset)), "nightly-184");
    }

    #[test]
    fn prepare_uses_the_set_build_only_on_nightly() {
        assert_eq!(
            prepare_build_id(&json!({"channel": "nightly", "value": "nightly-184"})),
            "nightly-184"
        );
        assert_eq!(
            prepare_build_id(&json!({"channel": "native", "value": "1.21.4-7"})),
            ""
        );
    }

    #[test]
    fn base_status_says_when_a_newer_build_is_out() {
        let newer = json!({"base": {"id": "b1", "title": "Build 1"},
            "latest": {"id": "b2", "title": "Build 2"}, "newer": true});
        assert!(base_status_line(&newer).contains("Build 2 is out"));
        let same = json!({"base": {"id": "b1", "title": "Build 1"}, "newer": false});
        assert_eq!(base_status_line(&same), "Base build Build 1 is the newest.");
    }

    #[test]
    fn review_message_lists_the_mods_and_the_base() {
        let review = json!({
            "sentence": "This compiles and runs code from these mods on your computer.",
            "base": "Build 1", "profile": "performance", "warning": "", "try_warning": "", "note": "",
            "mods": [{"id": "a", "version": "1.0"}, {"id": "b", "version": ""}]
        });
        let text = review_message(&review);
        assert!(text.starts_with("This compiles"));
        assert!(text.contains("Base build: Build 1. Profile: performance."));
        assert!(text.ends_with("Mods: a 1.0, b."));
    }
}
