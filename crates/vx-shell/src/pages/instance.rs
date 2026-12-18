//! Instance pages in the screenshot tour: the overview and content tabs (InstanceState), then the
//! saves, diagnostics and settings tabs (InstanceMoreState). Fixtures come from the instance crates.
use super::model;
use super::route::RouteDispatch;
use super::tour;
use serde_json::{json, Value};
use slint::{ComponentHandle, SharedString};
use vx_ui_bridge::Bridge;
use vx_ui_instance::{
    ContentItem, Fixture, InstanceController, InstanceIntent, InstanceViewModel, PageStatus,
    ViewError,
};
use vx_ui_instance_more::{self as more, Row, TabData};
use vx_ui_slint::{AppWindow, InstanceMoreState, InstanceState, MoreRow, Nav};

/// The Northstar fixture id; the tour's instance pages all show Northstar.
const FIXTURE_ID: &str = "fixture-northstar";

fn status_name(status: &PageStatus) -> &'static str {
    match status {
        PageStatus::Loading => "loading",
        PageStatus::Ready => "ready",
        PageStatus::Empty => "empty",
        PageStatus::Failed => "failed",
    }
}

fn show_overview(ui: &AppWindow, f: &Fixture) {
    apply_model(
        ui,
        &f.model,
        f.content_tab,
        f.detail_mode,
        f.profile_menu_open,
        f.mod_detail.as_ref(),
    );
}

/// Fills InstanceState from a view model. Fixtures and live bridge data both come through here.
fn apply_model(
    ui: &AppWindow,
    m: &InstanceViewModel,
    content_tab: &str,
    detail_mode: &str,
    profile_menu_open: bool,
    mod_detail: Option<&ContentItem>,
) {
    let s = ui.global::<InstanceState>();
    s.set_instance_name(m.name.as_str().into());
    s.set_subtitle(m.subtitle.as_str().into());
    s.set_playtime(m.playtime.as_str().into());
    s.set_sessions(m.sessions.as_str().into());
    s.set_worlds(m.worlds.as_str().into());
    s.set_screenshots(m.screenshots.as_str().into());
    s.set_minecraft_version(m.minecraft_version.as_str().into());
    s.set_loader(m.loader.as_str().into());
    s.set_instance_type(m.instance_type.as_str().into());
    s.set_base_build(m.base_build.as_str().into());
    s.set_build_profile(m.build_profile.as_str().into());
    s.set_last_played(m.last_played.as_str().into());
    s.set_health_title(m.health_title.as_str().into());
    s.set_health_detail(m.health_detail.as_str().into());
    s.set_health_tone(m.health_tone.as_str().into());
    s.set_is_horizon(m.instance_type == "horizon");
    s.set_page_status(status_name(&m.status).into());
    s.set_error_message(match m.status {
        PageStatus::Failed => m.health_title.as_str().into(),
        _ => SharedString::default(),
    });
    s.set_content_tab(content_tab.into());
    s.set_detail_mode(detail_mode.into());
    s.set_profile_menu_open(profile_menu_open);
    s.set_java_options(m.java_options.as_str().into());
    s.set_appearance_preset(m.appearance_preset.as_str().into());
    s.set_health_finding_id(m.health_finding_id.as_str().into());
    s.set_cover(if m.cover.is_empty() {
        slint::Image::default()
    } else {
        slint::Image::load_from_path(std::path::Path::new(&m.cover)).unwrap_or_default()
    });
    let list: &[ContentItem] = match content_tab {
        "resource-packs" => &m.resource_packs,
        "shaders" => &m.shaders,
        _ => &m.mods,
    };
    s.set_item_names(model(list.iter().map(|i| i.name.as_str().into()).collect()));
    s.set_item_details(model(
        list.iter()
            .map(|i| {
                format!("v{} / {}", i.version, i.game_version)
                    .as_str()
                    .into()
            })
            .collect(),
    ));
    s.set_item_files(model(list.iter().map(|i| i.file.as_str().into()).collect()));
    s.set_item_ids(model(list.iter().map(|i| i.id.as_str().into()).collect()));
    s.set_item_enabled(model(list.iter().map(|i| i.enabled).collect()));
    s.set_item_thumbnails(model(vx_ui_instance::load_thumbnails(list)));
    if let Some(item) = mod_detail {
        s.set_mod_name(item.name.as_str().into());
        s.set_mod_version(item.version.as_str().into());
        s.set_mod_file(item.file.as_str().into());
        s.set_mod_game_version(item.game_version.as_str().into());
        s.set_mod_build(m.base_build.as_str().into());
        s.set_mod_enabled(item.enabled);
        s.set_mod_state("ready".into());
    }
}

