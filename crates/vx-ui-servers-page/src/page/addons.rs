//! The Mods (Fabric) or Plugins (Paper, Purpur) tab: the installed add-ons, search, the versions of one project, and
//! install, switch on or off, and remove. The backend refuses every change while the server runs; the panel says so.

use super::model;
use super::{follow_task, task_error, with};
use serde_json::{json, Value};
use slint::{ComponentHandle, SharedString};
use vx_ui_bridge::Bridge;
use vx_ui_servers::addons::{
    install_message, installed_rows, search_hits, version_rows, AddonRow, SearchHit, VersionRow,
};
use vx_ui_servers::glue;
use vx_ui_slint::{AddonHit, AddonItem, AddonVersion, AppWindow, ServersState};

fn selected_id() -> String {
    with(|p| p.selected.clone())
}

fn item(row: &AddonRow) -> AddonItem {
    AddonItem {
        file_name: row.file_name.clone().into(),
        title: row.title.clone().into(),
        detail: row.detail().into(),
        enabled: row.enabled,
        missing: row.missing,
        project_id: row.project_id.clone().into(),
    }
}

fn hit(h: &SearchHit) -> AddonHit {
    let meta = if h.author.is_empty() {
        h.downloads_label()
    } else {
        format!("{}  ·  {}", h.author, h.downloads_label())
    };
    AddonHit {
        project_id: h.project_id.clone().into(),
        title: h.title.clone().into(),
        summary: h.summary.clone().into(),
        meta: meta.into(),
    }
}

fn version(v: &VersionRow) -> AddonVersion {
    AddonVersion {
        version_id: v.version_id.clone().into(),
        label: v.label().into(),
        downloadable: v.downloadable,
    }
}

fn message(ui: &AppWindow, text: impl Into<SharedString>) {
    ui.global::<ServersState>().set_addon_message(text.into());
}

/// Searches the project index for this server's game version (`server_addon_search`). The newest reply wins.
pub(super) fn search(ui: &AppWindow, bridge: &Bridge, query: String) {
    let id = selected_id();
    let query = query.trim().to_string();
    if id.is_empty() || query.is_empty() {
        return;
    }
    let seq = with(|p| p.search_seq.begin());
    let s = ui.global::<ServersState>();
    s.set_addon_status("searching".into());
    s.set_addon_message("".into());
    glue::call(
        bridge,
        "server_addon_search",
        vec![json!(id), json!(query), json!(0)],
        ui.as_weak(),
        move |ui, result| {
            if !with(|p| p.search_seq.accept(seq)) {
                return;
            }
            let s = ui.global::<ServersState>();
            match result {
                Ok(reply) => {
                    let hits = search_hits(&reply);
                    let status = if hits.is_empty() { "empty" } else { "ready" };
                    s.set_addon_hits(model(hits.iter().map(hit).collect()));
                    s.set_addon_status(status.into());
                    with(|p| p.hits = hits);
                }
                Err(e) => {
                    s.set_addon_status("error".into());
                    s.set_addon_message(e.message.into());
                }
            }
        },
    );
}

/// Reads the installed list (`server_addon_list`). A reply for a server the page has left is dropped.
pub(super) fn load_installed(ui: &AppWindow, bridge: &Bridge) {
    let id = selected_id();
    if id.is_empty() {
        return;
    }
    let wanted = id.clone();
    glue::call(
        bridge,
        "server_addon_list",
        vec![json!(id)],
        ui.as_weak(),
        move |ui, result| {
            if with(|p| p.selected != wanted) {
                return;
            }
            let s = ui.global::<ServersState>();
            match result {
                Ok(v) => {
                    s.set_addon_installed(model(installed_rows(&v).iter().map(item).collect()))
                }
                Err(e) => s.set_addon_message(e.message.into()),
            }
        },
    );
}

