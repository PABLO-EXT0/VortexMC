//! The "Verify game files" check on the Diagnostics tab: starts the repair task and follows it on the status line.
use super::{load_section, open_id};
use serde_json::{json, Value};
use slint::ComponentHandle;
use std::cell::RefCell;
use vx_core::events::Subscription;
use vx_ui_bridge::{ApiError, Bridge};
use vx_ui_slint::{AppWindow, InstanceMoreState};

thread_local! {
    /// The running "Verify game files" check: its `task` subscription (dropping it stops the updates) and the bridge
    /// that reloads Diagnostics once the check is done.
    static VERIFY: RefCell<Option<(Subscription, Bridge)>> = const { RefCell::new(None) };
}

/// Starts `repair_instance` (which re-checks and repairs the game files) and follows its task on the status line.
pub(crate) fn verify_game_files(ui: &AppWindow, bridge: &Bridge) {
    let s = ui.global::<InstanceMoreState>();
    if s.get_verifying() {
        return;
    }
    let id = open_id(ui);
    s.set_verifying(true);
    s.set_verify_failed(false);
    s.set_verify_status(crate::VERIFY_START.into());
    let (w, b) = (ui.as_weak(), bridge.clone());
    crate::repair_instance(bridge, &id, move |result| {
        vx_ui_core::upgrade_in_event_loop(w, move |ui| verify_started(&ui, &b, result));
    });
}

/// The repair task was created (or refused). Subscribes to its updates and checks once for a task that already ended.
fn verify_started(ui: &AppWindow, bridge: &Bridge, result: Result<Value, ApiError>) {
    let task = match result {
        Ok(task) => task,
        Err(e) => {
            let s = ui.global::<InstanceMoreState>();
            s.set_verifying(false);
            s.set_verify_failed(true);
            let error = json!({"state": "error", "error": e.message});
            s.set_verify_status(crate::verify_result_line(&error).into());
            return;
        }
    };
    let task_id = task["id"].as_str().unwrap_or("").to_owned();
    let w = ui.as_weak();
    let watched = task_id.clone();
    let sub = bridge.on("task", move |event| {
        if event["id"].as_str() == Some(watched.as_str()) {
            let (w, event) = (w.clone(), event.clone());
            vx_ui_core::upgrade_in_event_loop(w, move |ui| verify_update(&ui, &event));
        }
    });
    VERIFY.with(|v| *v.borrow_mut() = Some((sub, bridge.clone())));
    // The task may have finished before the subscription existed; its final state is then in the task list.
    let w = ui.as_weak();
    crate::list_tasks(bridge, move |result| {
        let Some(ended) = result
            .ok()
            .and_then(|list| crate::task_from_list(&list, &task_id))
            .filter(crate::task_ended)
        else {
            return;
        };
        vx_ui_core::upgrade_in_event_loop(w, move |ui| verify_update(&ui, &ended));
    });
}

/// One update of the repair task: progress while it runs; the result (and a Diagnostics reload) once it ends.
fn verify_update(ui: &AppWindow, event: &Value) {
    let s = ui.global::<InstanceMoreState>();
    if !crate::task_ended(event) {
        s.set_verify_status(crate::verify_progress_line(event).into());
        return;
    }
    // The first answer that ends the check wins; later copies of the same end are ignored.
    let Some((_subscription, bridge)) = VERIFY.with(|v| v.borrow_mut().take()) else {
        return;
    };
    s.set_verifying(false);
    s.set_verify_failed(event["state"].as_str() != Some("done"));
    s.set_verify_status(crate::verify_result_line(event).into());
    if event["state"].as_str() == Some("done") {
        load_section(ui, &bridge, "Diagnostics");
    }
}
