//! The modpack row on the Overview tab: check for a newer version of the pack, preview what it changes, and
//! update only after the person confirms. Task progress comes through "task" events, the same way the repair
//! check in more.rs follows its task (subscribe by id, then check the task list once for an end that came early).
use super::{open_instance_id, show_live};
use serde_json::{json, Value};
use slint::ComponentHandle;
use std::cell::RefCell;
use vx_core::events::SubscriptionGuard;
use vx_ui_bridge::Bridge;
use vx_ui_instance::modpack::{available_update, confirm_message, confirm_title, pack_of, Pack};
use vx_ui_instance_more as more;
use vx_ui_instance_more::task_lines::{failure_line, progress_line};
use vx_ui_slint::{AppWindow, InstanceState};

/// The update the row is ready to install: the instance it is for, the version id and the label.
#[derive(Clone)]
struct Latest {
    instance: String,
    version_id: String,
    label: String,
}

/// A task being followed: its id, the instance it belongs to, the subscription, and what to do when it ends.
type Done = Box<dyn FnOnce(&AppWindow, &Bridge, &Value)>;

struct Watch {
    task_id: String,
    _sub: SubscriptionGuard,
    bridge: Bridge,
    done: Done,
}

thread_local! {
    /// The task being followed. Only one runs at a time (the instance is busy while it does).
    static WATCH: RefCell<Option<Watch>> = const { RefCell::new(None) };
    /// The update found by the last check, or the preview that is waiting for Update.
    static LATEST: RefCell<Option<Latest>> = const { RefCell::new(None) };
    /// The instance the row was last loaded for. A change of instance clears the row's messages.
    static LOADED: RefCell<String> = const { RefCell::new(String::new()) };
}

/// The latest update for the open instance, if the row found one for it.
fn latest_for(ui: &AppWindow) -> Option<Latest> {
    let id = open_instance_id(ui);
    LATEST
        .with(|l| l.borrow().clone())
        .filter(|l| l.instance == id)
}

fn set_status(ui: &AppWindow, status: &str, error: &str) {
    let s = ui.global::<InstanceState>();
    s.set_modpack_status(status.into());
    s.set_modpack_error(error.into());
}

/// Ends a step with an error shown in the row.
fn fail(ui: &AppWindow, message: &str) {
    ui.global::<InstanceState>().set_modpack_busy(false);
    set_status(ui, "", message);
}

/// Shows the pack of the instance that was just opened, and forgets the update of the one before it.
pub(super) fn load(ui: &AppWindow, bridge: &Bridge, id: &str) {
    let changed = LOADED.with(|l| std::mem::replace(&mut *l.borrow_mut(), id.to_owned()) != id);
    LATEST.with(|l| *l.borrow_mut() = None);
    let s = ui.global::<InstanceState>();
    s.set_modpack_available(false);
    if changed {
        s.set_modpack_busy(false);
        set_status(ui, "", "");
    }
    let (w, id) = (ui.as_weak(), id.to_owned());
    bridge.spawn("get_modpack_info", vec![json!(id)], move |result| {
        let pack = result.ok().and_then(|info| pack_of(&info));
        vx_ui_core::upgrade_in_event_loop(w, move |ui| {
            if open_instance_id(&ui) != id {
                return;
            }
            apply_pack(&ui, pack);
        });
    });
}

fn apply_pack(ui: &AppWindow, pack: Option<Pack>) {
    let s = ui.global::<InstanceState>();
    let Some(pack) = pack else {
        s.set_modpack_name("".into());
        s.set_modpack_version("".into());
        s.set_modpack_can_update(false);
        return;
    };
    s.set_modpack_name(pack.name.as_str().into());
    s.set_modpack_version(pack.version.as_str().into());
    s.set_modpack_can_update(pack.can_update);
    if !pack.can_update && !s.get_modpack_busy() {
        set_status(
            ui,
            "This pack was installed from a file, so it cannot be updated automatically.",
            "",
        );
    }
}

/// Starts a bridge call and hands its answer to `then` on the UI thread, for the open instance only.
fn call_for(
    ui: &AppWindow,
    bridge: &Bridge,
    method: &str,
    args: Vec<Value>,
    then: impl FnOnce(&AppWindow, &Bridge, Result<Value, String>) + Send + 'static,
) {
    let (w, b) = (ui.as_weak(), bridge.clone());
    bridge.spawn(method, args, move |result| {
        let result = result.map_err(|e| e.message);
        vx_ui_core::upgrade_in_event_loop(w, move |ui| then(&ui, &b, result));
    });
}

