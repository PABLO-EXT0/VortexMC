//! Instance Saves, Diagnostics and Settings tabs (InstanceMoreState). Live tabs read the bridge;
//! the screenshot tour shows the fixtures from vx-ui-instance_more.
use crate::saves_actions::{self, Steps};
use crate::{choices, confirm, Row, Tab, TabData};
use serde_json::{json, Value};
use slint::{ComponentHandle, Model, ModelRc, SharedString};
use std::cell::{Cell, RefCell};
use vx_core::events::Subscription;
use vx_ui_bridge::{ApiError, Bridge};
use vx_ui_core::model;
use vx_ui_slint::{AppWindow, InstanceMoreState, MoreRow, MotdSpan, Nav};

/// Thumbnails are drawn at 193x108; decode at 2x.
const THUMB_SIDE: u32 = 386;

const DELETE_FOR_GOOD: &str = "The file is removed from disk for good. This cannot be undone.";

const BACKUP_STEPS: Steps = Steps {
    busy: "Backing up…",
    done: "Backup saved. It is listed under Backups.",
    reload: "Backups",
};
const WORLD_BACKUP_STEPS: Steps = Steps {
    busy: "Backing up the world…",
    done: "Backup saved. It is listed under Backups.",
    reload: "",
};
const RESTORE_STEPS: Steps = Steps {
    busy: "Restoring…",
    done: "Restored. The copy is in Worlds, or in the instance list for a whole instance.",
    reload: "",
};

thread_local! {
    /// Counts the loads started on the UI thread. Only the newest load may fill the page.
    static LOAD: Cell<u64> = const { Cell::new(0) };
}

/// What to do once an action succeeds.
#[derive(Clone, Copy)]
enum After {
    Nothing,
    Reload(&'static str),
    Instances,
    /// The action starts a backend task: its result is followed (see saves_actions) and the list reloads at the end.
    Task(Steps),
}

/// The sub-tab a bridge-backed instance tab opens first. None for tabs without a Rust view.
fn default_section(tab: &str) -> Option<&'static str> {
    match tab {
        "saves" => Some("Worlds"),
        "diagnostics" => Some("Diagnostics"),
        "settings" => Some("Settings"),
        _ => None,
    }
}

fn tab_for(section: &str) -> Option<Tab> {
    match section {
        "Worlds" => Some(Tab::Worlds),
        "Screenshots" => Some(Tab::Screenshots),
        "Servers" => Some(Tab::Servers),
        "Backups" => Some(Tab::Backups),
        "Diagnostics" => Some(Tab::Diagnostics),
        "Settings" => Some(Tab::Settings),
        _ => None,
    }
}

fn more_rows(rows: &[Row]) -> ModelRc<MoreRow> {
    model(
        rows.iter()
            .map(|r| MoreRow {
                id: r.id.as_str().into(),
                title: r.title.as_str().into(),
                detail: r.detail.as_str().into(),
                thumb: vx_ui_instance::source_image(&r.thumb, THUMB_SIDE),
                auto: r.auto,
                motd: motd_model(&r.motd),
                badge: r.badge.as_str().into(),
            })
            .collect(),
    )
}