/// Installs a version of a project, or the newest one when `version` is "" (`server_addon_install`). The install runs
/// as a task; the list is read again when it is done.
pub(super) fn install(ui: &AppWindow, bridge: &Bridge, project: String, version: String) {
    let id = selected_id();
    if id.is_empty() {
        return;
    }
    let title = with(|p| {
        p.hits
            .iter()
            .find(|h| h.project_id == project)
            .map(|h| h.title.clone())
    })
    .unwrap_or_else(|| "the add-on".into());
    let s = ui.global::<ServersState>();
    s.set_addon_busy(true);
    s.set_addon_message("".into());
    let b = bridge.clone();
    glue::call(
        bridge,
        "server_addon_install",
        vec![json!(id), json!(project), json!(version)],
        ui.as_weak(),
        move |ui, result| match result {
            Ok(task) => {
                let task_id = task["id"].as_str().unwrap_or("").to_string();
                if task_id.is_empty() {
                    ui.global::<ServersState>().set_addon_busy(false);
                    return;
                }
                let b2 = b.clone();
                follow_task(&b, &ui, task_id, move |ui, event| {
                    let state = event["state"].as_str().unwrap_or("running");
                    if state == "running" {
                        return;
                    }
                    let s = ui.global::<ServersState>();
                    s.set_addon_busy(false);
                    if state == "done" {
                        // The task event does not carry what was replaced, so the message names only the add-on.
                        s.set_addon_message(install_message(&title, &Value::Null).into());
                        load_installed(&ui, &b2);
                    } else {
                        s.set_addon_message(
                            task_error(&event, "The add-on could not be installed.").into(),
                        );
                    }
                });
            }
            Err(e) => {
                let s = ui.global::<ServersState>();
                s.set_addon_busy(false);
                s.set_addon_message(e.message.into());
            }
        },
    );
}

/// Opens the versions of one project under the hits (`server_addon_versions`).
pub(super) fn open_versions(ui: &AppWindow, bridge: &Bridge, project: String, title: String) {
    let id = selected_id();
    if id.is_empty() {
        return;
    }
    let seq = with(|p| p.versions_seq.begin());
    let s = ui.global::<ServersState>();
    s.set_addon_versions_for(project.clone().into());
    s.set_addon_versions_title(title.into());
    s.set_addon_versions(model::<AddonVersion>(Vec::new()));
    glue::call(
        bridge,
        "server_addon_versions",
        vec![json!(id), json!(project)],
        ui.as_weak(),
        move |ui, result| {
            if !with(|p| p.versions_seq.accept(seq)) {
                return;
            }
            let s = ui.global::<ServersState>();
            match result {
                Ok(v) => {
                    s.set_addon_versions(model(version_rows(&v).iter().map(version).collect()))
                }
                Err(e) => s.set_addon_message(e.message.into()),
            }
        },
    );
}

/// Closes the versions and drops any version list still on its way.
pub(super) fn close_versions(ui: &AppWindow) {
    with(|p| p.versions_seq.invalidate());
    let s = ui.global::<ServersState>();
    s.set_addon_versions_for("".into());
    s.set_addon_versions(model::<AddonVersion>(Vec::new()));
}

/// Switches one add-on on or off (`server_addon_toggle`), then reads the list again.
pub(super) fn toggle(ui: &AppWindow, bridge: &Bridge, file: String, enabled: bool) {
    let id = selected_id();
    change(
        ui,
        bridge,
        "server_addon_toggle",
        vec![json!(id), json!(file), json!(enabled)],
    );
}

/// Removes one add-on file (`server_addon_remove`), then reads the list again.
pub(super) fn remove(ui: &AppWindow, bridge: &Bridge, file: String) {
    let id = selected_id();
    change(
        ui,
        bridge,
        "server_addon_remove",
        vec![json!(id), json!(file)],
    );
}

fn change(ui: &AppWindow, bridge: &Bridge, method: &str, args: Vec<Value>) {
    if selected_id().is_empty() {
        return;
    }
    let b = bridge.clone();
    glue::call(bridge, method, args, ui.as_weak(), move |ui, result| {
        // Read the list again on failure too, so a switch that could not change snaps back.
        if let Err(e) = result {
            message(&ui, e.message);
        }
        load_installed(&ui, &b);
    });
}
