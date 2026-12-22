//! Settings sections past the Settings page (Launcher to Usage). A normal run reads the bridge and
//! fills SettingsMoreState; the screenshot tour skips the bridge and fills the mockup copy instead.
//! Search and the audit filter run here on the UI thread, over the rows loaded last.
use crate::{apply_setting, run_action, view, SettingsMoreData, StorageReport};
use serde_json::{json, Value};
use slint::{ComponentHandle, ModelRc, SharedString};
use std::cell::{Cell, RefCell};
use view::Notice;
use vx_ui_bridge::{ApiError, Bridge};
use vx_ui_core::model;
use vx_ui_core::route::RouteDispatch;
use vx_ui_skin::tour;
use vx_ui_slint::{AppWindow, Nav, SettingsMoreState};

thread_local! {
    /// The data last applied, kept on the UI thread so search and filter need no bridge call.
    static DATA: RefCell<SettingsMoreData> = RefCell::new(SettingsMoreData::default());
    static AUDIT_QUERY: RefCell<String> = const { RefCell::new(String::new()) };
    /// Bumped by every reload or action. A result is applied only when no newer one started (BE-SHELL-10).
    static GENERATION: Cell<u64> = const { Cell::new(0) };
}

/// Start a new reload or action and return its generation.
fn next_generation() -> u64 {
    GENERATION.with(|g| {
        let next = g.get().wrapping_add(1);
        g.set(next);
        next
    })
}

fn strings(rows: Vec<String>) -> ModelRc<SharedString> {
    model(rows.into_iter().map(SharedString::from).collect())
}

/// "72.4 GB", "286 GB": the bridge's binary units with a trailing ".0" dropped.
fn size(bytes: u64) -> String {
    StorageReport::format_bytes(bytes).replace(".0 ", " ")
}

/// Re-read the sections, then show them.
fn reload(ui: &AppWindow, bridge: &Bridge) {
    let (b, w) = (bridge.clone(), ui.as_weak());
    let generation = next_generation();
    let spawned = std::thread::Builder::new()
        .name("vx-settings-more".into())
        .spawn(move || {
            let data = SettingsMoreData::load(&b);
            vx_ui_core::upgrade_in_event_loop(w, move |ui| {
                apply(&ui, generation, data, None, false);
            });
        });
    if spawned.is_err() {
        ui.global::<SettingsMoreState>()
            .set_notice("Could not load these settings.".into());
    }
}

/// Run one change or action off the UI thread, then re-read the sections and show the outcome.
/// An update check's answer goes to the Updates state; it is not fetched a second time (BE-SHELL-09).
fn run(
    ui: &AppWindow,
    bridge: &Bridge,
    name: String,
    action: impl FnOnce(&Bridge) -> Result<Option<Value>, ApiError> + Send + 'static,
) {
    let (b, w) = (bridge.clone(), ui.as_weak());
    let checking = name == "check_for_updates";
    let generation = next_generation();
    let spawned = std::thread::Builder::new()
        .name("vx-settings-action".into())
        .spawn(move || {
            let result = action(&b);
            let mut data = SettingsMoreData::load(&b);
            let notice = if checking {
                data.updates = match result {
                    Ok(answer) => answer.unwrap_or(Value::Null),
                    Err(e) => json!({"state": "error", "message": e.message}),
                };
                None
            } else {
                match result {
                    Ok(answer) => answer.and_then(|v| view::action_notice(&name, &v)),
                    Err(e) => Some(Notice {
                        text: e.message,
                        error: true,
                    }),
                }
            };
            vx_ui_core::upgrade_in_event_loop(w, move |ui| {
                apply(&ui, generation, data, notice, checking);
            });
        });
    if spawned.is_err() {
        let s = ui.global::<SettingsMoreState>();
        s.set_notice("Could not start that action.".into());
        s.set_notice_error(true);
        if checking {
            s.set_update_checking(false);
        }
    }
}

/// The Data folder row while a move runs: its progress, then "Restart now" (or the error as the page notice).
fn set_data_row(w: slint::Weak<AppWindow>, value: String, action: &'static str, notice: String) {
    vx_ui_core::upgrade_in_event_loop(w, move |ui| {
        let s = ui.global::<SettingsMoreState>();
        s.set_data_folder_value(value.into());
        s.set_data_folder_action(action.into());
        s.set_notice(notice.into());
    });
}

