//! Wires Settings, LogViewer, Instance Detail, Trash, and Servers Slint pages on Android.
use crate::{
    library, AppWindow, ConsoleLine, HomeState, InstanceMoreState, InstanceState, LogViewerState,
    MoreRow, Nav, SavedServer, ServersState, SettingsMoreState, SettingsState, TrashRow,
    TrashState,
};
use serde::Deserialize;
use serde_json::json;
use slint::{Color, ComponentHandle, SharedString};
use std::cell::RefCell;

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default)]
pub struct LogsPayload {
    pub source: String,
    pub instance_id: String,
    pub game_state: String,
    pub lines: Vec<String>,
}

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default)]
pub struct DetailItemRow {
    pub file: String,
    pub name: String,
    pub detail: String,
    #[serde(default = "default_true")]
    pub enabled: bool,
}
fn default_true() -> bool {
    true
}

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default)]
pub struct InstanceDetailPayload {
    pub id: String,
    pub name: String,
    pub loader: String,
    pub version: String,
    pub is_horizon: bool,
    pub playtime: String,
    pub sessions: String,
    pub last_played: String,
    pub worlds_count: i32,
    pub shots_count: i32,
    pub mods: Vec<DetailItemRow>,
    pub resourcepacks: Vec<DetailItemRow>,
    pub shaderpacks: Vec<DetailItemRow>,
    pub datapacks: Vec<DetailItemRow>,
    pub worlds: Vec<DetailItemRow>,
    pub screenshots: Vec<DetailItemRow>,
}

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default)]
pub struct TrashItemPayload {
    pub id: String,
    pub title: String,
    pub subtitle: String,
    pub size_text: String,
    pub left_text: String,
    pub can_restore: bool,
    pub kind: String,
    pub kind_text: String,
    pub island: String,
    pub days: i32,
}

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default)]
pub struct TrashPayload {
    pub items: Vec<TrashItemPayload>,
    pub summary: String,
    pub keep_days: i32,
    pub count_all: i32,
    pub count_instances: i32,
}

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default)]
pub struct ServerPayload {
    pub id: String,
    pub name: String,
    pub address: String,
    pub status: String,
    pub ping: String,
}

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default)]
pub struct ServersPayload {
    pub saved: Vec<ServerPayload>,
}

thread_local! {
    static RAW_LOGS: RefCell<Vec<String>> = const { RefCell::new(Vec::new()) };
    static CURRENT_DETAIL: RefCell<Option<InstanceDetailPayload>> = const { RefCell::new(None) };
    static TRASH_CACHE: RefCell<Vec<TrashItemPayload>> = const { RefCell::new(Vec::new()) };
    static TRASH_FILTER: RefCell<String> = RefCell::new("all".to_owned());
    static TRASH_QUERY: RefCell<String> = const { RefCell::new(String::new()) };
    static PENDING_TRASH_CONFIRM: RefCell<String> = const { RefCell::new(String::new()) };
    static SERVERS_CACHE: RefCell<Vec<ServerPayload>> = const { RefCell::new(Vec::new()) };
}

pub fn setup(app: &AppWindow) {
    setup_settings(app);
    setup_logs(app);
    setup_instance_detail(app);
    setup_trash(app);
    setup_servers(app);
}

