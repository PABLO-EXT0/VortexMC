//! The content tabs of the instance page (Mods, Resource packs, Shaders): their lists, the row actions
//! (enable, add, remove, reveal, information) and the mod information panel. The lists are filled from the
//! cache (cache.rs), so a tab switch or a reload after an action makes no bridge call of its own.
use super::{open_instance_id, perform};
use crate::model;
use slint::{ComponentHandle, Image, Model, SharedString};
use std::cell::RefCell;
use vx_ui_bridge::Bridge;
use vx_ui_instance::{
    add_action, cache, clamp_scroll, conflict_text, filtered_items, find_item, item_detail,
    remove_intent, reveal_intent, tab_items, toggle_intent, AddAction, ContentItem,
    InstanceViewModel, Pictures,
};
use vx_ui_instance_more::confirm;
use vx_ui_slint::{AppWindow, InstanceState, Nav};

thread_local! {
    /// The instance the page showed last. Opening another one starts on its list, at the top.
    static OPENED: RefCell<String> = const { RefCell::new(String::new()) };
}

/// The open instance's row for `file` on the shown tab, copied out of the cache.
fn shown_item(ui: &AppWindow, file: &str) -> Option<ContentItem> {
    let s = ui.global::<InstanceState>();
    let tab = s.get_content_tab().to_string();
    let id = open_instance_id(ui);
    cache::with(&id, |c| find_item(tab_items(&c.model, &tab), file).cloned()).flatten()
}

/// The mod information item to keep showing after a load: the open one, if it is still in the instance.
pub fn kept_detail<'a>(ui: &AppWindow, m: &'a InstanceViewModel) -> Option<&'a ContentItem> {
    let s = ui.global::<InstanceState>();
    if s.get_detail_mode() != "mod-information" {
        return None;
    }
    let tab = s.get_content_tab().to_string();
    find_item(tab_items(m, &tab), s.get_mod_file().as_str())
}

/// Called when the page opens an instance. Another instance than the last one starts on its list, at the top.
pub fn opening(ui: &AppWindow, id: &str) {
    let changed = OPENED.with(|o| {
        let mut o = o.borrow_mut();
        let changed = *o != id;
        if changed {
            *o = id.to_owned();
        }
        changed
    });
    if changed {
        let s = ui.global::<InstanceState>();
        s.set_detail_mode("list".into());
        s.set_item_scroll_offset(0);
    }
}

/// Fills the content list of `tab` from `m`: names, details, files, ids, switches and thumbnails.
/// The scroll offset is kept inside the new list. No bridge call.
pub fn apply_list(ui: &AppWindow, m: &InstanceViewModel, tab: &str, pictures: &Pictures) {
    let s = ui.global::<InstanceState>();
    let list = filtered_items(tab_items(m, tab), &s.get_item_query());
    s.set_item_scroll_offset(clamp_scroll(s.get_item_scroll_offset(), list.len()));
    s.set_item_names(model(list.iter().map(|i| i.name.as_str().into()).collect()));
    s.set_item_details(model(
        list.iter()
            .map(|i| item_detail(&i.version, &i.game_version).as_str().into())
            .collect(),
    ));
    s.set_item_files(model(list.iter().map(|i| i.file.as_str().into()).collect()));
    s.set_item_ids(model(list.iter().map(|i| i.id.as_str().into()).collect()));
    s.set_item_enabled(model(list.iter().map(|i| i.enabled).collect()));
    s.set_item_switchable(model(
        list.iter()
            .map(|item| vx_ui_instance::can_change_version(item))
            .collect(),
    ));
    s.set_item_thumbnails(model(
        list.iter().map(|i| pictures.image(&i.icon_path)).collect(),
    ));
    s.set_item_warnings(model(
        list.iter().map(|i| i.warning.as_str().into()).collect(),
    ));
    s.set_item_warning_tones(model(
        list.iter()
            .map(|i| i.warning_tone.as_str().into())
            .collect(),
    ));
    s.set_conflict_text(conflict_text(&m.mods).into());
}

/// Re-fills the open instance's list from the cache, on the tab shown. Used once the health check has
/// marked the mods, so their badges appear without a bridge call.
pub fn refresh(ui: &AppWindow) {
    let tab = ui.global::<InstanceState>().get_content_tab().to_string();
    if let Some(cached) = cache::get(&open_instance_id(ui)) {
        apply_list(ui, &cached.model, &tab, &cached.pictures);
    }
}

/// Fills the mod information panel from one row of the open instance.
pub fn apply_detail(ui: &AppWindow, item: &ContentItem, base_build: &str, icon: Image) {
    let s = ui.global::<InstanceState>();
    s.set_mod_name(item.name.as_str().into());
    s.set_mod_version(item.version.as_str().into());
    s.set_mod_file(item.file.as_str().into());
    s.set_mod_game_version(item.game_version.as_str().into());
    s.set_mod_build(base_build.into());
    s.set_mod_enabled(item.enabled);
    s.set_mod_icon(icon);
    s.set_mod_state("ready".into());
}

/// Shows another content tab from the cache. The list is re-filled at once; nothing is loaded.
fn navigate(ui: &AppWindow, tab: &str) {
    let s = ui.global::<InstanceState>();
    s.set_content_tab(tab.into());
    s.set_detail_mode("list".into());
    s.set_item_scroll_offset(0);
    if let Some(cached) = cache::get(&open_instance_id(ui)) {
        apply_list(ui, &cached.model, tab, &cached.pictures);
    }
}

fn scroll(ui: &AppWindow, offset: i32) {
    let s = ui.global::<InstanceState>();
    let len = s.get_item_names().row_count();
    s.set_item_scroll_offset(clamp_scroll(offset, len));
}

