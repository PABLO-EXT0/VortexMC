//! New instance dialog controller crate. On open it fills the Minecraft version list and the copy-source
//! list, keeps the name hint in step with the choices, and creates (or copies) the instance on submit.
//! The dialog's Slint state lives in `vx-ui-slint/ui/host/new_instance.slint`.
use serde_json::{json, Value};
use slint::{ComponentHandle, SharedString};
use std::cell::RefCell;
use vx_ui_bridge::{ApiError, Bridge};
use vx_ui_core::{model, upgrade_in_event_loop};
use vx_ui_slint::{AppWindow, HomeState, Nav, NewInstanceState};

/// Loader keys for loader-index 1.. (index 0 is Vanilla, which has no loader).
const LOADER_KEYS: [&str; 5] = ["fabric", "quilt", "forge", "neoforge", "horizon"];

#[derive(Clone, Debug, PartialEq)]
struct Version {
    id: String,
    release: bool,
}

#[derive(Default)]
struct State {
    /// Every version the backend sent, newest first.
    versions: Vec<Version>,
    latest: Option<String>,
    /// The ids the version list shows, in the same order.
    visible: Vec<String>,
    /// (id, display name) of each existing instance, in the same order as the sources list.
    sources: Vec<(String, String)>,
}

thread_local! {
    static STATE: RefCell<State> = RefCell::new(State::default());
}

/// The versions the dialog offers: releases only unless snapshots are shown, and only those whose id contains the
/// search text. Order is kept.
fn visible_versions(all: &[Version], snapshots: bool, query: &str) -> Vec<String> {
    let query = query.trim().to_lowercase();
    all.iter()
        .filter(|v| snapshots || v.release)
        .filter(|v| query.is_empty() || v.id.to_lowercase().contains(&query))
        .map(|v| v.id.clone())
        .collect()
}

/// The row to select: `wanted` if it is still listed, else `latest`, else the first row. -1 when the list is empty.
fn pick_index(visible: &[String], wanted: Option<&str>, latest: Option<&str>) -> i32 {
    let find = |id: Option<&str>| id.and_then(|id| visible.iter().position(|v| v == id));
    find(wanted)
        .or_else(|| find(latest))
        .or(if visible.is_empty() { None } else { Some(0) })
        .map_or(-1, |i| i as i32)
}

/// The loader the dialog's loader-index stands for; "" for Vanilla or an unknown index.
fn loader_key(index: i32) -> &'static str {
    usize::try_from(index - 1)
        .ok()
        .and_then(|i| LOADER_KEYS.get(i))
        .copied()
        .unwrap_or("")
}

/// The loader names the island picker reads, in loader-index order.
const LOADER_NAMES: [&str; 6] = ["vanilla", "fabric", "quilt", "forge", "neoforge", "horizon"];

/// The island the dialog shows. A copy shows the island of its source; a new instance shows the design its name and
/// loader get (the pick a library makes), or "fresh" until a name is typed. Import has no island yet.
fn preview_key(mode: i32, source_id: Option<String>, name: &str, loader_index: i32) -> String {
    if mode == 2 {
        return "fresh".to_string();
    }
    if mode == 1 {
        return source_id.map_or_else(|| "fresh".to_string(), |id| format!("@{id}"));
    }
    let name = name.trim();
    if name.is_empty() {
        return "fresh".to_string();
    }
    let loader = usize::try_from(loader_index)
        .ok()
        .and_then(|i| LOADER_NAMES.get(i))
        .copied()
        .unwrap_or("vanilla");
    let (design, variant) = vx_world::pick::library(&[vx_world::pick::Row {
        name,
        loader,
        ..Default::default()
    }])[0];
    format!("{design}~{variant}")
}

/// The `create_instance` spec. An empty name lets the backend pick its default. Horizon is a kind of instance, not a
/// loader, and brings its own Minecraft version; every other choice needs one, so `None` without it. `native` picks the
/// Horizon channel and means nothing to the other choices.
pub fn create_spec(
    name: &str,
    mc_version: Option<&str>,
    loader_index: i32,
    native: bool,
) -> Option<Value> {
    match loader_key(loader_index) {
        "horizon" => {
            let channel = if native { "native" } else { "nightly" };
            Some(json!({"type": "horizon", "name": name, "channel": channel}))
        }
        loader => Some(json!({"name": name, "mc_version": mc_version?, "loader": loader})),
    }
}

/// The name field's placeholder: the Minecraft version for a new instance, "<source> (copy)" for a copy.
fn name_hint(copy: bool, version: Option<&str>, source_name: Option<&str>) -> String {
    if copy {
        source_name
            .map(|n| format!("{n} (copy)"))
            .unwrap_or_default()
    } else {
        version.unwrap_or("").to_string()
    }
}