/// The entry of one background task in `list_tasks`.
fn task_entry(bridge: &Bridge, id: &str) -> Option<Value> {
    let list = bridge.call("list_tasks", vec![]).ok()?;
    list.as_array()?.iter().find(|t| t["id"] == id).cloned()
}

/// Choose a folder: the data moves in a task (`choose_data_folder` starts it). The row polls the task.
fn watch_data_move(ui: &AppWindow, bridge: &Bridge) {
    let (b, w) = (bridge.clone(), ui.as_weak());
    // The row goes back to this folder when the move ends or fails.
    let folder = DATA.with(|d| {
        d.borrow().data_folder["path"]
            .as_str()
            .unwrap_or("—")
            .to_owned()
    });
    let spawned = std::thread::Builder::new()
        .name("vx-data-move".into())
        .spawn(move || {
            let started = match run_action(&b, "choose_data_folder", None) {
                Ok(Some(v)) if v.get("task").is_some() => v,
                Ok(_) => return, // cancelled
                Err(e) => return set_data_row(w, folder, "choose_data_folder", e.message),
            };
            let id = started["task"]["id"]
                .as_str()
                .unwrap_or_default()
                .to_owned();
            loop {
                std::thread::sleep(std::time::Duration::from_millis(400));
                let Some(task) = task_entry(&b, &id) else {
                    return set_data_row(
                        w,
                        folder.clone(),
                        "choose_data_folder",
                        "Could not read the move's progress.".into(),
                    );
                };
                if !task["finished"].is_null() {
                    if task["state"] == "done" {
                        return set_data_row(w, "Restart now".into(), "restart_app", String::new());
                    }
                    let error = task["error"]
                        .as_str()
                        .unwrap_or("Could not move your data.")
                        .to_owned();
                    return set_data_row(w, folder.clone(), "choose_data_folder", error);
                }
                let pct = (task["progress"].as_f64().unwrap_or(0.0) * 100.0).round() as u32;
                set_data_row(w.clone(), format!("Moving… {pct}%"), "noop", String::new());
            }
        });
    if spawned.is_err() {
        ui.global::<SettingsMoreState>()
            .set_notice("Could not start that action.".into());
    }
}

/// What changed: the running version's notes fill the sheet. With no notes the page says so as its notice.
fn read_release_notes(ui: &AppWindow, bridge: &Bridge) {
    let (b, w) = (bridge.clone(), ui.as_weak());
    let spawned = std::thread::Builder::new()
        .name("vx-release-notes".into())
        .spawn(move || {
            let result = run_action(&b, "get_release_notes", None);
            vx_ui_core::upgrade_in_event_loop(w, move |ui| {
                let s = ui.global::<SettingsMoreState>();
                match result {
                    Ok(Some(notes)) if !notes.is_null() => show_release_notes(&ui, &notes),
                    Ok(answer) => {
                        let notice = view::action_notice(
                            "get_release_notes",
                            &answer.unwrap_or(Value::Null),
                        );
                        s.set_notice(notice.map_or_else(String::new, |n| n.text).into());
                        s.set_notice_error(false);
                    }
                    Err(e) => {
                        s.set_notice(e.message.into());
                        s.set_notice_error(true);
                    }
                }
            });
        });
    if spawned.is_err() {
        let s = ui.global::<SettingsMoreState>();
        s.set_notice("Could not start that action.".into());
        s.set_notice_error(true);
    }
}

/// The sheet's lines: a heading per section, then its items with a bullet.
fn show_release_notes(ui: &AppWindow, notes: &Value) {
    let (mut texts, mut heads) = (Vec::new(), Vec::new());
    for section in notes["sections"].as_array().into_iter().flatten() {
        if let Some(title) = section["title"].as_str().filter(|t| !t.is_empty()) {
            texts.push(title.to_owned());
            heads.push(true);
        }
        for item in section["items"].as_array().into_iter().flatten() {
            if let Some(line) = item.as_str() {
                texts.push(format!("• {line}"));
                heads.push(false);
            }
        }
    }
    let s = ui.global::<SettingsMoreState>();
    if texts.is_empty() {
        s.set_notice("No release notes for this version.".into());
        s.set_notice_error(false);
        return;
    }
    let version = notes["version"].as_str().unwrap_or("this version");
    s.set_release_version(format!("Version {version}").into());
    s.set_release_texts(strings(texts));
    s.set_release_heads(model(heads));
    s.set_notice("".into());
    s.set_release_open(true);
}