fn setup_settings(app: &AppWindow) {
    let settings = app.global::<SettingsState>();
    settings.set_state("ready".into());
    settings.set_wallpaper_state("ready".into());
    settings.set_wallpaper_selected("windmill-dusk".into());
    settings.set_wallpaper_ids(crate::model(vec![
        "windmill-dusk".into(),
        "aurora".into(),
        "lakeside".into(),
        "tropical-cove".into(),
    ]));
    settings.set_wallpaper_names(crate::model(vec![
        "Windmill Dusk".into(),
        "Aurora".into(),
        "Lakeside".into(),
        "Tropical Cove".into(),
    ]));
    settings.set_wallpaper_accents(crate::model(vec![
        Color::from_rgb_u8(255, 188, 121),
        Color::from_rgb_u8(120, 224, 198),
        Color::from_rgb_u8(138, 196, 255),
        Color::from_rgb_u8(255, 196, 118),
    ]));
    settings.set_wallpaper_builtin(crate::model(vec![true, true, true, true]));
    settings.set_preset_names(crate::model(vec!["Windmill Dusk".into()]));

    let more = app.global::<SettingsMoreState>();
    more.set_app_platform("Android · ARM64".into());
    more.set_app_version("0.3.8-dev".into());
    more.set_tray_supported(false);
    more.set_protections_active(true);
    more.set_update_status("Ready · Check updates".into());

    let weak = app.as_weak();
    settings.on_setting_changed(move |key, value| {
        let Some(app) = weak.upgrade() else { return };
        let s = app.global::<SettingsState>();
        let v = value.as_str();
        match key.as_str() {
            "motion.reduced" => {
                let on = v == "true";
                s.set_reduced_motion(on);
            }
            "motion.style" => {
                s.set_motion_style(value.clone());
            }
            "motion.lite" => s.set_lite(v == "true"),
            "theme.glass" => {
                if let Ok(n) = v.parse::<i32>() {
                    s.set_glass(n.clamp(20, 100));
                }
            }
            "theme.blur" => {
                if let Ok(n) = v.parse::<i32>() {
                    s.set_blur(n.clamp(0, 100));
                }
            }
            "theme.dimming" => {
                if let Ok(n) = v.parse::<i32>() {
                    s.set_dimming(n.clamp(0, 80));
                }
            }
            "theme.wallpaper" => {
                if let Some(idx) = crate::WALLPAPER_IDS.iter().position(|id| *id == v) {
                    crate::apply_wallpaper(&app, idx);
                }
            }
            "sound.enabled" => s.set_sound_enabled(v == "true"),
            "sound.volume" => {
                if let Ok(n) = v.parse::<i32>() {
                    s.set_sound_volume(n.clamp(0, 100));
                }
            }
            _ => {}
        }
    });

    let weak = app.as_weak();
    settings.on_action(move |act, _| {
        if act == "controls" {
            let id = weak
                .upgrade()
                .map(|a| a.global::<HomeState>().get_selected_id())
                .unwrap_or_default();
            library::send(json!({"op":"controls","id": id.as_str()}));
        } else if act == "check_updates" {
            library::send(json!({"op":"check_updates"}));
        }
    });

    let weak = app.as_weak();
    more.on_action_requested(move |act| {
        if act == "controls" {
            let id = weak
                .upgrade()
                .map(|a| a.global::<HomeState>().get_selected_id())
                .unwrap_or_default();
            library::send(json!({"op":"controls","id": id.as_str()}));
        } else if act == "check_updates" || act == "updates_check" {
            library::send(json!({"op":"check_updates"}));
        }
    });
}