fn more_rows(rows: &[Row]) -> slint::ModelRc<MoreRow> {
    model(
        rows.iter()
            .map(|r| MoreRow {
                id: r.id.as_str().into(),
                title: r.title.as_str().into(),
                detail: r.detail.as_str().into(),
            })
            .collect(),
    )
}

fn show_more(ui: &AppWindow, tab: &str, section: &str, show_ignored: bool, data: &TabData) {
    ui.global::<Nav>().set_instance_tab(tab.into());
    let s = ui.global::<InstanceMoreState>();
    s.set_section(section.into());
    s.set_rows(more_rows(&data.rows));
    s.set_diagnostic_rows(more_rows(&data.diagnostics.findings));
    s.set_ignored_rows(more_rows(&data.diagnostics.ignored));
    s.set_summary(data.diagnostics.summary.as_str().into());
    s.set_last_check(data.diagnostics.last_check.as_str().into());
    s.set_show_ignored(show_ignored);
    s.set_status("ready".into());
    let cfg = &data.settings;
    let memory = cfg.memory_mb.to_string();
    let (width, height) = (cfg.width.to_string(), cfg.height.to_string());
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
    s.set_original_window_width(width.as_str().into());
    s.set_original_window_height(height.as_str().into());
}

/// Shows one instance state. Returns false for a name this page does not know.
fn show(ui: &AppWindow, state: &str) -> bool {
    ui.global::<Nav>().set_instance_id(FIXTURE_ID.into());
    if let Some(f) = vx_ui_instance::load_fixture(state) {
        ui.global::<Nav>().set_instance_tab(f.selected_tab.into());
        show_overview(ui, &f);
        return true;
    }
    // Saves, diagnostics and settings tabs: (tab, section, show ignored warnings).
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
    let Some(data) = more::fixture(state) else {
        return false;
    };
    show_more(ui, tab, section, ignored, &data);
    true
}

/// The instance id the Instances page opened. Empty when none is open.
fn open_instance_id(ui: &AppWindow) -> String {
    ui.global::<Nav>().get_instance_id().to_string()
}

/// Loads the open instance from the bridge and fills the overview and content tabs.
fn show_live(ui: &AppWindow, bridge: &Bridge) {
    let s = ui.global::<InstanceState>();
    s.set_save_error(SharedString::default());
    let id = open_instance_id(ui);
    if id.is_empty() {
        s.set_page_status("failed".into());
        s.set_error_message("No instance is open.".into());
        return;
    }
    s.set_page_status("loading".into());
    s.set_error_message(SharedString::default());
    let b = bridge.clone();
    InstanceController::new(bridge.clone()).load(
        ui.as_weak(),
        id,
        move |ui, result| match result {
            Ok(m) => {
                let tab = ui.global::<InstanceState>().get_content_tab().to_string();
                apply_model(&ui, &m, &tab, "list", false, None);
                load_presets(&ui, &b);
            }
            Err(ViewError::Backend(message)) => {
                let s = ui.global::<InstanceState>();
                s.set_page_status("failed".into());
                s.set_error_message(message.into());
            }
        },
    );
}

