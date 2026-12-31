//! Instance pages in the screenshot tour: the overview and content tabs (InstanceState), then the
//! saves, diagnostics and settings tabs (InstanceMoreState). Fixtures come from the instance crates.
use super::model;
use super::play_flow::{self, Base};
use super::route::RouteDispatch;
use super::tour;
use serde_json::{json, Value};
use slint::{ComponentHandle, SharedString};
use std::cell::Cell;
use vx_ui_bridge::Bridge;
use vx_ui_instance::{
    cache, display_label, ContentItem, Fixture, Health, InstanceController, InstanceIntent,
    InstanceViewModel, PageStatus, Pictures, ViewError,
};
use vx_ui_slint::{AppWindow, InstanceState, Nav};

mod content;
mod modpack;
mod versions;

use vx_ui_instance_more::{choices, confirm, horizon_controls, page as more, Tab};

thread_local! {
    /// Counts the overview loads started on the UI thread. Only the newest load may fill the page.
    static OVERVIEW_LOAD: Cell<u64> = const { Cell::new(0) };
}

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

/// A Play error on the Instance page shows in its action line.
fn page_notice(ui: &AppWindow, message: String) {
    ui.global::<InstanceState>().set_save_error(message.into());
}

/// Fills the Play button and the crash line from the Play flow, for the instance with this id.
fn show_play(ui: &AppWindow, id: &str) {
    let view = play_flow::remembered_view(id);
    let s = ui.global::<InstanceState>();
    s.set_play_label(play_flow::with_clock(id, &view.kind, view.label).into());
    s.set_play_kind(view.kind.into());
    s.set_crash_line(
        view.crash
            .as_ref()
            .map(|c| c.line.clone())
            .unwrap_or_default()
            .into(),
    );
    s.set_crash_has_fix(view.crash.as_ref().is_some_and(|c| c.has_fix));
}

/// Re-draw the Play button and the crash line of the open instance (after a game event).
pub(crate) fn refresh_play(ui: &AppWindow) {
    let id = open_instance_id(ui);
    show_play(ui, &id);
}

/// A task ended after a busy instance was shown: reload the open instance, so its Play button comes back.
pub(crate) fn refresh_busy(ui: &AppWindow, bridge: &Bridge) {
    if !open_instance_id(ui).is_empty() {
        show_live(ui, bridge);
    }
}

fn show_overview(ui: &AppWindow, f: &Fixture) {
    // Fixture pictures are bundled keys or empty paths, so nothing is read from disk here.
    apply_model(
        ui,
        &f.model,
        f.content_tab,
        f.detail_mode,
        f.profile_menu_open,
        f.mod_detail.as_ref(),
        &Pictures::decode(&f.model),
    );
}

/// Fills InstanceState from a view model. Fixtures and live bridge data both come through here.
/// `pictures` must come from `Pictures::decode` (on a worker for live data); this only wraps them.
fn apply_model(
    ui: &AppWindow,
    m: &InstanceViewModel,
    content_tab: &str,
    detail_mode: &str,
    profile_menu_open: bool,
    mod_detail: Option<&ContentItem>,
    pictures: &Pictures,
) {
    let s = ui.global::<InstanceState>();
    s.set_instance_name(m.name.as_str().into());
    s.set_subtitle(m.subtitle.as_str().into());
    s.set_playtime(m.playtime.as_str().into());
    s.set_sessions(m.sessions.as_str().into());
    s.set_worlds(m.worlds.as_str().into());
    s.set_screenshots(m.screenshots.as_str().into());
    s.set_mod_total(m.mods.len().to_string().into());
    s.set_minecraft_version(m.minecraft_version.as_str().into());
    s.set_loader(m.loader.as_str().into());
    s.set_instance_type(display_label(&m.instance_type).as_str().into());
    s.set_base_build(m.base_build.as_str().into());
    s.set_build_profile(m.build_profile.as_str().into());
    s.set_last_played(m.last_played.as_str().into());
    s.set_downloading(m.downloading);
    s.set_health_title(m.health_title.as_str().into());
    s.set_health_detail(m.health_detail.as_str().into());
    s.set_health_tone(m.health_tone.as_str().into());
    s.set_is_horizon(m.instance_type == "horizon");
    s.set_is_nightly(m.horizon_channel == "nightly");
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
    play_flow::remember(
        &m.instance_id,
        Base::new(
            &m.state,
            m.downloading,
            m.busy_task.as_deref(),
            m.health_tone == "error",
        ),
    );
    show_play(ui, &m.instance_id);
    s.set_cover(pictures.image(&m.cover));
    content::apply_list(ui, m, content_tab, pictures);
    versions::remember(m);
    if let Some(item) = mod_detail {
        content::apply_detail(ui, item, &m.base_build, pictures.image(&item.icon_path));
    }
}