fn setup_logs(app: &AppWindow) {
    let logs = app.global::<LogViewerState>();

    let weak = app.as_weak();
    logs.on_open_game(move |id, name| {
        if let Some(app) = weak.upgrade() {
            let l = app.global::<LogViewerState>();
            l.set_source("game".into());
            l.set_instance_id(id.clone());
            l.set_instance_name(name);
            l.set_open(true);
            l.set_status("Loading game logs…".into());
            library::send(json!({"op":"logs_fetch","source":"game","id": id.as_str()}));
        }
    });

    let weak = app.as_weak();
    logs.on_open_launcher(move || {
        if let Some(app) = weak.upgrade() {
            open_launcher_logs(&app);
        }
    });

    let weak = app.as_weak();
    logs.on_set_source(move |src| {
        if let Some(app) = weak.upgrade() {
            let l = app.global::<LogViewerState>();
            l.set_source(src.clone());
            let id = l.get_instance_id();
            library::send(json!({"op":"logs_fetch","source": src.as_str(),"id": id.as_str()}));
        }
    });

    let weak = app.as_weak();
    logs.on_filter_changed(move |q| {
        if let Some(app) = weak.upgrade() {
            app.global::<LogViewerState>().set_filter(q);
            render_logs(&app);
        }
    });

    let weak = app.as_weak();
    logs.on_refresh(move || {
        if let Some(app) = weak.upgrade() {
            let l = app.global::<LogViewerState>();
            let src = l.get_source();
            let id = l.get_instance_id();
            library::send(json!({"op":"logs_fetch","source": src.as_str(),"id": id.as_str()}));
        }
    });

    let weak = app.as_weak();
    logs.on_export(move || {
        if let Some(app) = weak.upgrade() {
            let joined = RAW_LOGS.with_borrow(|lines| lines.join("\n"));
            library::send(json!({"op":"logs_export","text": joined,"share": true}));
            app.global::<LogViewerState>()
                .set_status("Copied logs and opened share sheet".into());
        }
    });

    let weak = app.as_weak();
    logs.on_close(move || {
        if let Some(app) = weak.upgrade() {
            app.global::<LogViewerState>().set_open(false);
        }
    });
}

pub fn open_launcher_logs(app: &AppWindow) {
    let l = app.global::<LogViewerState>();
    l.set_source("launcher".into());
    l.set_open(true);
    l.set_status("Loading Android logcat…".into());
    library::send(json!({"op":"logs_fetch","source":"launcher"}));
}

pub fn open_crash_log(app: &AppWindow, instance_id: &str, text: &str) {
    let lines: Vec<String> = text.lines().map(ToOwned::to_owned).collect();
    RAW_LOGS.with_borrow_mut(|slot| *slot = lines);
    let l = app.global::<LogViewerState>();
    l.set_source("game".into());
    l.set_instance_id(instance_id.into());
    l.set_game_state("crashed".into());
    l.set_status("Showing latest crash log".into());
    l.set_open(true);
    render_logs(app);
}

pub fn apply_logs(app: &AppWindow, payload: LogsPayload) {
    RAW_LOGS.with_borrow_mut(|slot| *slot = payload.lines);
    let l = app.global::<LogViewerState>();
    if !payload.source.is_empty() {
        l.set_source(payload.source.into());
    }
    l.set_status("".into());
    render_logs(app);
}

fn render_logs(app: &AppWindow) {
    let l = app.global::<LogViewerState>();
    let q = l.get_filter().to_lowercase();
    let (filtered, total) = RAW_LOGS.with_borrow(|lines| {
        let total = lines.len() as i32;
        let out = lines
            .iter()
            .filter(|line| q.is_empty() || line.to_lowercase().contains(&q))
            .map(|line| {
                let lower = line.to_lowercase();
                let level = if lower.contains("error") || lower.contains("exception") || lower.contains("fatal") {
                    "error"
                } else if lower.contains("warn") {
                    "warn"
                } else {
                    "info"
                };
                ConsoleLine {
                    level: level.into(),
                    text: line.clone().into(),
                }
            })
            .collect::<Vec<_>>();
        (out, total)
    });
    l.set_total_lines(total);
    l.set_lines(crate::model(filtered));
}

pub fn request_instance_detail(app: &AppWindow, id: &str) {
    app.global::<InstanceState>().set_page_status("loading".into());
    app.global::<InstanceMoreState>().set_status("loading".into());
    library::send(json!({"op":"instance_detail","id": id}));
}