/// Fills the part of InstanceMoreState that `section` shows and marks the page ready.
fn apply(ui: &AppWindow, section: &str, data: &TabData) {
    let s = ui.global::<InstanceMoreState>();
    s.set_section(section.into());
    s.set_status("ready".into());
    match section {
        "Diagnostics" => {
            s.set_diagnostic_rows(more_rows(&data.diagnostics.findings));
            s.set_ignored_rows(more_rows(&data.diagnostics.ignored));
            s.set_summary(data.diagnostics.summary.as_str().into());
            s.set_last_check(data.diagnostics.last_check.as_str().into());
            s.set_checking(false);
        }
        "Settings" => {
            let cfg = &data.settings;
            let memory = cfg.memory_mb.to_string();
            // 0 means the game's default size: the fields stay empty and the page shows "Default".
            let dimension = |v: i64| if v > 0 { v.to_string() } else { String::new() };
            let (width, height) = (dimension(cfg.width), dimension(cfg.height));
            s.set_instance_name(cfg.name.as_str().into());
            s.set_memory_mb(memory.as_str().into());
            s.set_java_path(cfg.java_path.as_str().into());
            s.set_jvm_args(cfg.jvm_args.as_str().into());
            s.set_window_width(width.as_str().into());
            s.set_window_height(height.as_str().into());
            s.set_original_name(cfg.name.as_str().into());
            s.set_original_memory_mb(memory.as_str().into());
            s.set_original_java_path(cfg.java_path.as_str().into());
            s.set_original_jvm_args(cfg.jvm_args.as_str().into());
            s.set_appearance_id(cfg.appearance_preset.as_str().into());
            let label = appearance_label(&s, &cfg.appearance_preset);
            s.set_appearance_preset(label.as_str().into());
            s.set_original_appearance_preset(label.into());
            s.set_original_window_width(width.as_str().into());
            s.set_original_window_height(height.as_str().into());
        }
        _ => s.set_rows(more_rows(&data.rows)),
    }
}

/// The Settings dropdown label for a saved appearance preset id ("Automatic" for "" and unknown ids).
fn appearance_label(s: &InstanceMoreState, id: &str) -> String {
    let at = s.get_appearance_ids().iter().position(|v| v.as_str() == id);
    at.and_then(|i| s.get_appearance_options().row_data(i))
        .map_or_else(|| choices::AUTOMATIC.to_owned(), |label| label.to_string())
}

/// The preset id for a Settings dropdown label ("" for "Automatic").
fn appearance_id(s: &InstanceMoreState, label: &str) -> String {
    let at = s
        .get_appearance_options()
        .iter()
        .position(|v| v.as_str() == label);
    at.and_then(|i| s.get_appearance_ids().row_data(i))
        .map_or_else(String::new, |id| id.to_string())
}

fn strings(items: Vec<String>) -> ModelRc<SharedString> {
    model(items.into_iter().map(SharedString::from).collect())
}

/// Fills the Settings dropdowns: the appearance presets (ids and labels) and the Java paths.
fn load_setting_choices(ui: &AppWindow, bridge: &Bridge) {
    let w = ui.as_weak();
    choices::list_appearance_presets(bridge, move |result| {
        let pairs = result
            .map(|reply| choices::preset_pairs(&reply))
            .unwrap_or_default();
        vx_ui_core::upgrade_in_event_loop(w, move |ui| set_appearance_choices(&ui, &pairs));
    });
    let w = ui.as_weak();
    crate::list_java(bridge, move |result| {
        let options = result
            .map(|value| crate::java_options(&value))
            .unwrap_or_else(|_| vec![choices::AUTOMATIC.to_owned()]);
        vx_ui_core::upgrade_in_event_loop(w, move |ui| {
            ui.global::<InstanceMoreState>()
                .set_java_options(strings(options));
        });
    });
}

/// Puts the presets into the appearance dropdown. The saved preset is shown against them.
fn set_appearance_choices(ui: &AppWindow, pairs: &[(String, String)]) {
    let s = ui.global::<InstanceMoreState>();
    let ids = std::iter::once(String::new())
        .chain(pairs.iter().map(|p| p.0.clone()))
        .collect();
    s.set_appearance_ids(strings(ids));
    s.set_appearance_options(strings(choices::appearance_labels(pairs)));
    let label = appearance_label(&s, s.get_appearance_id().as_str());
    s.set_appearance_preset(label.as_str().into());
    s.set_original_appearance_preset(label.into());
}

/// The error text of a task that did not finish.
fn task_error(ended: &Value) -> String {
    ended["error"]
        .as_str()
        .map_or_else(|| "That did not finish.".to_owned(), str::to_owned)
}

/// Shows the task's progress line, then the done line (and reloads the list it changed) or the error.
fn start_task(ui: &AppWindow, bridge: &Bridge, result: &Value, steps: Steps) {
    let task = if result.get("task").is_some() {
        &result["task"]
    } else {
        result
    };
    saves_actions::set_notice(ui, steps.busy);
    saves_actions::follow(ui, bridge, task, move |ui, bridge, ended| {
        let s = ui.global::<InstanceMoreState>();
        if ended["state"].as_str() == Some("done") {
            saves_actions::set_notice(ui, steps.done);
            if !steps.reload.is_empty() && s.get_section() == steps.reload {
                load_section(ui, bridge, steps.reload);
            }
        } else {
            saves_actions::set_notice(ui, "");
            s.set_save_error(task_error(ended).into());
        }
    });
}