/// Show the sections. `checked` is true when an update check just finished, which ends its busy state.
/// A result from an older generation is dropped: the newest reload or action wins.
fn apply(
    ui: &AppWindow,
    generation: u64,
    mut data: SettingsMoreData,
    notice: Option<Notice>,
    checked: bool,
) {
    if generation != GENERATION.with(Cell::get) {
        if checked {
            // The check's answer is still kept, and its busy state ends.
            DATA.with(|d| d.borrow_mut().updates = data.updates.clone());
            show_update(ui, &data.updates, vx_core::now());
            ui.global::<SettingsMoreState>().set_update_checking(false);
        }
        return;
    }
    let now = vx_core::now();
    // A reload that did not check for updates keeps the last check's answer.
    if data.updates.is_null() {
        data.updates = DATA.with(|d| d.borrow().updates.clone());
    }
    let s = ui.global::<SettingsMoreState>();
    let cfg = &data.config;
    let flag = |key: &str, default: bool| {
        data.setting(key)
            .and_then(Value::as_bool)
            .unwrap_or(default)
    };
    let text = |key: &str, default: &str| {
        data.setting(key)
            .and_then(Value::as_str)
            .unwrap_or(default)
            .to_owned()
    };

    s.set_storage_used(size(data.storage.total).into());
    s.set_storage_free(
        data.storage
            .free
            .map_or_else(|| "—".to_owned(), size)
            .into(),
    );
    s.set_storage_fill(view::storage_fill_percent(&data.storage));
    // The row shows the folder the data is in. A move that finished waits for a restart: the row says so until then.
    let restart_due = data.data_folder["pending"].is_string();
    let folder = data.data_folder["path"].as_str().unwrap_or("—").to_owned();
    s.set_data_folder_value(if restart_due {
        "Restart now".into()
    } else {
        folder.into()
    });
    s.set_data_folder_action(
        if restart_due {
            "restart_app"
        } else {
            "choose_data_folder"
        }
        .into(),
    );
    s.set_trash_days(view::trash_days_text(cfg).into());
    s.set_trash_limit(view::trash_limit_text(cfg).into());
    s.set_cfg_auto_backups(view::auto_backups_on(cfg));
    s.set_backups_keep_auto(view::keep_auto_text(cfg).into());

    s.set_tray_supported(cfg!(windows));
    s.set_cfg_minimize(flag("launcher.minimize_on_launch", false));
    s.set_cfg_prefetch(flag("launcher.prefetch", true));
    s.set_cfg_tray(flag("launcher.tray", false));
    s.set_cfg_close_to_tray(flag("launcher.close_to_tray", false));
    s.set_cfg_discord_rpc(flag("launcher.discord_rpc", false));
    s.set_cfg_check_updates(flag("launcher.check_updates", true));
    s.set_launcher_discord_detail(text("launcher.discord_detail", "minimal").into());

    s.set_downloads_parallel(view::parallel_text(cfg).into());
    s.set_downloads_resume(text("downloads.resume", "ask").into());

    let runtimes = view::java_rows(data.java_runtimes());
    s.set_java_names(strings(runtimes.iter().map(|r| r.name.clone()).collect()));
    s.set_java_subs(strings(
        runtimes.iter().map(|r| r.subtitle.clone()).collect(),
    ));

    show_update(ui, &data.updates, now);
    s.set_app_platform(view::platform_label().into());
    // The bridge reports the version; the build's own version is the fallback so About never shows a dash.
    s.set_app_version(
        data.app["version"]
            .as_str()
            .unwrap_or(vx_core::release_info::VERSION)
            .into(),
    );
    s.set_protections_active(view::protections_active(&data.security));

    fill_audit(ui, data.audit_events(), now);

    let rows = view::usage_rows(&data.storage);
    let [instances, worlds, java, backups, screenshots, trash] = &rows[..] else {
        unreachable!("usage_rows always returns six rows")
    };
    s.set_usage_instances(instances.size.clone().into());
    s.set_usage_instances_fill(instances.fill);
    s.set_usage_worlds(worlds.size.clone().into());
    s.set_usage_worlds_fill(worlds.fill);
    s.set_usage_java(java.size.clone().into());
    s.set_usage_java_fill(java.fill);
    s.set_usage_backups(backups.size.clone().into());
    s.set_usage_backups_fill(backups.fill);
    s.set_usage_screenshots(screenshots.size.clone().into());
    s.set_usage_screenshots_fill(screenshots.fill);
    s.set_usage_trash(trash.size.clone().into());
    s.set_usage_trash_fill(trash.fill);

    // The action's own message wins; a read that failed is shown when there is none.
    let read_error = data.errors.first().map(|e| format!("Could not read {e}"));
    let shown = notice.unwrap_or_else(|| Notice {
        text: read_error.unwrap_or_default(),
        error: true,
    });
    s.set_notice(shown.text.into());
    s.set_notice_error(shown.error);
    if checked {
        s.set_update_checking(false);
    }

    DATA.with(|d| *d.borrow_mut() = data);
}