fn setup_instance_detail(app: &AppWindow) {
    let inst = app.global::<InstanceState>();
    let more = app.global::<InstanceMoreState>();

    let weak = app.as_weak();
    inst.on_navigate_content(move |tab| {
        if let Some(app) = weak.upgrade() {
            app.global::<InstanceState>().set_content_tab(tab);
            render_instance_detail(&app);
        }
    });

    let weak = app.as_weak();
    inst.on_toggle_item(move |file, _| {
        if let Some(app) = weak.upgrade() {
            let id = app.global::<Nav>().get_instance_id();
            let tab = app.global::<InstanceState>().get_content_tab();
            library::send(json!({
                "op":"instance_toggle_item","id": id.as_str(),"tab": tab.as_str(),"file": file.as_str()
            }));
        }
    });

    let weak = app.as_weak();
    inst.on_remove_item(move |file| {
        if let Some(app) = weak.upgrade() {
            let id = app.global::<Nav>().get_instance_id();
            let tab = app.global::<InstanceState>().get_content_tab();
            library::send(json!({
                "op":"instance_remove_item","id": id.as_str(),"tab": tab.as_str(),"file": file.as_str()
            }));
        }
    });

    let weak = app.as_weak();
    inst.on_launch(move || {
        if let Some(app) = weak.upgrade() {
            let id = app.global::<Nav>().get_instance_id();
            library::play(&app, id.as_str());
        }
    });

    inst.on_stop(|| library::send(json!({"op":"stop"})));

    let weak = app.as_weak();
    inst.on_open_folder(move || {
        if let Some(app) = weak.upgrade() {
            let id = app.global::<Nav>().get_instance_id();
            library::send(json!({"op":"controls","id": id.as_str()}));
        }
    });

    let weak = app.as_weak();
    inst.on_export_content(move || {
        if let Some(app) = weak.upgrade() {
            let id = app.global::<Nav>().get_instance_id();
            library::send(json!({"op":"backup_world","id": id.as_str()}));
        }
    });

    let weak = app.as_weak();
    inst.on_check_updates(move || {
        if let Some(app) = weak.upgrade() {
            let id = app.global::<Nav>().get_instance_id();
            let name = app.global::<InstanceState>().get_instance_name();
            app.global::<LogViewerState>()
                .invoke_open_game(id, name);
        }
    });

    let weak = app.as_weak();
    inst.on_retry(move || {
        if let Some(app) = weak.upgrade() {
            let id = app.global::<Nav>().get_instance_id();
            request_instance_detail(&app, id.as_str());
        }
    });

    let weak = app.as_weak();
    more.on_section_changed(move |sec| {
        if let Some(app) = weak.upgrade() {
            app.global::<InstanceMoreState>().set_section(sec);
            render_instance_more(&app);
        }
    });

    let weak = app.as_weak();
    more.on_header_action(move |sec| {
        if let Some(app) = weak.upgrade() {
            let id = app.global::<Nav>().get_instance_id();
            if sec == "Worlds" || sec == "Backups" {
                library::send(json!({"op":"backup_world","id": id.as_str()}));
            } else if sec == "Servers" {
                app.global::<Nav>().invoke_go("servers".into());
            } else {
                request_instance_detail(&app, id.as_str());
            }
        }
    });

    let weak = app.as_weak();
    more.on_row_action(move |sec, file| {
        if let Some(app) = weak.upgrade() {
            let id = app.global::<Nav>().get_instance_id();
            if sec == "Worlds" {
                library::send(json!({"op":"backup_world","id": id.as_str(),"world": file.as_str()}));
            }
        }
    });

    let weak = app.as_weak();
    more.on_row_menu_action(move |sec, file, action| {
        if let Some(app) = weak.upgrade() {
            let id = app.global::<Nav>().get_instance_id();
            if action == "Delete" {
                let tab = if sec == "Worlds" { "saves" } else { "screenshots" };
                library::send(json!({"op":"instance_remove_item","id": id.as_str(),"tab": tab,"file": file.as_str()}));
            } else if action == "Back up" {
                library::send(json!({"op":"backup_world","id": id.as_str()}));
            }
        }
    });

    let weak = app.as_weak();
    more.on_delete_instance(move || {
        if let Some(app) = weak.upgrade() {
            let id = app.global::<Nav>().get_instance_id();
            library::send(json!({"op":"trash_instance","id": id.as_str()}));
            app.global::<Nav>().invoke_go("instances".into());
        }
    });
}