/// "Check for update": asks the backend for the newest version of the pack.
pub(super) fn check(ui: &AppWindow, bridge: &Bridge) {
    let id = open_instance_id(ui);
    if id.is_empty() {
        return;
    }
    let s = ui.global::<InstanceState>();
    s.set_modpack_busy(true);
    s.set_modpack_available(false);
    set_status(ui, "Checking for updates…", "");
    let instance = id.clone();
    call_for(
        ui,
        bridge,
        "check_modpack_update",
        vec![json!(id)],
        move |ui, _, result| {
            if open_instance_id(ui) != instance {
                return;
            }
            let outcome = result.map(|check| available_update(&check));
            on_checked(ui, &instance, outcome);
        },
    );
}

fn on_checked(ui: &AppWindow, instance: &str, outcome: Result<Option<(String, String)>, String>) {
    let s = ui.global::<InstanceState>();
    s.set_modpack_busy(false);
    match outcome {
        Err(message) => fail(ui, &message),
        Ok(Some((version_id, label))) => {
            s.set_modpack_latest(label.as_str().into());
            s.set_modpack_available(true);
            set_status(ui, &format!("Version {label} is ready to install."), "");
            LATEST.with(|l| {
                *l.borrow_mut() = Some(Latest {
                    instance: instance.to_owned(),
                    version_id,
                    label,
                })
            });
        }
        Ok(None) => set_status(ui, "You have the latest version.", ""),
    }
}

/// "Update to <version>": runs the preview. Nothing changes until the person confirms.
pub(super) fn preview(ui: &AppWindow, bridge: &Bridge) {
    let Some(latest) = latest_for(ui) else {
        return;
    };
    let s = ui.global::<InstanceState>();
    s.set_modpack_busy(true);
    set_status(ui, "Checking what changes…", "");
    let (id, version_id) = (latest.instance.clone(), latest.version_id.clone());
    let instance = id.clone();
    call_for(
        ui,
        bridge,
        "preview_modpack_update",
        vec![json!(id), json!(version_id)],
        move |ui, b, result| match result {
            Err(message) => fail(ui, &message),
            Ok(task) => {
                let done_instance = instance.clone();
                watch(
                    ui,
                    b,
                    &task,
                    Box::new(move |ui, b, event| on_preview_ended(ui, b, &done_instance, event)),
                );
            }
        },
    );
}

fn on_preview_ended(ui: &AppWindow, bridge: &Bridge, instance: &str, event: &Value) {
    if open_instance_id(ui) != instance {
        return;
    }
    if event["state"].as_str() != Some("done") {
        fail(ui, &failure_line(event, "Could not check what changes."));
        return;
    }
    let instance = instance.to_owned();
    call_for(
        ui,
        bridge,
        "get_modpack_preview",
        vec![json!(instance)],
        move |ui, _, result| {
            if open_instance_id(ui) != instance {
                return;
            }
            ui.global::<InstanceState>().set_modpack_busy(false);
            set_status(ui, "", "");
            match result {
                Ok(preview) if preview.is_object() => show_confirm(ui, &instance, &preview),
                Ok(_) => set_status(ui, "", "Could not check what changes."),
                Err(message) => set_status(ui, "", &message),
            }
        },
    );
}

/// Opens the confirm step for a preview, and remembers which version Update will install.
fn show_confirm(ui: &AppWindow, instance: &str, preview: &Value) {
    let version_id = preview["version_id"].as_str().unwrap_or("").to_owned();
    let label = preview["to_version"].as_str().unwrap_or("").to_owned();
    LATEST.with(|l| {
        *l.borrow_mut() = Some(Latest {
            instance: instance.to_owned(),
            version_id,
            label: label.clone(),
        })
    });
    let s = ui.global::<InstanceState>();
    s.set_modpack_confirm_title(confirm_title(preview, &label).as_str().into());
    s.set_modpack_confirm_message(confirm_message(preview).as_str().into());
    s.set_modpack_confirm_open(true);
}