/// Fills the appearance preset choices from the bridge (`list_appearance_presets`).
fn load_presets(ui: &AppWindow, bridge: &Bridge) {
    let w = ui.as_weak();
    bridge.spawn("list_appearance_presets", vec![], move |result| {
        let presets = result
            .ok()
            .and_then(|v| v["data"]["presets"].as_array().cloned())
            .unwrap_or_default();
        let pairs: Vec<(String, String)> = presets
            .iter()
            .map(|p| {
                (
                    p["id"].as_str().unwrap_or_default().to_owned(),
                    p["name"].as_str().unwrap_or_default().to_owned(),
                )
            })
            .collect();
        vx_ui_core::upgrade_in_event_loop(w, move |ui| {
            let s = ui.global::<InstanceState>();
            let ids: Vec<SharedString> = pairs.iter().map(|p| p.0.as_str().into()).collect();
            let names: Vec<SharedString> = pairs.iter().map(|p| p.1.as_str().into()).collect();
            s.set_appearance_preset_ids(model(ids));
            s.set_appearance_preset_names(model(names));
        });
    });
}

/// After an action: reload on success, or show the bridge's message in `save-error`.
fn finish(ui: &AppWindow, bridge: &Bridge, result: Result<Value, String>, reload: bool) {
    match result {
        Ok(_) if reload => show_live(ui, bridge),
        Ok(_) => {}
        Err(message) => ui.global::<InstanceState>().set_save_error(message.into()),
    }
}

/// Runs one bridge method for the open instance and reports back on the UI thread.
fn call(ui: &AppWindow, bridge: &Bridge, method: &str, args: Vec<Value>, reload: bool) {
    let (w, b) = (ui.as_weak(), bridge.clone());
    bridge.spawn(method, args, move |result| {
        let result = result.map_err(|e| e.message);
        vx_ui_core::upgrade_in_event_loop(w, move |ui| finish(&ui, &b, result, reload));
    });
}

/// Runs a fixed instance intent (see vx-ui-instance) and reports back on the UI thread.
fn perform(ui: &AppWindow, bridge: &Bridge, intent: InstanceIntent, reload: bool) {
    let b = bridge.clone();
    InstanceController::new(bridge.clone()).perform(ui.as_weak(), intent, move |ui, result| {
        let result = result.map_err(|ViewError::Backend(m)| m);
        finish(&ui, &b, result, reload);
    });
}