pub fn apply_instance_detail(app: &AppWindow, detail: InstanceDetailPayload) {
    CURRENT_DETAIL.with_borrow_mut(|slot| *slot = Some(detail));
    render_instance_detail(app);
    render_instance_more(app);
}

fn render_instance_detail(app: &AppWindow) {
    CURRENT_DETAIL.with_borrow(|slot| {
        let Some(d) = slot.as_ref() else { return };
        let inst = app.global::<InstanceState>();
        let running = library::is_running(&d.id);
        inst.set_page_status("ready".into());
        inst.set_instance_name(d.name.clone().into());
        inst.set_subtitle(format!("{} · {}", d.loader, d.version).into());
        inst.set_minecraft_version(d.version.clone().into());
        inst.set_loader(d.loader.clone().into());
        inst.set_is_horizon(d.is_horizon);
        inst.set_playtime(d.playtime.clone().into());
        inst.set_sessions(d.sessions.clone().into());
        inst.set_last_played(d.last_played.clone().into());
        inst.set_worlds(d.worlds_count.to_string().into());
        inst.set_screenshots(d.shots_count.to_string().into());
        inst.set_mod_total(format!("{} installed", d.mods.len()).into());
        inst.set_play_kind(if running { "running" } else { "idle" }.into());
        inst.set_play_label(if running { "Return" } else { "Play" }.into());

        let tab = inst.get_content_tab();
        let list = match tab.as_str() {
            "packs" | "resourcepacks" => &d.resourcepacks,
            "shaders" | "shaderpacks" => &d.shaderpacks,
            "datapacks" => &d.datapacks,
            _ => &d.mods,
        };
        let names: Vec<SharedString> = list.iter().map(|r| r.name.clone().into()).collect();
        let details: Vec<SharedString> = list.iter().map(|r| r.detail.clone().into()).collect();
        let files: Vec<SharedString> = list.iter().map(|r| r.file.clone().into()).collect();
        let ids: Vec<SharedString> = list.iter().map(|r| r.file.clone().into()).collect();
        let enabled: Vec<bool> = list.iter().map(|r| r.enabled).collect();
        let warnings: Vec<SharedString> = list.iter().map(|_| SharedString::default()).collect();
        let switchable: Vec<bool> = list.iter().map(|_| false).collect();
        inst.set_item_names(crate::model(names));
        inst.set_item_details(crate::model(details));
        inst.set_item_files(crate::model(files));
        inst.set_item_ids(crate::model(ids));
        inst.set_item_enabled(crate::model(enabled));
        inst.set_item_warnings(crate::model(warnings.clone()));
        inst.set_item_warning_tones(crate::model(warnings.clone()));
        inst.set_item_warning_peers(crate::model(warnings.clone()));
        inst.set_item_warning_reasons(crate::model(warnings));
        inst.set_item_switchable(crate::model(switchable));
        inst.set_overview_worlds(crate::model(
            d.worlds.iter().take(4).map(to_more_row).collect(),
        ));
        inst.set_overview_shots(crate::model(
            d.screenshots.iter().take(4).map(to_more_row).collect(),
        ));
    });
}

fn render_instance_more(app: &AppWindow) {
    CURRENT_DETAIL.with_borrow(|slot| {
        let Some(d) = slot.as_ref() else { return };
        let more = app.global::<InstanceMoreState>();
        more.set_status("ready".into());
        more.set_instance_name(d.name.clone().into());
        more.set_backup_hint("Saves export to Downloads/VortexMC-Backups".into());
        let rows = match more.get_section().as_str() {
            "Screenshots" => d.screenshots.iter().map(to_more_row).collect(),
            "Worlds" => d.worlds.iter().map(to_more_row).collect(),
            _ => Vec::new(),
        };
        more.set_rows(crate::model(rows));
    });
}