/// The index of the instance to copy: -1 when none was asked for or it is not listed.
fn source_index(sources: &[(String, String)], source_id: &str) -> i32 {
    if source_id.is_empty() {
        return -1;
    }
    sources
        .iter()
        .position(|(id, _)| id == source_id)
        .map_or(-1, |i| i as i32)
}

/// Reads `list_versions` (`{"versions": [{id, type, released}], "latest": {release, snapshot}}`).
fn parse_versions(value: &Value) -> (Vec<Version>, Option<String>) {
    let versions = value["versions"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|item| {
            Some(Version {
                id: item["id"].as_str()?.to_string(),
                release: item["type"].as_str() == Some("release"),
            })
        })
        .collect();
    let latest = value["latest"]["release"].as_str().map(str::to_string);
    (versions, latest)
}

/// Reads `list_instances` (`{"instances": [{id, name, ...}], "broken": [...]}`) into (id, name) pairs.
fn parse_sources(value: &Value) -> Vec<(String, String)> {
    value["instances"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|item| {
            let id = item["id"].as_str()?;
            Some((
                id.to_string(),
                item["name"].as_str().unwrap_or(id).to_string(),
            ))
        })
        .collect()
}

fn shared(items: impl IntoIterator<Item = String>) -> Vec<SharedString> {
    items.into_iter().map(SharedString::from).collect()
}

/// The version id under the list's selection, if any.
fn selected_version(ui: &AppWindow) -> Option<String> {
    let idx = ui.global::<NewInstanceState>().get_version_index();
    let idx = usize::try_from(idx).ok()?;
    STATE.with(|s| s.borrow().visible.get(idx).cloned())
}

/// The id of the instance at a row of the sources list.
fn source_id_at(index: i32) -> Option<String> {
    let idx = usize::try_from(index).ok()?;
    STATE.with(|s| s.borrow().sources.get(idx).map(|(id, _)| id.clone()))
}

/// Recomputes the name placeholder from the mode, the selected version and the selected source.
fn refresh_hint(ui: &AppWindow) {
    let g = ui.global::<NewInstanceState>();
    let version = selected_version(ui);
    let source_name = usize::try_from(g.get_source_index())
        .ok()
        .and_then(|i| STATE.with(|s| s.borrow().sources.get(i).map(|(_, name)| name.clone())));
    let hint = if g.get_mode() == 0 && g.get_horizon() {
        "Horizon".to_string()
    } else {
        name_hint(
            g.get_mode() == 1,
            version.as_deref(),
            source_name.as_deref(),
        )
    };
    g.set_name_hint(hint.into());
    let key = preview_key(
        g.get_mode(),
        source_id_at(g.get_source_index()),
        g.get_name().as_str(),
        g.get_loader_index(),
    );
    g.set_preview_isle(key.into());
}

/// Rebuilds the visible version list from the stored versions and the snapshot toggle, keeping `wanted` selected if it is still there.
fn show_versions(ui: &AppWindow, wanted: Option<&str>) {
    let g = ui.global::<NewInstanceState>();
    let snapshots = g.get_show_snapshots();
    let query = g.get_version_query();
    let (rows, index) = STATE.with(|s| {
        let mut s = s.borrow_mut();
        s.visible = visible_versions(&s.versions, snapshots, query.as_str());
        let index = pick_index(&s.visible, wanted, s.latest.as_deref());
        (shared(s.visible.clone()), index)
    });
    g.set_versions(model(rows));
    g.set_version_index(index);
    refresh_hint(ui);
}

fn on_opened(ui: &AppWindow, bridge: &Bridge, source_id: &str) {
    let g = ui.global::<NewInstanceState>();
    g.set_loading(true);
    g.set_error("".into());
    let (w, source_id) = (ui.as_weak(), source_id.to_string());
    bridge.spawn("list_versions", vec![json!(false)], move |result| {
        upgrade_in_event_loop(w, move |ui| on_versions(&ui, result));
    });
    let w = ui.as_weak();
    bridge.spawn("list_instances", vec![], move |result| {
        upgrade_in_event_loop(w, move |ui| on_instances(&ui, &source_id, result));
    });
}

fn on_versions(ui: &AppWindow, result: Result<Value, ApiError>) {
    let g = ui.global::<NewInstanceState>();
    g.set_loading(false);
    match result {
        Ok(value) => {
            let wanted = selected_version(ui);
            let (versions, latest) = parse_versions(&value);
            STATE.with(|s| {
                let mut s = s.borrow_mut();
                s.versions = versions;
                s.latest = latest;
            });
            show_versions(ui, wanted.as_deref());
        }
        Err(e) => g.set_error(format!("Couldn't load Minecraft versions: {}", e.message).into()),
    }
}