/// Wires the overview and content actions of InstanceState to the bridge.
fn wire_actions(ui: &AppWindow, bridge: &Bridge) {
    let s = ui.global::<InstanceState>();
    let (w, b) = (ui.as_weak(), bridge.clone());
    s.on_launch(move || {
        if let Some(ui) = w.upgrade() {
            let instance_id = open_instance_id(&ui);
            perform(
                &ui,
                &b,
                InstanceIntent::Launch {
                    instance_id,
                    confirmed: false,
                },
                false,
            );
        }
    });
    let (w, b) = (ui.as_weak(), bridge.clone());
    s.on_retry(move || {
        if let Some(ui) = w.upgrade() {
            show_live(&ui, &b);
        }
    });
    let (w, b) = (ui.as_weak(), bridge.clone());
    s.on_toggle_item(move |path, enabled| {
        let Some(ui) = w.upgrade() else { return };
        let instance_id = open_instance_id(&ui);
        let s = ui.global::<InstanceState>();
        let path = path.to_string();
        let intent = match (s.get_content_tab().as_str(), s.get_is_horizon()) {
            ("mods", true) => InstanceIntent::ToggleHorizonMod {
                instance_id,
                file: path,
                enabled,
            },
            ("mods", false) => InstanceIntent::ToggleMod {
                instance_id,
                path,
                enabled,
            },
            ("resource-packs", _) => InstanceIntent::TogglePack {
                instance_id,
                pack: path,
                enabled,
            },
            _ => return,
        };
        perform(&ui, &b, intent, true);
    });
    let (w, b) = (ui.as_weak(), bridge.clone());
    s.on_open_folder(move || {
        if let Some(ui) = w.upgrade() {
            let instance_id = open_instance_id(&ui);
            perform(
                &ui,
                &b,
                InstanceIntent::OpenInstanceFolder { instance_id },
                false,
            );
        }
    });
    let (w, b) = (ui.as_weak(), bridge.clone());
    s.on_export_content(move || {
        if let Some(ui) = w.upgrade() {
            let instance_id = open_instance_id(&ui);
            perform(
                &ui,
                &b,
                InstanceIntent::ExportContent { instance_id },
                false,
            );
        }
    });
    let (w, b) = (ui.as_weak(), bridge.clone());
    s.on_check_updates(move || {
        if let Some(ui) = w.upgrade() {
            let instance_id = open_instance_id(&ui);
            let horizon = ui.global::<InstanceState>().get_is_horizon();
            perform(
                &ui,
                &b,
                InstanceIntent::CheckUpdates {
                    instance_id,
                    horizon,
                },
                true,
            );
        }
    });
    let (w, b) = (ui.as_weak(), bridge.clone());
    s.on_select_profile(move |profile| {
        if let Some(ui) = w.upgrade() {
            let instance_id = open_instance_id(&ui);
            let profile = profile.to_string();
            ui.global::<InstanceState>().set_profile_menu_open(false);
            perform(
                &ui,
                &b,
                InstanceIntent::SetBuildProfile {
                    instance_id,
                    profile,
                },
                true,
            );
        }
    });
    let (w, b) = (ui.as_weak(), bridge.clone());
    s.on_join_server(move |address| {
        if let Some(ui) = w.upgrade() {
            let id = open_instance_id(&ui);
            let args = vec![
                json!(id),
                json!(false),
                Value::Null,
                json!(address.as_str()),
            ];
            call(&ui, &b, "launch_instance", args, false);
        }
    });
    let (w, b) = (ui.as_weak(), bridge.clone());
    s.on_launch_safe_mode(move || {
        if let Some(ui) = w.upgrade() {
            let id = open_instance_id(&ui);
            call(&ui, &b, "launch_safe_mode", vec![json!(id)], false);
        }
    });
    let (w, b) = (ui.as_weak(), bridge.clone());
    s.on_open_finding_content(move |finding| {
        if let Some(ui) = w.upgrade() {
            let id = open_instance_id(&ui);
            call(
                &ui,
                &b,
                "open_finding_content",
                vec![json!(id), json!(finding.as_str())],
                false,
            );
        }
    });
    let (w, b) = (ui.as_weak(), bridge.clone());
    s.on_set_appearance_preset(move |preset| {
        if let Some(ui) = w.upgrade() {
            let id = open_instance_id(&ui);
            let patch = json!({ "appearance_preset": preset.as_str() });
            call(
                &ui,
                &b,
                "update_instance",
                vec![json!(id), patch, json!(false)],
                true,
            );
        }
    });
    let (w, b) = (ui.as_weak(), bridge.clone());
    s.on_save_java_options(move |text| {
        if let Some(ui) = w.upgrade() {
            let id = open_instance_id(&ui);
            let confirmed = !text.trim().is_empty();
            let patch = json!({ "jvm_args": text.as_str().trim() });
            call(
                &ui,
                &b,
                "update_instance",
                vec![json!(id), patch, json!(confirmed)],
                true,
            );
        }
    });
}

pub fn attach(ui: &AppWindow, bridge: &Bridge, routes: &mut RouteDispatch) {
    wire_actions(ui, bridge);
    let (w, b) = (ui.as_weak(), bridge.clone());
    routes.add(move |route| {
        if route != "instance" {
            return;
        }
        if let Some(ui) = w.upgrade() {
            match tour::state_for(&ui, route) {
                Some(state) => {
                    show(&ui, &state);
                }
                None => show_live(&ui, &b),
            }
        }
    });
}