/// Update, after the confirm step: moves the instance to the previewed version.
pub(super) fn confirm(ui: &AppWindow, bridge: &Bridge) {
    ui.global::<InstanceState>().set_modpack_confirm_open(false);
    let Some(latest) = latest_for(ui) else {
        return;
    };
    if latest.version_id.is_empty() {
        return;
    }
    let s = ui.global::<InstanceState>();
    s.set_modpack_busy(true);
    set_status(ui, &format!("Updating to {}…", latest.label), "");
    let (instance, version_id, label) = (latest.instance, latest.version_id, latest.label);
    call_for(
        ui,
        bridge,
        "update_modpack",
        vec![json!(instance), json!(version_id)],
        move |ui, b, result| match result {
            Err(message) => fail(ui, &message),
            Ok(task) => watch(
                ui,
                b,
                &task,
                Box::new(move |ui, b, event| on_update_ended(ui, b, &instance, &label, event)),
            ),
        },
    );
}

fn on_update_ended(ui: &AppWindow, bridge: &Bridge, instance: &str, label: &str, event: &Value) {
    if open_instance_id(ui) != instance {
        return;
    }
    ui.global::<InstanceState>().set_modpack_busy(false);
    if event["state"].as_str() != Some("done") {
        fail(ui, &failure_line(event, "The update did not finish."));
        return;
    }
    LATEST.with(|l| *l.borrow_mut() = None);
    ui.global::<InstanceState>().set_modpack_available(false);
    set_status(ui, &format!("Updated to {label}."), "");
    // Reload the instance so its mods and pack version show the new state.
    show_live(ui, bridge);
}

/// Cancel on the confirm step: nothing changes.
pub(super) fn cancel(ui: &AppWindow) {
    ui.global::<InstanceState>().set_modpack_confirm_open(false);
}

/// Follows a task by id. Updates show as the row's status; `done` runs once when the task ends.
fn watch(ui: &AppWindow, bridge: &Bridge, task: &Value, done: Done) {
    let task_id = task["id"].as_str().unwrap_or("").to_owned();
    let w = ui.as_weak();
    let watched = task_id.clone();
    let sub = bridge.on("task", move |event| {
        if event["id"].as_str() == Some(watched.as_str()) {
            let (w, event) = (w.clone(), event.clone());
            vx_ui_core::upgrade_in_event_loop(w, move |ui| on_task_event(&ui, &event));
        }
    });
    WATCH.with(|w| {
        *w.borrow_mut() = Some(Watch {
            task_id: task_id.clone(),
            _sub: sub.guard(),
            bridge: bridge.clone(),
            done,
        })
    });
    // The task may have ended before the subscription existed; its final state is then in the task list.
    let w = ui.as_weak();
    more::list_tasks(bridge, move |result| {
        let Some(ended) = result
            .ok()
            .and_then(|list| more::task_from_list(&list, &task_id))
            .filter(more::task_ended)
        else {
            return;
        };
        vx_ui_core::upgrade_in_event_loop(w, move |ui| on_task_event(&ui, &ended));
    });
}

fn on_task_event(ui: &AppWindow, event: &Value) {
    let id = event["id"].as_str().unwrap_or("");
    let watching = WATCH.with(|w| w.borrow().as_ref().is_some_and(|w| w.task_id == id));
    if !watching {
        return;
    }
    if !more::task_ended(event) {
        set_status(ui, &progress_line(event), "");
        return;
    }
    // The first answer that ends the task wins; later copies of the same end find nothing to do.
    let Some(watch) = WATCH.with(|w| w.borrow_mut().take()) else {
        return;
    };
    let Watch {
        done, bridge, _sub, ..
    } = watch;
    done(ui, &bridge, event);
}

/// Connects the row's buttons and the confirm step to the bridge calls above.
pub(super) fn attach(ui: &AppWindow, bridge: &Bridge) {
    let s = ui.global::<InstanceState>();
    let (w, b) = (ui.as_weak(), bridge.clone());
    s.on_modpack_check(move || {
        if let Some(ui) = w.upgrade() {
            check(&ui, &b);
        }
    });
    let (w, b) = (ui.as_weak(), bridge.clone());
    s.on_modpack_update(move || {
        if let Some(ui) = w.upgrade() {
            preview(&ui, &b);
        }
    });
    let (w, b) = (ui.as_weak(), bridge.clone());
    s.on_modpack_confirm(move || {
        if let Some(ui) = w.upgrade() {
            confirm(&ui, &b);
        }
    });
    let w = ui.as_weak();
    s.on_modpack_cancel(move || {
        if let Some(ui) = w.upgrade() {
            cancel(&ui);
        }
    });
}