/// The Updates status line, from the last check's answer.
fn show_update(ui: &AppWindow, updates: &Value, now: f64) {
    let s = ui.global::<SettingsMoreState>();
    let update = view::update_view(updates, now);
    s.set_update_status(update.status.into());
    s.set_update_ok(update.ok);
    s.set_update_error(update.error);
    s.set_update_last_checked(update.last_checked.into());
}

/// Filter the audit rows with the search text and the chosen kind, both already on the page.
fn fill_audit(ui: &AppWindow, events: &[Value], now: f64) {
    let s = ui.global::<SettingsMoreState>();
    let query = AUDIT_QUERY.with(|q| q.borrow().clone());
    let rows = view::audit_rows(events, &query, &s.get_audit_kind(), now);
    s.set_audit_events(strings(rows.iter().map(|r| r.event.clone()).collect()));
    s.set_audit_times(strings(rows.iter().map(|r| r.time.clone()).collect()));
    let mut kinds = vec!["All events".to_owned()];
    kinds.extend(view::audit_kinds(events));
    s.set_audit_kinds(strings(kinds));
}

fn refilter_audit(ui: &AppWindow) {
    DATA.with(|d| fill_audit(ui, d.borrow().audit_events(), vx_core::now()));
}

/// The mockup's copy for the screenshot tour. The tour opens the section; this fills what it shows.
pub fn fill_tour(ui: &AppWindow) {
    let s = ui.global::<SettingsMoreState>();
    s.set_storage_used("72.4 GB".into());
    s.set_storage_free("286 GB".into());
    s.set_storage_fill(20.2);
    s.set_trash_days("30 days".into());
    s.set_trash_limit("5 GB".into());
    s.set_cfg_auto_backups(true);
    s.set_backups_keep_auto("3".into());
    s.set_cfg_minimize(true);
    s.set_cfg_prefetch(true);
    s.set_tray_supported(cfg!(windows));
    s.set_cfg_tray(true);
    s.set_cfg_close_to_tray(false);
    s.set_cfg_discord_rpc(true);
    s.set_cfg_check_updates(true);
    s.set_launcher_discord_detail("full".into());
    s.set_java_names(strings(vec!["OpenJDK 21".into(), "OpenJDK 17".into()]));
    s.set_java_subs(strings(vec![
        "Launcher  /  x86_64".into(),
        "System  /  x86_64".into(),
    ]));
    s.set_downloads_parallel("6".into());
    s.set_downloads_resume("ask".into());
    s.set_update_status("VortexMC is up to date".into());
    s.set_update_ok(true);
    s.set_update_error(false);
    s.set_update_last_checked("Today, 16:42".into());
    s.set_app_platform(view::platform_label().into());
    s.set_app_version(vx_core::release_info::VERSION.into());
    s.set_protections_active(true);
    s.set_audit_events(strings(vec![
        "Launched Northstar".into(),
        "Installed Sodium".into(),
        "Signed in".into(),
        "Changed Java path".into(),
        "Imported Meadowcraft".into(),
    ]));
    s.set_audit_times(strings(vec![
        "12 min ago".into(),
        "Yesterday".into(),
        "3 days ago".into(),
        "5 days ago".into(),
        "1 week ago".into(),
    ]));
    s.set_audit_kinds(strings(vec!["All events".into()]));
    s.set_usage_instances("41 GB".into());
    s.set_usage_worlds("13 GB".into());
    s.set_usage_java("7 GB".into());
    s.set_usage_backups("6 GB".into());
    s.set_usage_screenshots("4 GB".into());
    s.set_usage_trash("1.4 GB".into());
    s.set_usage_instances_fill(0.575);
    s.set_usage_worlds_fill(0.18);
    s.set_usage_java_fill(0.095);
    s.set_usage_backups_fill(0.081);
    s.set_usage_screenshots_fill(0.053);
    s.set_usage_trash_fill(0.016);
}

