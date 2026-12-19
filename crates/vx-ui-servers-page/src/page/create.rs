//! The New server dialog: the type and version lists, the form checks, and the create task with its progress.

use super::model;
use super::{follow_task, reload, task_error, with};
use serde_json::Value;
use slint::{ComponentHandle, SharedString};
use vx_ui_bridge::Bridge;
use vx_ui_servers::form::{message_for, CreateForm};
use vx_ui_servers::{glue, FieldError};
use vx_ui_slint::{AppWindow, ServersState};

/// The type id at a position of the type list (the dialog's dropdown index).
fn kind_at(index: i32) -> Option<String> {
    let i = usize::try_from(index).ok()?;
    with(|p| p.kinds.get(i).map(|k| k.id.clone()))
}

fn clear_errors(ui: &AppWindow) {
    let s = ui.global::<ServersState>();
    s.set_create_name_error("".into());
    s.set_create_version_error("".into());
    s.set_create_port_error("".into());
    s.set_create_ram_error("".into());
    s.set_create_eula_error("".into());
}

fn show_errors(ui: &AppWindow, errors: &[FieldError]) {
    let s = ui.global::<ServersState>();
    s.set_create_name_error(message_for(errors, "name").into());
    s.set_create_version_error(message_for(errors, "mc_version").into());
    s.set_create_port_error(message_for(errors, "port").into());
    s.set_create_ram_error(message_for(errors, "ram").into());
    s.set_create_eula_error(message_for(errors, "eula").into());
    // A field with no visible input (the type list) reports at dialog level instead (BE-SRV-04).
    let kind = message_for(errors, "kind");
    if !kind.is_empty() {
        s.set_create_error(kind.into());
    }
}

/// Opens the dialog with the defaults (Vanilla, or the preset type, port 25565, 2048 MB, online mode, EULA not accepted).
pub(super) fn open(ui: &AppWindow, bridge: &Bridge) {
    let defaults = CreateForm::default();
    let s = ui.global::<ServersState>();
    // A quick-start tile preselects its type; the preset is used once.
    let preset = s.get_create_preset().to_string();
    s.set_create_preset("".into());
    let index = with(|p| p.kinds.iter().position(|k| k.label == preset).unwrap_or(0));
    let label = with(|p| p.kinds.get(index).map(|k| k.label.clone())).unwrap_or_default();
    s.set_create_name("".into());
    s.set_create_kind_index(index as i32);
    s.set_create_kind_label(label.into());
    s.set_create_port(defaults.port.into());
    s.set_create_ram(defaults.ram_mb.into());
    s.set_create_offline(defaults.offline);
    s.set_create_eula(false);
    s.set_create_error("".into());
    s.set_create_busy(false);
    clear_errors(ui);
    s.set_create_open(true);
    // The type list failed at startup or is still loading: ask again, the dialog cannot be filled without it (BE-SRV-04).
    if with(|p| p.kinds.is_empty()) {
        super::load_kinds(ui, bridge);
    }
    load_versions(ui, bridge, index as i32);
}

/// Reads the Minecraft versions of the type at `index` (`server_versions`). The newest choice wins over an older one.
pub(super) fn load_versions(ui: &AppWindow, bridge: &Bridge, index: i32) {
    let Some(kind) = kind_at(index) else {
        return;
    };
    let seq = with(|p| p.create_versions_seq.begin());
    let s = ui.global::<ServersState>();
    s.set_create_versions_loading(true);
    s.set_create_versions(model::<SharedString>(Vec::new()));
    s.set_create_version_index(-1);
    s.set_create_version_label("".into());
    glue::load_versions(bridge, &kind, ui.as_weak(), move |ui, result| {
        if !with(|p| p.create_versions_seq.accept(seq)) {
            return;
        }
        let s = ui.global::<ServersState>();
        s.set_create_versions_loading(false);
        match result {
            Ok(versions) => {
                let first = versions.first().cloned();
                s.set_create_version_index(if first.is_some() { 0 } else { -1 });
                s.set_create_version_label(first.unwrap_or_default().into());
                s.set_create_versions(model(
                    versions.into_iter().map(SharedString::from).collect(),
                ));
                s.set_create_version_error("".into());
            }
            Err(e) => s.set_create_version_error(e.message.into()),
        }
    });
}

/// Checks the form and starts the create task (`server_create`). The dialog stays open with the task's progress and
/// closes when the task is done.
pub(super) fn submit(ui: &AppWindow, bridge: &Bridge) {
    let s = ui.global::<ServersState>();
    let form = CreateForm {
        name: s.get_create_name().to_string(),
        kind: kind_at(s.get_create_kind_index()).unwrap_or_default(),
        mc_version: s.get_create_version_label().to_string(),
        port: s.get_create_port().to_string(),
        ram_mb: s.get_create_ram().to_string(),
        offline: s.get_create_offline(),
        eula: s.get_create_eula(),
    };
    clear_errors(ui);
    let args = match form.validate() {
        Ok(args) => args,
        Err(errors) => {
            show_errors(ui, &errors);
            return;
        }
    };
    s.set_create_error("".into());
    s.set_create_busy(true);
    s.set_create_progress(0.0);
    s.set_create_progress_text("Starting…".into());
    let b = bridge.clone();
    glue::call(
        bridge,
        "server_create",
        args,
        ui.as_weak(),
        move |ui, result| match result {
            Ok(task) => {
                let task_id = task["id"].as_str().unwrap_or("").to_string();
                if task_id.is_empty() {
                    fail(&ui, "The server could not be created.");
                    return;
                }
                // The task's first state is in the reply; later states come from its events.
                show_progress(&ui, &b, &task);
                let b2 = b.clone();
                follow_task(&b, &ui, task_id, move |ui, event| {
                    show_progress(&ui, &b2, &event)
                });
            }
            Err(e) => fail(&ui, &e.message),
        },
    );
}

fn fail(ui: &AppWindow, message: &str) {
    let s = ui.global::<ServersState>();
    s.set_create_busy(false);
    s.set_create_error(message.into());
}

/// One update of the create task: the bar while it runs; the dialog closes and the list reloads when it is done.
fn show_progress(ui: &AppWindow, bridge: &Bridge, event: &Value) {
    let s = ui.global::<ServersState>();
    match event["state"].as_str().unwrap_or("running") {
        "running" => {
            s.set_create_progress(event["progress"].as_f64().unwrap_or(0.0) as f32);
            s.set_create_progress_text(event["message"].as_str().unwrap_or("").into());
        }
        "done" => {
            s.set_create_busy(false);
            s.set_create_open(false);
            reload(ui, bridge);
        }
        _ => {
            s.set_create_busy(false);
            s.set_create_error(task_error(event, "The server could not be created.").into());
        }
    }
}