/// Screenshot tour only: shows the saves, diagnostics or settings state. False for other names.
pub fn show_fixture(ui: &AppWindow, state: &str) -> bool {
    // (tab, section, show ignored warnings)
    let (tab, section, ignored) = match state {
        "31-northstar-worlds" => ("saves", "Worlds", false),
        "32-northstar-screenshots" => ("saves", "Screenshots", false),
        "33-northstar-servers" => ("saves", "Servers", false),
        "34-northstar-backups" => ("saves", "Backups", false),
        "35-northstar-diagnostics" => ("diagnostics", "Diagnostics", false),
        "50-northstar-ignored-warnings" => ("diagnostics", "Diagnostics", true),
        "36-northstar-settings" => ("settings", "Settings", false),
        _ => return false,
    };
    let Some(data) = crate::fixture(state) else {
        return false;
    };
    ui.global::<Nav>().set_instance_tab(tab.into());
    apply(ui, section, &data);
    let s = ui.global::<InstanceMoreState>();
    s.set_show_ignored(ignored);
    if section == "Backups" {
        s.set_backup_hint(crate::backup_hint(crate::BackupPolicy::default()).into());
    }
    true
}

fn next_load() -> u64 {
    LOAD.with(|c| {
        let n = c.get() + 1;
        c.set(n);
        n
    })
}

fn is_newest(load: u64) -> bool {
    LOAD.with(|c| c.get() == load)
}

/// Loads one sub-tab of the open instance from the bridge and fills InstanceMoreState when it arrives.
pub(crate) fn load_section(ui: &AppWindow, bridge: &Bridge, section: &str) {
    let Some(tab) = tab_for(section) else { return };
    let s = ui.global::<InstanceMoreState>();
    s.set_section(section.into());
    let id = ui.global::<Nav>().get_instance_id().to_string();
    if id.is_empty() {
        s.set_status("error".into());
        return;
    }
    s.set_status("loading".into());
    if tab == Tab::Settings {
        load_setting_choices(ui, bridge);
    }
    let load = next_load();
    let section = section.to_owned();
    if tab == Tab::Backups {
        // The hint reads the world backup settings, so it can change without a new list.
        let w = ui.as_weak();
        crate::load_backup_policy(bridge, move |policy| {
            vx_ui_core::upgrade_in_event_loop(w, move |ui| {
                let hint = policy.map(crate::backup_hint).unwrap_or_default();
                ui.global::<InstanceMoreState>()
                    .set_backup_hint(hint.into());
            });
        });
    }
    let (ping_bridge, ping_id) = (bridge.clone(), id.clone());
    crate::load_into(bridge, &id, tab, ui.as_weak(), move |ui, result| {
        if !is_newest(load) {
            return;
        }
        match result {
            Ok(data) => {
                apply(&ui, &section, &data);
                if tab == Tab::Servers && !data.rows.is_empty() {
                    ping_rows(&ui, &ping_bridge, &ping_id, load);
                }
            }
            Err(_) => ui.global::<InstanceMoreState>().set_status("error".into()),
        }
    });
}

/// Pings the saved servers in the background, then fills each row's MOTD and version badge. Only the newest load may
/// fill the page, and a failed ping leaves the rows as they are.
fn ping_rows(ui: &AppWindow, bridge: &Bridge, id: &str, load: u64) {
    let w = ui.as_weak();
    crate::ping_servers(bridge, id, move |result| {
        let Ok(ping) = result else { return };
        vx_ui_core::upgrade_in_event_loop(w, move |ui| {
            if is_newest(load) {
                apply_pings(&ui, &ping);
            }
        });
    });
}