fn to_more_row(item: &DetailItemRow) -> MoreRow {
    MoreRow {
        id: item.file.clone().into(),
        title: item.name.clone().into(),
        detail: item.detail.clone().into(),
        thumb: Default::default(),
        auto: false,
        motd: crate::model(Vec::new()),
        badge: SharedString::default(),
    }
}

fn setup_trash(app: &AppWindow) {
    let trash = app.global::<TrashState>();
    let weak = app.as_weak();
    trash.on_restore(move |id| {
        library::send(json!({"op":"trash_restore","id": id.as_str()}));
        if let Some(app) = weak.upgrade() {
            app.global::<TrashState>().set_busy(true);
        }
    });

    let weak = app.as_weak();
    trash.on_purge(move |id| {
        PENDING_TRASH_CONFIRM.with_borrow_mut(|slot| *slot = id.to_string());
        if let Some(app) = weak.upgrade() {
            let t = app.global::<TrashState>();
            t.set_confirm_title("Delete permanently?".into());
            t.set_confirm_message("This item cannot be recovered after permanent deletion.".into());
            t.set_confirm_label("Delete".into());
            t.set_confirm_open(true);
        }
    });

    let weak = app.as_weak();
    trash.on_empty(move || {
        PENDING_TRASH_CONFIRM.with_borrow_mut(|slot| *slot = "__ALL__".to_owned());
        if let Some(app) = weak.upgrade() {
            let t = app.global::<TrashState>();
            t.set_confirm_title("Empty Trash?".into());
            t.set_confirm_message("Permanently remove all trashed items on this device.".into());
            t.set_confirm_label("Empty".into());
            t.set_confirm_open(true);
        }
    });

    let weak = app.as_weak();
    trash.on_confirm_accepted(move || {
        let target = PENDING_TRASH_CONFIRM.with_borrow_mut(std::mem::take);
        if let Some(app) = weak.upgrade() {
            app.global::<TrashState>().set_confirm_open(false);
        }
        if target == "__ALL__" {
            library::send(json!({"op":"trash_empty"}));
        } else if !target.is_empty() {
            library::send(json!({"op":"trash_purge","id": target}));
        }
    });

    let weak = app.as_weak();
    trash.on_confirm_cancelled(move || {
        PENDING_TRASH_CONFIRM.with_borrow_mut(String::clear);
        if let Some(app) = weak.upgrade() {
            app.global::<TrashState>().set_confirm_open(false);
        }
    });

    let weak = app.as_weak();
    trash.on_filter_selected(move |kind| {
        TRASH_FILTER.with_borrow_mut(|slot| *slot = kind.to_string());
        if let Some(app) = weak.upgrade() {
            render_trash(&app);
        }
    });

    let weak = app.as_weak();
    trash.on_query_changed(move |q| {
        TRASH_QUERY.with_borrow_mut(|slot| *slot = q.to_lowercase());
        if let Some(app) = weak.upgrade() {
            render_trash(&app);
        }
    });
}

pub fn apply_trash(app: &AppWindow, payload: TrashPayload) {
    let t = app.global::<TrashState>();
    t.set_loaded(true);
    t.set_busy(false);
    t.set_summary(payload.summary.into());
    t.set_keep_days(payload.keep_days.max(1));
    t.set_count_all(payload.count_all);
    t.set_count_instances(payload.count_instances);
    TRASH_CACHE.with_borrow_mut(|slot| *slot = payload.items);
    render_trash(app);
}

