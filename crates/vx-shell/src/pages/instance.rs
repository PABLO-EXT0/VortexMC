//! Instance pages in the screenshot tour: the overview and content tabs (InstanceState), then the
//! saves, diagnostics and settings tabs (InstanceMoreState). Fixtures come from the instance crates.
use super::model;
use super::route::RouteDispatch;
use super::tour;
use slint::{ComponentHandle, SharedString};
use vx_ui_instance::{ContentItem, Fixture, PageStatus};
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
    let s = ui.global::<InstanceState>();
    let m = &f.model;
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
    s.set_content_tab(f.content_tab.into());
    s.set_detail_mode(f.detail_mode.into());
    s.set_profile_menu_open(f.profile_menu_open);
    let list: &[ContentItem] = match f.content_tab {
        "resource-packs" => &m.resource_packs,
        "shaders" => &m.shaders,
        _ => &m.mods,
    };
    s.set_item_names(model(list.iter().map(|i| i.name.as_str().into()).collect()));
    s.set_item_details(model(
        list.iter()
            .map(|i| {
                format!("{} · {}", i.version, i.game_version)
                    .as_str()
                    .into()
            })
            .collect(),
    ));
    s.set_item_files(model(list.iter().map(|i| i.file.as_str().into()).collect()));
    s.set_item_ids(model(list.iter().map(|i| i.id.as_str().into()).collect()));
    s.set_item_enabled(model(list.iter().map(|i| i.enabled).collect()));
    if let Some(item) = &f.mod_detail {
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

pub fn attach(ui: &AppWindow, routes: &mut RouteDispatch) {
    let w = ui.as_weak();
    routes.add(move |route| {
        if route != "instance" {
            return;
        }
        if let Some(ui) = w.upgrade() {
            if let Some(state) = tour::state_for(&ui, route) {
                show(&ui, &state);
            }
        }
    });
}
