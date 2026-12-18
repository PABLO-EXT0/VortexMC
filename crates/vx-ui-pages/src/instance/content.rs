//! The content tabs of the instance page (Mods, Resource packs, Shaders): their lists, the row actions
//! (enable, add, remove, reveal, information) and the mod information panel. The lists are filled from the
//! cache (cache.rs), so a tab switch or a reload after an action makes no bridge call of its own.
use super::{open_instance_id, perform};
use crate::model;
use slint::{ComponentHandle, Image, Model, SharedString};
use std::cell::RefCell;
use vx_ui_bridge::Bridge;
use vx_ui_instance::{
    cache, filtered_items, ContentItem, InstanceIntent, InstanceViewModel, Pictures,
};
use vx_ui_instance_more::confirm;
use vx_ui_slint::{AppWindow, InstanceState, Nav};

pub const MODS: &str = "mods";
pub const RESOURCE_PACKS: &str = "resource-packs";
pub const SHADERS: &str = "shaders";

/// Rows the content list draws at once (content.slint shows three).
const WINDOW: usize = 3;

thread_local! {
    /// The instance the page showed last. Opening another one starts on its list, at the top.
    static OPENED: RefCell<String> = const { RefCell::new(String::new()) };
}

/// The rows of a content tab. Any other tab name shows the mods.
pub fn tab_items<'a>(m: &'a InstanceViewModel, tab: &str) -> &'a [ContentItem] {
    match tab {
        RESOURCE_PACKS => &m.resource_packs,
        SHADERS => &m.shaders,
        _ => &m.mods,
    }
}

/// The row whose file is `file`.
pub fn find_item<'a>(items: &'a [ContentItem], file: &str) -> Option<&'a ContentItem> {
    items.iter().find(|item| item.file == file)
}

/// The first visible row after a scroll, kept inside the list: never below 0 or past the last full window.
pub fn clamp_scroll(offset: i32, len: usize) -> i32 {
    let last = len.saturating_sub(WINDOW) as i32;
    offset.clamp(0, last)
}

/// "v1.4.2   /   1.21.4" for a row; a missing part is left out rather than shown blank.
pub fn item_detail(version: &str, game_version: &str) -> String {
    let version = if version.is_empty() {
        String::new()
    } else {
        format!("v{version}")
    };
    [version.as_str(), game_version]
        .into_iter()
        .filter(|part| !part.is_empty())
        .collect::<Vec<_>>()
        .join("   /   ")
}

/// The bridge call behind a row's enable switch. Shaders have one active pack, so turning one on selects it and
/// turning it off selects none (an empty pack id).
pub fn toggle_intent(
    tab: &str,
    horizon: bool,
    instance_id: String,
    item: &ContentItem,
    enabled: bool,
) -> Option<InstanceIntent> {
    Some(match (tab, horizon) {
        (MODS, true) => InstanceIntent::ToggleHorizonMod {
            instance_id,
            file: item.file.clone(),
            enabled,
        },
        (MODS, false) => InstanceIntent::ToggleMod {
            instance_id,
            path: item.file.clone(),
            enabled,
        },
        (RESOURCE_PACKS, _) => InstanceIntent::TogglePack {
            instance_id,
            pack: item.id.clone(),
            enabled,
        },
        (SHADERS, _) => InstanceIntent::SelectShader {
            instance_id,
            pack: if enabled {
                item.id.clone()
            } else {
                String::new()
            },
        },
        _ => return None,
    })
}

/// The bridge call that removes a row. Packs and shaders are removed by pack id.
pub fn remove_intent(
    tab: &str,
    horizon: bool,
    instance_id: String,
    item: &ContentItem,
) -> Option<InstanceIntent> {
    Some(match (tab, horizon) {
        (MODS, true) => InstanceIntent::RemoveHorizonMod {
            instance_id,
            file: item.file.clone(),
        },
        (MODS, false) => InstanceIntent::RemoveMod {
            instance_id,
            path: item.file.clone(),
        },
        (RESOURCE_PACKS | SHADERS, _) => InstanceIntent::RemovePack {
            instance_id,
            pack: item.id.clone(),
        },
        _ => return None,
    })
}

/// What the reveal button does: a Horizon mod's folder is revealed on its own; other rows open the instance folder.
pub fn reveal_intent(
    tab: &str,
    horizon: bool,
    instance_id: String,
    item: &ContentItem,
) -> InstanceIntent {
    if tab == MODS && horizon {
        InstanceIntent::RevealMod {
            instance_id,
            path: item.file.clone(),
        }
    } else {
        InstanceIntent::OpenInstanceFolder { instance_id }
    }
}

/// Where "Add" goes. Horizon mods take a file here; normal mods are added from Discover, which has no
/// file-based bridge call; packs and shaders take a file through the picker.
#[derive(Debug, PartialEq)]
pub enum AddAction {
    Perform(InstanceIntent),
    Discover,
}