fn render_trash(app: &AppWindow) {
    let kind = TRASH_FILTER.with_borrow(Clone::clone);
    let q = TRASH_QUERY.with_borrow(Clone::clone);
    let rows = TRASH_CACHE.with_borrow(|items| {
        items
            .iter()
            .filter(|i| {
                (kind == "all" || kind.is_empty() || i.kind == kind)
                    && (q.is_empty() || i.title.to_lowercase().contains(&q))
            })
            .map(|i| TrashRow {
                id: i.id.clone().into(),
                title: i.title.clone().into(),
                subtitle: i.subtitle.clone().into(),
                size_text: i.size_text.clone().into(),
                left_text: i.left_text.clone().into(),
                can_restore: i.can_restore,
                kind: i.kind.clone().into(),
                kind_text: i.kind_text.clone().into(),
                island: i.island.clone().into(),
                days: i.days,
            })
            .collect::<Vec<_>>()
    });
    let first = rows.first().cloned().unwrap_or_else(|| TrashRow {
        id: "".into(),
        title: "".into(),
        subtitle: "".into(),
        size_text: "".into(),
        left_text: "".into(),
        can_restore: false,
        kind: "".into(),
        kind_text: "".into(),
        island: "".into(),
        days: 0,
    });
    let t = app.global::<TrashState>();
    t.set_items(crate::model(rows));
    t.set_selected(first);
}

fn setup_servers(app: &AppWindow) {
    let s = app.global::<ServersState>();
    s.set_page_status("ready".into());

    s.on_refresh(|| library::send(json!({"op":"servers_ping"})));
    s.on_saved_ping(|| library::send(json!({"op":"servers_ping"})));
    s.on_saved_add(|name, addr| {
        library::send(json!({"op":"servers_add","name": name.as_str(),"address": addr.as_str()}));
    });
    s.on_saved_remove(|id| {
        library::send(json!({"op":"servers_remove","id": id.as_str()}));
    });
    s.on_join_requested(|addr, inst_id| {
        library::send(json!({"op":"servers_join","address": addr.as_str(),"id": inst_id.as_str()}));
    });

    let weak = app.as_weak();
    s.on_roster_changed(move || {
        if let Some(app) = weak.upgrade() {
            render_servers(&app);
        }
    });
}

pub fn sync_join_instances(app: &AppWindow) {
    let joins = library::java_join_instances();
    app.global::<ServersState>()
        .set_join_instances(crate::model(joins));
}

pub fn apply_servers(app: &AppWindow, payload: ServersPayload) {
    SERVERS_CACHE.with_borrow_mut(|slot| *slot = payload.saved);
    sync_join_instances(app);
    render_servers(app);
}

fn render_servers(app: &AppWindow) {
    let s = app.global::<ServersState>();
    let q = s.get_roster_query().to_lowercase();
    let filter = s.get_roster_filter();
    let mut rows = Vec::new();
    SERVERS_CACHE.with_borrow(|items| {
        for (idx, item) in items.iter().enumerate() {
            let status_lower = item.status.to_lowercase();
            let online = status_lower == "online";
            let ok_filter = match filter.as_str() {
                "Online" => online,
                "Offline" => status_lower == "offline",
                "Checking" => status_lower.contains("check"),
                _ => true,
            };
            let ok_q = q.is_empty()
                || item.name.to_lowercase().contains(&q)
                || item.address.to_lowercase().contains(&q);
            if ok_filter && ok_q {
                rows.push(SavedServer {
                    id: item.id.clone().into(),
                    name: item.name.clone().into(),
                    address: item.address.clone().into(),
                    motd: item.ping.clone().into(),
                    version: "Java".into(),
                    status: status_lower.into(),
                    online: if online { "1".into() } else { "".into() },
                    max: "".into(),
                    latency_ms: item
                        .ping
                        .split_whitespace()
                        .next()
                        .and_then(|v| v.parse().ok())
                        .unwrap_or(0),
                    bars: if online { 4 } else { 0 },
                    seed: idx as i32,
                });
            }
        }
    });
    s.set_page_status("ready".into());
    s.set_saved(crate::model(rows.clone()));
    s.set_saved_shown(crate::model(rows));
}
