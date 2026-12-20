//! The detail view's actions: opening a server, its tabs, Start and Stop, the console line, the settings, delete,
//! and the EULA and link buttons.

use super::addons as addon_tab;
use super::{follow_task, refresh_status, show_console, show_detail, show_list, task_error, with};
use serde_json::{json, Value};
use slint::ComponentHandle;
use vx_ui_bridge::Bridge;
use vx_ui_servers::form::{message_for, SettingsForm};
use vx_ui_servers::glue;
use vx_ui_slint::{AppWindow, ServersState};

/// Opens a server on its console tab.
pub(super) fn open(ui: &AppWindow, bridge: &Bridge, id: String) {
    with(|p| {
        p.selected = id.clone();
        p.tab = "console".into();
        p.console.clear();
        p.cursor.switch(&id);
    });
    ui.global::<ServersState>().set_console_error("".into());
    show_detail(ui);
    show_console(ui);
    refresh_status(ui, bridge, id.clone());
    load_join(ui, bridge, id);
}

/// Switches the tab. Each tab loads what it shows when it opens.
pub(super) fn change_tab(ui: &AppWindow, bridge: &Bridge, tab: String) {
    let id = with(|p| {
        p.tab = tab.clone();
        p.console.clear();
        p.cursor.switch(&p.selected);
        p.selected.clone()
    });
    show_detail(ui);
    show_console(ui);
    match tab.as_str() {
        "addons" => addon_tab::load_installed(ui, bridge),
        "settings" => prefill_settings(ui),
        "join" => load_join(ui, bridge, id),
        _ => {}
    }
}

/// The address and the LAN addresses of a server (`server_join_address`).
fn load_join(ui: &AppWindow, bridge: &Bridge, id: String) {
    if id.is_empty() {
        return;
    }
    glue::call(
        bridge,
        "server_join_address",
        vec![json!(id)],
        ui.as_weak(),
        move |ui, result| {
            let Ok(reply) = result else {
                return;
            };
            let s = ui.global::<ServersState>();
            s.set_join_address(reply["address"].as_str().unwrap_or("").into());
            let lan: Vec<slint::SharedString> = reply["lan"]
                .as_array()
                .into_iter()
                .flatten()
                .filter_map(Value::as_str)
                .map(Into::into)
                .collect();
            s.set_join_lan(super::model(lan));
        },
    );
}

/// Start or Stop. The row shows the change at once; the status reads that follow say what really happened.
pub(super) fn start_or_stop(ui: &AppWindow, bridge: &Bridge, id: String, start: bool) {
    let method = if start { "server_start" } else { "server_stop" };
    with(|p| {
        if let Some(row) = p.row_mut(&id) {
            row.state = if start {
                vx_ui_servers::State::Starting
            } else {
                vx_ui_servers::State::Stopping
            };
        }
    });
    show_list(ui);
    show_detail(ui);
    ui.global::<ServersState>().set_notice("".into());
    let b = bridge.clone();
    glue::call(
        bridge,
        method,
        vec![json!(id.clone())],
        ui.as_weak(),
        move |ui, result| match result {
            Ok(task) => {
                let task_id = task["id"].as_str().unwrap_or("").to_string();
                // A start stays on Starting until its task ends: the session does not exist before then (BE-SRV-05).
                let pending = start && !task_id.is_empty();
                if !task_id.is_empty() {
                    let (b2, watched) = (b.clone(), id.clone());
                    follow_task(&b, &ui, task_id, move |ui, event| {
                        let state = event["state"].as_str().unwrap_or("running");
                        if state == "error" || state == "cancelled" {
                            let fallback = if start {
                                "The server did not start."
                            } else {
                                "The server did not stop."
                            };
                            let msg = task_error(&event, fallback);
                            ui.global::<ServersState>().set_notice(msg.into());
                        }
                        if state != "running" {
                            refresh_status(&ui, &b2, watched.clone());
                        }
                    });
                }
                if !pending {
                    refresh_status(&ui, &b, id);
                }
            }
            Err(e) => {
                ui.global::<ServersState>().set_notice(e.message.into());
                refresh_status(&ui, &b, id);
            }
        },
    );
}