fn on_instances(ui: &AppWindow, source_id: &str, result: Result<Value, ApiError>) {
    let g = ui.global::<NewInstanceState>();
    match result {
        Ok(value) => {
            let sources = parse_sources(&value);
            let index = source_index(&sources, source_id);
            g.set_sources(model(shared(sources.iter().map(|(_, n)| n.clone()))));
            STATE.with(|s| s.borrow_mut().sources = sources);
            g.set_source_index(index);
            refresh_hint(ui);
        }
        Err(e) => {
            if g.get_error().is_empty() {
                g.set_error(format!("Couldn't load instances: {}", e.message).into());
            }
        }
    }
}

fn on_submit(ui: &AppWindow, bridge: &Bridge) {
    let g = ui.global::<NewInstanceState>();
    if g.get_busy() {
        return;
    }
    let name = g.get_name().trim().to_string();
    let request = if g.get_mode() == 1 {
        source_id_at(g.get_source_index())
            .map(|id| ("duplicate_instance", vec![json!(id), json!(name)]))
    } else {
        let version = selected_version(ui);
        let (loader, native) = (g.get_loader_index(), g.get_horizon_native());
        create_spec(&name, version.as_deref(), loader, native)
            .map(|spec| ("create_instance", vec![spec]))
    };
    let Some((call, args)) = request else {
        let message = if g.get_mode() == 1 {
            "Choose an instance to copy."
        } else {
            "Choose a Minecraft version first."
        };
        g.set_error(message.into());
        return;
    };
    g.set_busy(true);
    g.set_error("".into());
    let w = ui.as_weak();
    bridge.spawn(call, args, move |result| {
        upgrade_in_event_loop(w, move |ui| on_done(&ui, result));
    });
}

fn on_done(ui: &AppWindow, result: Result<Value, ApiError>) {
    let g = ui.global::<NewInstanceState>();
    g.set_busy(false);
    match result {
        Ok(value) => {
            g.set_open(false);
            if let Some(id) = value["id"].as_str() {
                // Home builds the new island up and shows how its download goes.
                ui.global::<HomeState>().invoke_welcome(id.into());
                ui.global::<Nav>().invoke_go("home".into());
            }
        }
        Err(e) => g.set_error(e.message.into()),
    }
}