/// Puts ping results into the Servers rows, keeping every other field of each row.
fn apply_pings(ui: &AppWindow, ping: &Value) {
    let s = ui.global::<InstanceMoreState>();
    if s.get_section() != "Servers" {
        return;
    }
    let current: Vec<MoreRow> = s.get_rows().iter().collect();
    let mut rows: Vec<Row> = current
        .iter()
        .map(|r| Row {
            id: r.id.to_string(),
            title: r.title.to_string(),
            detail: r.detail.to_string(),
            ..Default::default()
        })
        .collect();
    crate::apply_server_pings(&mut rows, ping);
    let updated = current
        .into_iter()
        .zip(rows)
        .map(|(old, r)| MoreRow {
            detail: r.detail.as_str().into(),
            motd: motd_model(&r.motd),
            badge: r.badge.as_str().into(),
            ..old
        })
        .collect();
    s.set_rows(model(updated));
}

/// A MOTD run as a Slint span. The colour is #RRGGBB; anything malformed falls back to white.
fn motd_model(spans: &[crate::MotdSpan]) -> ModelRc<MotdSpan> {
    fn channel(hex: &str, at: usize) -> u8 {
        hex.get(at..at + 2)
            .and_then(|h| u8::from_str_radix(h, 16).ok())
            .unwrap_or(255)
    }
    model(
        spans
            .iter()
            .map(|s| MotdSpan {
                text: s.text.as_str().into(),
                color: slint::Color::from_rgb_u8(
                    channel(&s.color, 1),
                    channel(&s.color, 3),
                    channel(&s.color, 5),
                ),
                bold: s.bold,
                italic: s.italic,
            })
            .collect(),
    )
}

/// Live entry: opens the saves, diagnostics or settings tab the route named.
pub fn open_tab(ui: &AppWindow, bridge: &Bridge, tab: &str) {
    if let Some(section) = default_section(tab) {
        load_section(ui, bridge, section);
    }
}

/// Runs one action on the bridge and handles its result on the UI thread.
fn run<F>(ui: &AppWindow, bridge: &Bridge, after: After, start: F)
where
    F: FnOnce(&Bridge, Box<dyn FnOnce(Result<Value, ApiError>) + Send>),
{
    let (w, b) = (ui.as_weak(), bridge.clone());
    let done: Box<dyn FnOnce(Result<Value, ApiError>) + Send> = Box::new(move |result| {
        vx_ui_core::upgrade_in_event_loop(w, move |ui| finish(&ui, &b, after, result));
    });
    start(bridge, done);
}

fn finish(ui: &AppWindow, bridge: &Bridge, after: After, result: Result<Value, ApiError>) {
    let s = ui.global::<InstanceMoreState>();
    s.set_saving(false);
    s.set_checking(false);
    match result {
        Ok(value) => match after {
            After::Nothing => {}
            After::Reload(section) => load_section(ui, bridge, section),
            After::Instances => ui.global::<Nav>().invoke_go("instances".into()),
            After::Task(steps) => start_task(ui, bridge, &value, steps),
        },
        Err(e) => {
            saves_actions::set_notice(ui, "");
            s.set_save_error(e.message.into());
        }
    }
}

pub(crate) fn open_id(ui: &AppWindow) -> String {
    ui.global::<Nav>().get_instance_id().to_string()
}

/// The address of a server row (its detail line starts with the address).
fn server_address(ui: &AppWindow, row_id: &str) -> Option<String> {
    let rows = ui.global::<InstanceMoreState>().get_rows();
    rows.iter()
        .find(|r| r.id.as_str() == row_id)
        .map(|r| crate::server_address(r.detail.as_str()).to_owned())
}

fn header_action(ui: &AppWindow, bridge: &Bridge, section: &str) {
    let id = open_id(ui);
    match section {
        "Worlds" => run(ui, bridge, After::Nothing, |b, done| {
            b.spawn("open_instance_folder", vec![json!(id)], done)
        }),
        "Screenshots" => run(ui, bridge, After::Nothing, |b, done| {
            crate::open_screenshots_folder(b, &id, done)
        }),
        "Backups" => run(ui, bridge, After::Task(BACKUP_STEPS), |b, done| {
            crate::create_instance_backup(b, &id, done)
        }),
        // Adding a server needs a name and address form, which the page does not have yet.
        _ => {}
    }
}