/// Turns one row on or off, then reloads the instance so its state is the backend's.
fn toggle(ui: &AppWindow, bridge: &Bridge, file: &str, enabled: bool) {
    let Some(item) = shown_item(ui, file) else {
        return;
    };
    let s = ui.global::<InstanceState>();
    let tab = s.get_content_tab().to_string();
    let Some(intent) = toggle_intent(
        &tab,
        s.get_is_horizon(),
        open_instance_id(ui),
        &item,
        enabled,
    ) else {
        return;
    };
    perform(ui, bridge, intent, true);
}

fn add(ui: &AppWindow, bridge: &Bridge) {
    let s = ui.global::<InstanceState>();
    let tab = s.get_content_tab().to_string();
    match add_action(&tab, s.get_is_horizon(), open_instance_id(ui)) {
        AddAction::Perform(intent) => perform(ui, bridge, intent, true),
        AddAction::Discover => ui.global::<Nav>().invoke_go("discover".into()),
    }
}

/// Asks before a removal. The item goes only when the person confirms; the information panel then goes back to
/// its list.
fn ask_remove(ui: &AppWindow, file: &str) {
    let Some(item) = shown_item(ui, file) else {
        return;
    };
    let s = ui.global::<InstanceState>();
    let tab = s.get_content_tab().to_string();
    let Some(intent) = remove_intent(&tab, s.get_is_horizon(), open_instance_id(ui), &item) else {
        return;
    };
    let name = if item.name.is_empty() {
        item.file.as_str()
    } else {
        item.name.as_str()
    };
    confirm::ask(
        ui,
        &format!("Remove {name}?"),
        "It is removed from this instance.",
        "Remove",
        move |ui, bridge| {
            ui.global::<InstanceState>().set_detail_mode("list".into());
            perform(ui, bridge, intent, true);
        },
    );
}

fn reveal(ui: &AppWindow, bridge: &Bridge, file: &str) {
    let Some(item) = shown_item(ui, file) else {
        return;
    };
    let s = ui.global::<InstanceState>();
    let tab = s.get_content_tab().to_string();
    let intent = reveal_intent(&tab, s.get_is_horizon(), open_instance_id(ui), &item);
    perform(ui, bridge, intent, false);
}

/// Opens the information panel for one row, filled from the cache.
fn show_information(ui: &AppWindow, file: &str) {
    let s = ui.global::<InstanceState>();
    let tab = s.get_content_tab().to_string();
    let found = cache::with(&open_instance_id(ui), |c| {
        let item = find_item(tab_items(&c.model, &tab), file)?.clone();
        let icon = c.pictures.image(&item.icon_path);
        Some((item, c.model.base_build.clone(), icon))
    })
    .flatten();
    let Some((item, base_build, icon)) = found else {
        return;
    };
    apply_detail(ui, &item, &base_build, icon);
    s.set_detail_mode("mod-information".into());
}

/// The information panel's file, for its own buttons.
fn detail_file(ui: &AppWindow) -> String {
    ui.global::<InstanceState>().get_mod_file().to_string()
}

fn show_list(ui: &AppWindow) {
    ui.global::<InstanceState>().set_detail_mode("list".into());
}

/// Runs a callback body with the window, when the window is still alive.
fn live(w: &slint::Weak<AppWindow>, body: impl FnOnce(AppWindow)) {
    if let Some(ui) = w.upgrade() {
        body(ui);
    }
}

/// Connects the content tab callbacks of InstanceState.
pub fn attach(ui: &AppWindow, bridge: &Bridge) {
    let s = ui.global::<InstanceState>();
    let (w, b) = (ui.as_weak(), bridge.clone());
    s.on_navigate_content(move |tab: SharedString| live(&w, |ui| navigate(&ui, tab.as_str())));
    let (w, b2) = (ui.as_weak(), b.clone());
    s.on_add_content(move || live(&w, |ui| add(&ui, &b2)));
    let (w, b2) = (ui.as_weak(), b.clone());
    s.on_toggle_item(move |file: SharedString, on| {
        live(&w, |ui| toggle(&ui, &b2, file.as_str(), on))
    });
    let w = ui.as_weak();
    s.on_remove_item(move |file: SharedString| live(&w, |ui| ask_remove(&ui, file.as_str())));
    let (w, b2) = (ui.as_weak(), b.clone());
    s.on_reveal_item(move |file: SharedString| live(&w, |ui| reveal(&ui, &b2, file.as_str())));
    let w = ui.as_weak();
    s.on_show_information(move |file: SharedString| {
        live(&w, |ui| show_information(&ui, file.as_str()))
    });
    let w = ui.as_weak();
    s.on_scroll_items(move |offset| live(&w, |ui| scroll(&ui, offset)));
    let w = ui.as_weak();
    s.on_search_items(move |_text: SharedString| {
        live(&w, |ui| {
            navigate(&ui, &ui.global::<InstanceState>().get_content_tab())
        })
    });
    let (w, b2) = (ui.as_weak(), b.clone());
    s.on_toggle_mod_information(move |on| live(&w, |ui| toggle(&ui, &b2, &detail_file(&ui), on)));
    let w = ui.as_weak();
    s.on_remove_mod_information(move || live(&w, |ui| ask_remove(&ui, &detail_file(&ui))));
    let (w, b2) = (ui.as_weak(), b);
    s.on_reveal_mod_information(move || live(&w, |ui| reveal(&ui, &b2, &detail_file(&ui))));
    let w = ui.as_weak();
    s.on_close_mod_information(move || live(&w, |ui| show_list(&ui)));
}