/// Force-stops a running or stopping server (`server_kill`). Unlike `server_stop`, `server_kill` ends the process
/// immediately and returns the new status directly rather than a task id.
pub(super) fn kill(ui: &AppWindow, bridge: &Bridge, id: String) {
    if id.is_empty() {
        return;
    }
    with(|p| {
        if let Some(row) = p.row_mut(&id) {
            row.state = vx_ui_servers::State::Stopping;
        }
    });
    show_list(ui);
    show_detail(ui);
    ui.global::<ServersState>().set_notice("".into());
    let b = bridge.clone();
    glue::call(
        bridge,
        "server_kill",
        vec![json!(id.clone())],
        ui.as_weak(),
        move |ui, result| match result {
            Ok(status) => {
                let changed = with(|p| match p.row_mut(&id) {
                    Some(row) => {
                        row.apply_status(&status);
                        true
                    }
                    None => false,
                });
                if changed {
                    show_list(&ui);
                    show_detail(&ui);
                }
            }
            Err(e) => {
                ui.global::<ServersState>().set_notice(e.message.into());
                refresh_status(&ui, &b, id);
            }
        },
    );
}

/// One line to the server's console (`server_command`). The reply comes back through the console poll.
pub(super) fn send_command(ui: &AppWindow, bridge: &Bridge, line: String) {
    let id = with(|p| p.selected.clone());
    if id.is_empty() || line.trim().is_empty() {
        return;
    }
    let s = ui.global::<ServersState>();
    glue::call(
        bridge,
        "server_command",
        vec![json!(id), json!(line)],
        ui.as_weak(),
        move |ui, result| {
            let s = ui.global::<ServersState>();
            match result {
                Ok(_) => {
                    s.set_console_input("".into());
                    s.set_console_error("".into());
                }
                Err(e) => s.set_console_error(e.message.into()),
            }
        },
    );
    s.set_console_error("".into());
}

/// The settings tab's fields from the server's row. Blank MOTD and player limit keep what the server has.
pub(super) fn prefill_settings(ui: &AppWindow) {
    let row = with(|p| p.selected_row().cloned());
    let s = ui.global::<ServersState>();
    if let Some(row) = row {
        s.set_set_port(row.port.to_string().into());
        s.set_set_ram(row.ram_mb.to_string().into());
        s.set_set_offline(row.offline);
    }
    s.set_set_motd("".into());
    s.set_set_max_players("".into());
    s.set_set_port_error("".into());
    s.set_set_ram_error("".into());
    s.set_set_motd_error("".into());
    s.set_set_max_error("".into());
    s.set_settings_message("".into());
}

/// Checks the settings fields and saves them (`server_update_settings`). Refused while the server runs.
pub(super) fn save_settings(ui: &AppWindow, bridge: &Bridge) {
    let s = ui.global::<ServersState>();
    let id = with(|p| p.selected.clone());
    let form = SettingsForm {
        port: s.get_set_port().to_string(),
        ram_mb: s.get_set_ram().to_string(),
        offline: s.get_set_offline(),
        motd: s.get_set_motd().to_string(),
        max_players: s.get_set_max_players().to_string(),
    };
    prefill_errors(ui, &[]);
    let changes = match form.validate() {
        Ok(c) => c,
        Err(errors) => {
            prefill_errors(ui, &errors);
            s.set_settings_message("".into());
            return;
        }
    };
    glue::call(
        bridge,
        "server_update_settings",
        vec![json!(id.clone()), Value::Object(changes)],
        ui.as_weak(),
        move |ui, result| {
            let s = ui.global::<ServersState>();
            match result {
                Ok(manifest) => {
                    with(|p| {
                        if let Some(row) = p.row_mut(&id) {
                            row.port = manifest["port"]
                                .as_u64()
                                .and_then(|v| u16::try_from(v).ok())
                                .unwrap_or(row.port);
                            row.ram_mb = manifest["ram_mb"]
                                .as_u64()
                                .and_then(|v| u32::try_from(v).ok())
                                .unwrap_or(row.ram_mb);
                            row.offline = manifest["offline"].as_bool().unwrap_or(row.offline);
                        }
                    });
                    show_list(&ui);
                    show_detail(&ui);
                    prefill_settings(&ui);
                    s.set_settings_message(
                        "Saved. Start the server to use the new settings.".into(),
                    );
                }
                Err(e) => s.set_settings_message(e.message.into()),
            }
        },
    );
}