fn row_action(ui: &AppWindow, bridge: &Bridge, section: &str, row: &str) {
    let id = open_id(ui);
    let row = row.to_owned();
    match section {
        "Worlds" => run(ui, bridge, After::Task(WORLD_BACKUP_STEPS), move |b, done| {
            crate::backup_world(b, &id, &row, done)
        }),
        "Screenshots" => run(ui, bridge, After::Nothing, move |b, done| {
            saves_actions::open_screenshot(b, &id, &row, done)
        }),
        "Servers" => {
            if let Some(address) = server_address(ui, &row) {
                join(ui, bridge, id, address, false);
            }
        }
        // Restoring swaps the current world for the backup, so it asks first.
        "Backups" => confirm::ask(
            ui,
            "Restore this backup?",
            "Your current world will be replaced with this backup. Anything played since then will be lost.",
            "Restore",
            move |ui, b| {
                run(ui, b, After::Task(RESTORE_STEPS), move |b, done| {
                    crate::restore_backup(b, &id, &row, done)
                })
            },
        ),
        _ => {}
    }
}

/// Launches the instance to join `address`, like the Play button: a health block asks "launch anyway?" first, and any
/// other failure shows in a dialog (this page has no notice line outside its Settings section).
fn join(ui: &AppWindow, bridge: &Bridge, id: String, address: String, confirmed: bool) {
    let w = ui.as_weak();
    let (retry_id, retry_address) = (id.clone(), address.clone());
    crate::join_server(bridge, &id, &address, confirmed, move |result| {
        vx_ui_core::upgrade_in_event_loop(w, move |ui| match result {
            Ok(_) => {}
            Err(e) => match vx_ui_core::play::parse_launch_error(&e) {
                vx_ui_core::play::LaunchFail::Blocked { title, message, .. } => {
                    confirm::ask(&ui, &title, &message, "Launch anyway", move |ui, b| {
                        join(ui, b, retry_id, retry_address, true)
                    })
                }
                vx_ui_core::play::LaunchFail::Message(text) => {
                    confirm::ask(&ui, "Could not join the server", &text, "OK", |_, _| {})
                }
            },
        });
    });
}

fn row_menu_action(ui: &AppWindow, bridge: &Bridge, section: &str, row: &str, action: &str) {
    let id = open_id(ui);
    let row = row.to_owned();
    match (section, action) {
        ("Worlds", "Open folder") => run(ui, bridge, After::Nothing, move |b, done| {
            crate::open_world_folder(b, &id, &row, done)
        }),
        ("Worlds", "Delete") => confirm::ask(
            ui,
            "Delete this world?",
            "The world is moved to the trash.",
            "Delete",
            move |ui, b| {
                run(ui, b, After::Reload("Worlds"), move |b, done| {
                    crate::delete_world(b, &id, &row, done)
                })
            },
        ),
        ("Screenshots", "Delete") => confirm::ask(
            ui,
            "Delete this screenshot?",
            DELETE_FOR_GOOD,
            "Delete",
            move |ui, b| {
                run(ui, b, After::Reload("Screenshots"), move |b, done| {
                    crate::delete_screenshot(b, &id, &row, done)
                })
            },
        ),
        ("Backups", "Open folder") => run(ui, bridge, After::Nothing, move |b, done| {
            crate::open_backups_folder(b, &id, done)
        }),
        ("Backups", "Delete") => confirm::ask(
            ui,
            "Delete this backup?",
            DELETE_FOR_GOOD,
            "Delete",
            move |ui, b| {
                run(ui, b, After::Reload("Backups"), move |b, done| {
                    crate::delete_backup(b, &id, &row, done)
                })
            },
        ),
        ("Screenshots", "Save as…") => run(ui, bridge, After::Nothing, move |b, done| {
            crate::save_screenshot(b, &id, &row, done)
        }),
        // Removing a server is not undone, so it asks first (the row is looked up by its index when confirmed).
        ("Servers", "Remove") => confirm::ask(
            ui,
            "Remove this server?",
            "The server is removed from this instance's server list.",
            "Remove",
            move |ui, b| {
                let index = row.parse::<i64>().unwrap_or(-1);
                run(ui, b, After::Reload("Servers"), move |b, done| {
                    crate::remove_server(b, &id, index, done)
                });
            },
        ),
        _ => {}
    }
}