pub fn attach(ui: &AppWindow, bridge: &Bridge) {
    let g = ui.global::<NewInstanceState>();
    let (w, b) = (ui.as_weak(), bridge.clone());
    g.on_opened(move |source| {
        if let Some(ui) = w.upgrade() {
            on_opened(&ui, &b, source.as_str());
        }
    });
    let w = ui.as_weak();
    g.on_mode_changed(move |_| {
        if let Some(ui) = w.upgrade() {
            refresh_hint(&ui);
        }
    });
    let w = ui.as_weak();
    g.on_name_edited(move |_| {
        if let Some(ui) = w.upgrade() {
            refresh_hint(&ui);
        }
    });
    let w = ui.as_weak();
    g.on_loader_changed(move |_| {
        if let Some(ui) = w.upgrade() {
            refresh_hint(&ui);
        }
    });
    let w = ui.as_weak();
    g.on_version_query_changed(move |_| {
        if let Some(ui) = w.upgrade() {
            let wanted = selected_version(&ui);
            show_versions(&ui, wanted.as_deref());
        }
    });
    let w = ui.as_weak();
    g.on_snapshots_changed(move |_| {
        if let Some(ui) = w.upgrade() {
            let wanted = selected_version(&ui);
            show_versions(&ui, wanted.as_deref());
        }
    });
    let w = ui.as_weak();
    g.on_version_changed(move |_| {
        if let Some(ui) = w.upgrade() {
            refresh_hint(&ui);
        }
    });
    let w = ui.as_weak();
    g.on_source_changed(move |_| {
        if let Some(ui) = w.upgrade() {
            refresh_hint(&ui);
        }
    });
    let (w, b) = (ui.as_weak(), bridge.clone());
    g.on_submit(move || {
        if let Some(ui) = w.upgrade() {
            on_submit(&ui, &b);
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    fn v(id: &str, release: bool) -> Version {
        Version {
            id: id.to_string(),
            release,
        }
    }

    fn ids(list: &[&str]) -> Vec<String> {
        list.iter().map(|s| s.to_string()).collect()
    }

    #[test]
    fn snapshots_are_hidden_unless_asked_for() {
        let all = [v("1.21.4", true), v("24w14a", false), v("1.21.3", true)];
        assert_eq!(
            visible_versions(&all, false, ""),
            ids(&["1.21.4", "1.21.3"])
        );
        assert_eq!(
            visible_versions(&all, true, ""),
            ids(&["1.21.4", "24w14a", "1.21.3"])
        );
    }

    #[test]
    fn search_narrows_the_list_without_reordering_it() {
        let all = [v("1.21.4", true), v("24w14a", false), v("1.21.3", true)];
        assert_eq!(
            visible_versions(&all, true, " 1.21 "),
            ids(&["1.21.4", "1.21.3"])
        );
        assert_eq!(visible_versions(&all, true, "24W"), ids(&["24w14a"]));
        assert!(visible_versions(&all, true, "1.8").is_empty());
    }

    #[test]
    fn island_follows_the_name_and_loader() {
        assert_eq!(preview_key(0, None, "  ", 1), "fresh");
        let nether = preview_key(0, None, "Nether Rush", 2);
        assert!(nether.starts_with("netherrush~"), "{nether}");
        assert_eq!(preview_key(1, Some("i3".into()), "Anything", 1), "@i3");
        assert_eq!(preview_key(1, None, "Anything", 1), "fresh");
        assert_eq!(preview_key(2, Some("i3".into()), "Anything", 1), "fresh");
    }

    #[test]
    fn selection_keeps_wanted_then_latest_then_first() {
        let list = ids(&["1.21.4", "1.21.3"]);
        assert_eq!(pick_index(&list, Some("1.21.3"), Some("1.21.4")), 1);
        assert_eq!(pick_index(&list, Some("1.20.1"), Some("1.21.4")), 0);
        assert_eq!(pick_index(&list, None, Some("1.21.3")), 1);
        assert_eq!(pick_index(&list, None, None), 0);
        assert_eq!(pick_index(&[], Some("1.21.4"), None), -1);
    }

    #[test]
    fn loader_index_maps_to_backend_keys() {
        assert_eq!(loader_key(0), "");
        assert_eq!(loader_key(1), "fabric");
        assert_eq!(loader_key(2), "quilt");
        assert_eq!(loader_key(3), "forge");
        assert_eq!(loader_key(4), "neoforge");
        assert_eq!(loader_key(5), "horizon");
        assert_eq!(loader_key(6), "");
        assert_eq!(loader_key(-1), "");
    }

    #[test]
    fn create_spec_carries_name_version_and_loader() {
        let spec = create_spec("", Some("1.21.4"), 4, false);
        assert_eq!(
            spec,
            Some(json!({"name": "", "mc_version": "1.21.4", "loader": "neoforge"}))
        );
        assert_eq!(create_spec("", None, 4, false), None);
        assert_eq!(
            create_spec("Mine", None, 5, true),
            Some(json!({"type": "horizon", "name": "Mine", "channel": "native"}))
        );
    }

    #[test]
    fn name_hint_follows_mode() {
        assert_eq!(name_hint(false, Some("1.21.4"), Some("Survival")), "1.21.4");
        assert_eq!(name_hint(false, None, None), "");
        assert_eq!(
            name_hint(true, Some("1.21.4"), Some("Survival")),
            "Survival (copy)"
        );
        assert_eq!(name_hint(true, Some("1.21.4"), None), "");
    }

    #[test]
    fn source_index_matches_id_or_is_minus_one() {
        let sources = vec![
            ("a".to_string(), "Alpha".to_string()),
            ("b".to_string(), "Beta".to_string()),
        ];
        assert_eq!(source_index(&sources, "b"), 1);
        assert_eq!(source_index(&sources, ""), -1);
        assert_eq!(source_index(&sources, "zzz"), -1);
    }

    #[test]
    fn parses_backend_shapes() {
        let versions = json!({
            "versions": [
                {"id": "1.21.4", "type": "release", "released": "2024-12-03"},
                {"id": "24w14a", "type": "snapshot", "released": "2024-04-02"},
                {"type": "release"}
            ],
            "latest": {"release": "1.21.4", "snapshot": "24w14a"}
        });
        let (list, latest) = parse_versions(&versions);
        assert_eq!(list, vec![v("1.21.4", true), v("24w14a", false)]);
        assert_eq!(latest.as_deref(), Some("1.21.4"));

        let instances = json!({
            "instances": [{"id": "a", "name": "Alpha"}, {"id": "b"}],
            "broken": []
        });
        assert_eq!(
            parse_sources(&instances),
            vec![
                ("a".to_string(), "Alpha".to_string()),
                ("b".to_string(), "b".to_string())
            ]
        );
    }
}