pub fn add_action(tab: &str, horizon: bool, instance_id: String) -> AddAction {
    match (tab, horizon) {
        (RESOURCE_PACKS, _) => AddAction::Perform(InstanceIntent::AddPack {
            instance_id,
            kind: "resourcepack".into(),
        }),
        (SHADERS, _) => AddAction::Perform(InstanceIntent::AddPack {
            instance_id,
            kind: "shader".into(),
        }),
        (_, true) => AddAction::Perform(InstanceIntent::AddHorizonMod { instance_id }),
        _ => AddAction::Discover,
    }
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

#[cfg(test)]
mod tests {
    use super::*;

    fn item(id: &str, file: &str) -> ContentItem {
        ContentItem {
            id: id.into(),
            file: file.into(),
            name: "Name".into(),
            ..Default::default()
        }
    }

    #[test]
    fn scroll_stays_between_the_first_row_and_the_last_full_window() {
        assert_eq!(clamp_scroll(-2, 10), 0);
        assert_eq!(clamp_scroll(4, 10), 4);
        assert_eq!(clamp_scroll(9, 10), 7);
        assert_eq!(clamp_scroll(2, 2), 0);
        assert_eq!(clamp_scroll(1, 0), 0);
    }

    #[test]
    fn shaders_select_on_enable_and_select_none_on_disable() {
        let shader = item("shaderpacks/bloom.zip", "bloom.zip");
        assert_eq!(
            toggle_intent(SHADERS, false, "n".into(), &shader, true),
            Some(InstanceIntent::SelectShader {
                instance_id: "n".into(),
                pack: "shaderpacks/bloom.zip".into()
            })
        );
        assert_eq!(
            toggle_intent(SHADERS, false, "n".into(), &shader, false),
            Some(InstanceIntent::SelectShader {
                instance_id: "n".into(),
                pack: String::new()
            })
        );
    }

    #[test]
    fn packs_and_mods_send_their_own_identifiers() {
        let pack = item("resourcepacks/faithful.zip", "faithful.zip");
        assert_eq!(
            toggle_intent(RESOURCE_PACKS, true, "n".into(), &pack, false),
            Some(InstanceIntent::TogglePack {
                instance_id: "n".into(),
                pack: "resourcepacks/faithful.zip".into(),
                enabled: false
            })
        );
        assert_eq!(
            remove_intent(RESOURCE_PACKS, true, "n".into(), &pack),
            Some(InstanceIntent::RemovePack {
                instance_id: "n".into(),
                pack: "resourcepacks/faithful.zip".into()
            })
        );
        let horizon_mod = item("", "horizon/map.jar");
        assert_eq!(
            remove_intent(MODS, true, "n".into(), &horizon_mod),
            Some(InstanceIntent::RemoveHorizonMod {
                instance_id: "n".into(),
                file: "horizon/map.jar".into()
            })
        );
        assert_eq!(
            remove_intent(MODS, false, "n".into(), &horizon_mod),
            Some(InstanceIntent::RemoveMod {
                instance_id: "n".into(),
                path: "horizon/map.jar".into()
            })
        );
        assert_eq!(remove_intent("unknown", false, "n".into(), &pack), None);
    }

    #[test]
    fn reveal_of_a_horizon_mod_reveals_the_file_and_other_rows_open_the_folder() {
        let m = item("", "mods/a.jar");
        assert_eq!(
            reveal_intent(MODS, true, "n".into(), &m),
            InstanceIntent::RevealMod {
                instance_id: "n".into(),
                path: "mods/a.jar".into()
            }
        );
        assert_eq!(
            reveal_intent(SHADERS, false, "n".into(), &m),
            InstanceIntent::OpenInstanceFolder {
                instance_id: "n".into()
            }
        );
    }

    #[test]
    fn add_sends_each_tab_to_its_own_picker_and_normal_mods_to_discover() {
        assert_eq!(
            add_action(MODS, true, "n".into()),
            AddAction::Perform(InstanceIntent::AddHorizonMod {
                instance_id: "n".into()
            })
        );
        assert_eq!(add_action(MODS, false, "n".into()), AddAction::Discover);
        assert_eq!(
            add_action(SHADERS, false, "n".into()),
            AddAction::Perform(InstanceIntent::AddPack {
                instance_id: "n".into(),
                kind: "shader".into()
            })
        );
    }

    #[test]
    fn find_item_matches_the_file_and_item_detail_skips_missing_parts() {
        let items = vec![item("a", "a.jar"), item("b", "b.jar")];
        assert_eq!(find_item(&items, "b.jar").map(|i| i.id.as_str()), Some("b"));
        assert!(find_item(&items, "c.jar").is_none());
        assert_eq!(item_detail("1.2", "1.21"), "v1.2   /   1.21");
        assert_eq!(item_detail("", "1.21"), "1.21");
        assert_eq!(item_detail("", ""), "");
    }
}