thread_local! {
    /// The running "Verify game files" check: its `task` subscription (dropping it stops the updates) and the bridge
    /// that reloads Diagnostics once the check is done.
    static VERIFY: RefCell<Option<(Subscription, Bridge)>> = const { RefCell::new(None) };
}

/// Starts `repair_instance` (which re-checks and repairs the game files) and follows its task on the status line.
fn verify_game_files(ui: &AppWindow, bridge: &Bridge) {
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

fn save_settings(ui: &AppWindow, bridge: &Bridge, fields: [String; 6], appearance: String) {
    let id = open_id(ui);
    let [name, memory, java, args, width, height] = fields;
    let s = ui.global::<InstanceMoreState>();
    let mut patch = match crate::settings_patch(&name, &memory, &java, &args, &width, &height) {
        Ok(patch) => patch,
        Err(message) => {
            s.set_save_error(message.into());
            return;
        }
    };
    // Only a changed preset is sent, so a preset list that has not loaded can never clear the saved one.
    if appearance.as_str() != s.get_original_appearance_preset().as_str() {
        patch["appearance_preset"] = json!(appearance_id(&s, &appearance));
    }
    s.set_saving(true);
    s.set_save_error("".into());
    send_settings(ui, bridge, id, patch, false);
}

/// Sends the settings. A risky Java path or JVM argument comes back as `confirm_required`: its risk text
/// goes to the dialog, and only Confirm sends the same patch again, with `confirmed` set.
fn send_settings(ui: &AppWindow, bridge: &Bridge, id: String, patch: Value, confirmed: bool) {
    let (w, b) = (ui.as_weak(), bridge.clone());
    let (again_id, again_patch) = (id.clone(), patch.clone());
    crate::save_settings(bridge, &id, patch, confirmed, move |result| {
        vx_ui_core::upgrade_in_event_loop(w, move |ui| match result {
            Err(e) if e.code == "confirm_required" => {
                ui.global::<InstanceMoreState>().set_saving(false);
                let message = confirm::risk_message(&e.details);
                confirm::ask(
                    &ui,
                    "Save these risky changes?",
                    &message,
                    "Save",
                    move |ui, b| send_settings(ui, b, again_id, again_patch, true),
                );
            }
            other => {
                if other.is_ok() {
                    ui.global::<InstanceMoreState>().invoke_settings_saved();
                }
                finish(&ui, &b, After::Reload("Settings"), other)
            }
        });
    });
}

/// Wires the saves, diagnostics and settings callbacks of InstanceMoreState to the bridge. `reloaded` refreshes the
/// instance page (its header and cached view) after a Settings save lands.
pub fn attach(ui: &AppWindow, bridge: &Bridge, reloaded: fn(&AppWindow, &Bridge)) {
    confirm::attach(ui, bridge);
    let s = ui.global::<InstanceMoreState>();
    let (w, b) = (ui.as_weak(), bridge.clone());
    s.on_settings_saved(move || {
        if let Some(ui) = w.upgrade() {
            reloaded(&ui, &b);
        }
    });
    let (w, b) = (ui.as_weak(), bridge.clone());
    s.on_tab_changed(move |tab| {
        if let Some(ui) = w.upgrade() {
            open_tab(&ui, &b, &tab);
        }
    });
    let (w, b) = (ui.as_weak(), bridge.clone());
    s.on_section_changed(move |section| {
        if let Some(ui) = w.upgrade() {
            saves_actions::set_notice(&ui, "");
            load_section(&ui, &b, &section);
        }
    });
    let (w, b) = (ui.as_weak(), bridge.clone());
    s.on_retry(move || {
        if let Some(ui) = w.upgrade() {
            let section = ui.global::<InstanceMoreState>().get_section().to_string();
            load_section(&ui, &b, &section);
        }
    });
    let (w, b) = (ui.as_weak(), bridge.clone());
    s.on_header_action(move |section| {
        if let Some(ui) = w.upgrade() {
            header_action(&ui, &b, &section);
        }
    });
    let (w, b) = (ui.as_weak(), bridge.clone());
    s.on_row_action(move |section, row| {
        if let Some(ui) = w.upgrade() {
            row_action(&ui, &b, &section, &row);
        }
    });
    let (w, b) = (ui.as_weak(), bridge.clone());
    s.on_row_menu_action(move |section, row, action| {
        if let Some(ui) = w.upgrade() {
            row_menu_action(&ui, &b, &section, &row, &action);
        }
    });
    let (w, b) = (ui.as_weak(), bridge.clone());
    s.on_run_check(move || {
        if let Some(ui) = w.upgrade() {
            ui.global::<InstanceMoreState>().set_checking(true);
            let id = open_id(&ui);
            run(&ui, &b, After::Reload("Diagnostics"), move |b, done| {
                crate::run_check(b, &id, done)
            });
        }
    });
    let (w, b) = (ui.as_weak(), bridge.clone());
    s.on_verify_files(move || {
        if let Some(ui) = w.upgrade() {
            verify_game_files(&ui, &b);
        }
    });
    let (w, b) = (ui.as_weak(), bridge.clone());
    s.on_launch_safe_mode(move || {
        if let Some(ui) = w.upgrade() {
            let (id, w) = (open_id(&ui), ui.as_weak());
            crate::launch_safe_mode(&b, &id, move |result| {
                if let Err(e) = result {
                    vx_ui_core::upgrade_in_event_loop(w, move |ui| {
                        confirm::ask(
                            &ui,
                            "Could not start in safe mode",
                            &e.message,
                            "OK",
                            |_, _| {},
                        )
                    });
                }
            });
        }
    });
    let (w, b) = (ui.as_weak(), bridge.clone());
    s.on_ignore_warning(move |finding| {
        if let Some(ui) = w.upgrade() {
            let id = open_id(&ui);
            let finding = finding.to_string();
            run(&ui, &b, After::Reload("Diagnostics"), move |b, done| {
                crate::ignore_warning(b, &id, &finding, "", done)
            });
        }
    });
    let (w, b) = (ui.as_weak(), bridge.clone());
    s.on_restore_warning(move |finding| {
        if let Some(ui) = w.upgrade() {
            let id = open_id(&ui);
            let finding = finding.to_string();
            run(&ui, &b, After::Reload("Diagnostics"), move |b, done| {
                crate::restore_warning(b, &id, &finding, done)
            });
        }
    });
    let w = ui.as_weak();
    s.on_open_content(move |_finding| {
        if let Some(ui) = w.upgrade() {
            ui.global::<Nav>().set_instance_tab("content".into());
        }
    });
    let (w, b) = (ui.as_weak(), bridge.clone());
    s.on_save_settings(move |name, memory, java, args, width, height, appearance| {
        if let Some(ui) = w.upgrade() {
            save_settings(
                &ui,
                &b,
                [name, memory, java, args, width, height].map(|v| v.to_string()),
                appearance.to_string(),
            );
        }
    });
    let (w, b) = (ui.as_weak(), bridge.clone());
    s.on_cancel_settings(move || {
        if let Some(ui) = w.upgrade() {
            load_section(&ui, &b, "Settings");
        }
    });
    let w = ui.as_weak();
    s.on_dismiss_notice(move || {
        if let Some(ui) = w.upgrade() {
            let s = ui.global::<InstanceMoreState>();
            s.set_save_error("".into());
            s.set_notice("".into());
        }
    });
    let w = ui.as_weak();
    s.on_delete_instance(move || {
        if let Some(ui) = w.upgrade() {
            let id = open_id(&ui);
            confirm::ask(
                &ui,
                "Delete this instance?",
                "The instance, with its saves, mods and screenshots, is moved to the trash.",
                "Delete",
                move |ui, b| {
                    run(ui, b, After::Instances, move |b, done| {
                        crate::delete_instance_to_trash(b, &id, done)
                    })
                },
            );
        }
    });
}