/// Fills the whole page from a view model, keeping the open mod information when its item is still there.
fn show_model(ui: &AppWindow, m: &InstanceViewModel, pictures: &Pictures) {
    let tab = ui.global::<InstanceState>().get_content_tab().to_string();
    let detail = content::kept_detail(ui, m).cloned();
    let mode = if detail.is_some() {
        "mod-information"
    } else {
        "list"
    };
    apply_model(ui, m, &tab, mode, false, detail.as_ref(), pictures);
}

/// Fills the health line. It arrives after the page, from `load_health`.
fn apply_health(ui: &AppWindow, health: &Health) {
    let s = ui.global::<InstanceState>();
    s.set_health_title(health.title.as_str().into());
    s.set_health_detail(health.detail.as_str().into());
    s.set_health_tone(health.tone.as_str().into());
    s.set_health_finding_id(health.finding_id.as_str().into());
}

/// Shows one instance state. Returns false for a name this page does not know.
fn show(ui: &AppWindow, state: &str) -> bool {
    ui.global::<Nav>().set_instance_id(FIXTURE_ID.into());
    if let Some(f) = vx_ui_instance::load_fixture(state) {
        ui.global::<Nav>().set_instance_tab(f.selected_tab.into());
        show_overview(ui, &f);
        return true;
    }
    more::show_fixture(ui, state)
}

/// The instance id the Instances page opened. Empty when none is open.
pub(super) fn open_instance_id(ui: &AppWindow) -> String {
    ui.global::<Nav>().get_instance_id().to_string()
}

/// Shows the open instance and loads it from the bridge. A cached instance shows at once and the bridge
/// refreshes it behind the page; only an instance with no cached view shows "loading". A reply only fills the
/// page if it is still the newest load and the instance is still the one open, so a slow reply for an earlier
/// instance cannot overwrite the page. A failed refresh keeps the cached view and reports in `save-error`.
fn show_live(ui: &AppWindow, bridge: &Bridge) {
    let s = ui.global::<InstanceState>();
    s.set_save_error(SharedString::default());
    let id = open_instance_id(ui);
    if cache::with(&id, |_| ()).is_none() {
        // Another instance's worlds and screenshots must not show while this one loads.
        s.set_overview_worlds(model(Vec::new()));
        s.set_overview_shots(model(Vec::new()));
    }
    if id.is_empty() {
        s.set_page_status("failed".into());
        s.set_error_message("No instance is open.".into());
        return;
    }
    let had_view = cache::with(&id, |cached| {
        show_model(ui, &cached.model, &cached.pictures);
    })
    .is_some();
    if !had_view {
        s.set_page_status("loading".into());
        s.set_error_message(SharedString::default());
    }
    let load = OVERVIEW_LOAD.with(|c| {
        let n = c.get() + 1;
        c.set(n);
        n
    });
    let b = bridge.clone();
    let requested = id.clone();
    let pictures_requested = requested.clone();
    InstanceController::new(bridge.clone()).load_progressive(
        ui.as_weak(),
        id,
        move |ui, result, pictures| {
            if !is_current(&ui, load, &requested) {
                return;
            }
            match result {
                Ok(m) => {
                    show_model(&ui, &m, &pictures);
                    cache::store(&requested, m, pictures);
                    load_presets(&ui, &b);
                    load_overview_media(&ui, &b, &requested);
                    modpack::load(&ui, &b, &requested);
                    load_health(&ui, &b, load, &requested);
                }
                Err(ViewError::Backend(message)) if had_view => {
                    ui.global::<InstanceState>().set_save_error(message.into());
                }
                Err(ViewError::Backend(message)) => {
                    let s = ui.global::<InstanceState>();
                    s.set_page_status("failed".into());
                    s.set_error_message(message.into());
                }
            }
        },
        move |ui, pictures| {
            if is_current(&ui, load, &pictures_requested)
                && cache::set_pictures(&pictures_requested, pictures)
            {
                // Re-read the active tab and query after decoding. A user can switch/search while icons load.
                content::refresh(&ui);
            }
        },
    );
}

/// True while `load` is the newest load and `id` is still the open instance.
fn is_current(ui: &AppWindow, load: u64, id: &str) -> bool {
    OVERVIEW_LOAD.with(|c| c.get() == load) && open_instance_id(ui) == id
}