fn prefill_errors(ui: &AppWindow, errors: &[vx_ui_servers::FieldError]) {
    let s = ui.global::<ServersState>();
    s.set_set_port_error(message_for(errors, "port").into());
    s.set_set_ram_error(message_for(errors, "ram").into());
    s.set_set_motd_error(message_for(errors, "motd").into());
    s.set_set_max_error(message_for(errors, "max_players").into());
}

/// Accepts the Minecraft EULA for a server (`server_accept_eula`), which writes eula.txt.
pub(super) fn accept_eula(ui: &AppWindow, bridge: &Bridge, id: String) {
    let name = with(|p| p.selected_row().map(|r| r.name.clone()).unwrap_or_default());
    let b = bridge.clone();
    glue::call(
        bridge,
        "server_accept_eula",
        vec![json!(id)],
        ui.as_weak(),
        move |ui, result| {
            let s = ui.global::<ServersState>();
            match result {
                Ok(_) => {
                    s.set_notice(format!("The EULA is accepted for {name}.").into());
                    // re-read the list so the settings tab shows "EULA accepted" (UI-HSS-20)
                    super::reload(&ui, &b);
                }
                Err(e) => s.set_notice(e.message.into()),
            }
        },
    );
}

/// Deletes the selected server (`server_delete`) and returns to the list. Refused while it runs. The server moves to
/// the trash unless the dialog is in for-good mode; when the trash refuses it as too big (`trash_too_big`), the dialog
/// reopens in for-good mode.
pub(super) fn delete(ui: &AppWindow, bridge: &Bridge) {
    let s = ui.global::<ServersState>();
    let permanent = s.get_delete_permanent();
    s.set_delete_open(false);
    let (id, name) = with(|p| {
        (
            p.selected.clone(),
            p.selected_row().map(|r| r.name.clone()).unwrap_or_default(),
        )
    });
    if id.is_empty() {
        return;
    }
    glue::call(
        bridge,
        "server_delete",
        vec![json!(id.clone()), json!(permanent)],
        ui.as_weak(),
        move |ui, result| match result {
            Ok(_) => {
                with(|p| {
                    p.servers.retain(|r| r.id != id);
                    p.selected.clear();
                    p.cursor.switch("");
                });
                let s = ui.global::<ServersState>();
                let notice = if permanent {
                    format!("Deleted {name} for good.")
                } else {
                    format!("Moved {name} to the trash.")
                };
                s.set_notice(notice.into());
                show_list(&ui);
                show_detail(&ui);
            }
            Err(e) if e.code == "trash_too_big" && !permanent => {
                let s = ui.global::<ServersState>();
                s.set_delete_permanent(true);
                s.set_delete_open(true);
            }
            Err(e) => ui.global::<ServersState>().set_notice(e.message.into()),
        },
    );
}

/// Opens an external link (the EULA page). The link is one the person clicked, so the host prompt is not asked again.
pub(super) fn open_link(ui: &AppWindow, bridge: &Bridge, url: String) {
    glue::call(
        bridge,
        "open_content_page",
        vec![json!(url), json!(true)],
        ui.as_weak(),
        move |ui, result| {
            if let Err(e) = result {
                ui.global::<ServersState>()
                    .set_notice(format!("Could not open the link: {}", e.message).into());
            }
        },
    );
}