pub fn attach(ui: &AppWindow, bridge: &Bridge, routes: &mut RouteDispatch) {
    // The Trash page opens from Storage > Open trash; its controller lives in vx-ui-trash.
    vx_ui_trash::attach(ui, bridge, routes);
    let (b, w) = (bridge.clone(), ui.as_weak());
    routes.add(move |route| {
        if route != "settings" {
            return;
        }
        if let Some(ui) = w.upgrade() {
            if tour::state_for(&ui, route).is_none() {
                reload(&ui, &b);
            }
        }
    });

    let s = ui.global::<SettingsMoreState>();
    let (b, w) = (bridge.clone(), ui.as_weak());
    s.on_section_opened(move |name| {
        if let Some(ui) = w.upgrade() {
            // The What changed sheet belongs to the Updates section: any other section closes it.
            ui.global::<SettingsMoreState>().set_release_open(false);
            // The audit search box starts empty when the section opens, so the filter starts clear too (UI-HSS-15).
            if name.as_str() == "Audit log" {
                AUDIT_QUERY.with(|q| q.borrow_mut().clear());
                ui.global::<SettingsMoreState>()
                    .set_audit_kind("All events".into());
                refilter_audit(&ui);
            }
            // Settings never checks for updates on its own: only "Check now" fetches. Opening Updates
            // shows the last answer (or "not checked yet").
            reload(&ui, &b);
        }
    });

    let (b, w) = (bridge.clone(), ui.as_weak());
    s.on_setting_changed(move |key, value| {
        let Some(ui) = w.upgrade() else { return };
        let (key, value) = (key.to_string(), value.to_string());
        run(&ui, &b, String::new(), move |b| {
            apply_setting(b, &key, &value).map(|_| None)
        });
    });

    let (b, w) = (bridge.clone(), ui.as_weak());
    s.on_action_requested(move |name| {
        let Some(ui) = w.upgrade() else { return };
        let name = name.to_string();
        if name == "open_trash" {
            ui.global::<Nav>().invoke_go("trash".into());
            return;
        }
        if name == "choose_data_folder" {
            watch_data_move(&ui, &b);
            return;
        }
        if name == "get_release_notes" {
            read_release_notes(&ui, &b);
            return;
        }
        if name == "about_slint" {
            // The page opens the toolkit's site; the browser starts off the UI thread.
            let w = ui.as_weak();
            std::thread::spawn(move || {
                if let Err(e) = vx_core::osutil::open_url("https://slint.dev") {
                    vx_ui_core::upgrade_in_event_loop(w, move |ui| {
                        let s = ui.global::<SettingsMoreState>();
                        s.set_notice(e.message.into());
                        s.set_notice_error(true);
                    });
                }
            });
            return;
        }
        if name == "check_for_updates" {
            // One check at a time: a second press while one runs does nothing.
            let s = ui.global::<SettingsMoreState>();
            if s.get_update_checking() {
                return;
            }
            s.set_update_checking(true);
            s.set_update_status("Checking for updates…".into());
        }
        let action_name = name.clone();
        run(&ui, &b, name, move |b| run_action(b, &action_name, None));
    });

    let w = ui.as_weak();
    s.on_audit_search(move |query| {
        let Some(ui) = w.upgrade() else { return };
        AUDIT_QUERY.with(|q| *q.borrow_mut() = query.to_string());
        refilter_audit(&ui);
    });

    let w = ui.as_weak();
    s.on_audit_kind_selected(move |kind| {
        let Some(ui) = w.upgrade() else { return };
        ui.global::<SettingsMoreState>()
            .set_audit_kind(kind.clone());
        refilter_audit(&ui);
    });
}