/// Fills the overview's first worlds and newest screenshots for the instance `id`. A reply only lands while `id` is
/// still the open instance, so a slow reply cannot show another instance's worlds.
fn load_overview_media(ui: &AppWindow, bridge: &Bridge, id: &str) {
    let owned = id.to_owned();
    vx_ui_instance_more::load_into(bridge, id, Tab::Worlds, ui.as_weak(), {
        let owned = owned.clone();
        move |ui, result| {
            if open_instance_id(&ui) != owned {
                return;
            }
            if let Ok(data) = result {
                let rows = &data.rows[..data.rows.len().min(3)];
                ui.global::<InstanceState>()
                    .set_overview_worlds(more::more_rows(rows));
            }
        }
    });
    vx_ui_instance_more::load_into(
        bridge,
        id,
        Tab::Screenshots,
        ui.as_weak(),
        move |ui, result| {
            if open_instance_id(&ui) != owned {
                return;
            }
            if let Ok(data) = result {
                let rows = &data.rows[..data.rows.len().min(4)];
                ui.global::<InstanceState>()
                    .set_overview_shots(more::more_rows(rows));
            }
        },
    );
}

/// Runs the health check for the instance `load` shows. Only the newest load may fill the health line.
fn load_health(ui: &AppWindow, bridge: &Bridge, load: u64, id: &str) {
    let id = id.to_owned();
    InstanceController::new(bridge.clone()).load_health(
        ui.as_weak(),
        id.clone(),
        move |ui, health| {
            if is_current(&ui, load, &id) {
                cache::set_health(&id, &health);
                apply_health(&ui, &health);
                content::refresh(&ui);
            }
        },
    );
}

/// Fills the appearance preset choices from the bridge (`list_appearance_presets`).
fn load_presets(ui: &AppWindow, bridge: &Bridge) {
    let w = ui.as_weak();
    choices::list_appearance_presets(bridge, move |result| {
        let pairs = result
            .map(|reply| choices::preset_pairs(&reply))
            .unwrap_or_default();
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
pub(super) fn perform(ui: &AppWindow, bridge: &Bridge, intent: InstanceIntent, reload: bool) {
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
            ui.global::<InstanceState>().set_save_error("".into());
            play_flow::play(&ui, &b, &instance_id, page_notice);
        }
    });
    let (w, b) = (ui.as_weak(), bridge.clone());
    s.on_stop(move || {
        if let Some(ui) = w.upgrade() {
            let instance_id = open_instance_id(&ui);
            play_flow::stop(&ui, &b, &instance_id, page_notice);
        }
    });
    let (w, b) = (ui.as_weak(), bridge.clone());
    s.on_play_world(move |folder| {
        if let Some(ui) = w.upgrade() {
            let instance_id = open_instance_id(&ui);
            play_flow::play_world(&ui, &b, &instance_id, folder.as_str(), page_notice);
        }
    });
    let (w, b) = (ui.as_weak(), bridge.clone());
    s.on_fix_crash(move || {
        if let Some(ui) = w.upgrade() {
            let instance_id = open_instance_id(&ui);
            play_flow::fix_crash(&ui, &b, &instance_id, page_notice);
        }
    });
    let (w, b) = (ui.as_weak(), bridge.clone());
    s.on_retry(move || {
        if let Some(ui) = w.upgrade() {
            show_live(&ui, &b);
        }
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
            let patch = json!({ "jvm_args": text.as_str().trim() });
            send_java_options(&ui, &b, id, patch, false);
        }
    });
}

/// Saves the JVM arguments. Risky arguments come back as `confirm_required`: the risk text goes to the
/// dialog, and only Confirm sends the same patch again, with `confirmed` set.
fn send_java_options(ui: &AppWindow, bridge: &Bridge, id: String, patch: Value, confirmed: bool) {
    let (w, b) = (ui.as_weak(), bridge.clone());
    let (again_id, again_patch) = (id.clone(), patch.clone());
    bridge.spawn(
        "update_instance",
        vec![json!(id), patch, json!(confirmed)],
        move |result| {
            vx_ui_core::upgrade_in_event_loop(w, move |ui| match result {
                Err(e) if e.code == "confirm_required" => {
                    let message = confirm::risk_message(&e.details);
                    confirm::ask(
                        &ui,
                        "Save these JVM arguments?",
                        &message,
                        "Save",
                        move |ui, b| send_java_options(ui, b, again_id, again_patch, true),
                    );
                }
                other => finish(&ui, &b, other.map_err(|e| e.message), true),
            });
        },
    );
}

pub fn attach(ui: &AppWindow, bridge: &Bridge, routes: &mut RouteDispatch) {
    wire_actions(ui, bridge);
    content::attach(ui, bridge);
    more::attach(ui, bridge, show_live);
    versions::attach(ui, bridge);
    modpack::attach(ui, bridge);
    horizon_controls::attach(
        ui,
        bridge,
        horizon_controls::Hooks {
            reload: show_live,
            call,
        },
    );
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
                None => {
                    content::opening(&ui, &open_instance_id(&ui));
                    show_live(&ui, &b);
                    let tab = ui.global::<Nav>().get_instance_tab().to_string();
                    more::open_tab(&ui, &b, &tab);
                }
            }
        }
    });
}
