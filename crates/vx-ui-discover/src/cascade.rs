//! The Discover filter cascade. Horizon keeps Loader, Source and Content in step, the Install-to instance follows the
//! Horizon mode, and the category menu follows the source. The page sends one menu change; these set the rest.
use crate::controller::{strings, Ctl};
use crate::{category_slug, Instance, ResultState, SearchResults};
use slint::ComponentHandle;
use vx_ui_slint::{AppWindow, DiscoverState};

/// Keeps the Loader, Source and Content filters in step for the Horizon cascade. The page sends only the menu that
/// changed, so this sets the other fields it implies. Leaving Horizon moves to Modrinth and Fabric.
pub(crate) fn cascade_horizon(c: &mut Ctl, menu: &str, value: &str) {
    let f = &mut c.vm.filters;
    if menu == "loader" && value == "Horizon" {
        f.kind = "horizon_mod".into();
        f.source = "horizon".into();
    } else if menu == "content" && value == "Horizon mods" {
        f.loader = "horizon".into();
        f.source = "horizon".into();
    } else if menu == "content" && f.loader == "horizon" {
        f.loader = "fabric".into();
        f.source = "modrinth".into();
    } else if (menu == "loader" && value != "Horizon") && f.source == "horizon" {
        f.kind = "mod".into();
        f.source = "modrinth".into();
    }
}

/// Puts the instance that matches the Horizon mode in the Install-to field. An instance already of that kind stays.
/// With none, the field is cleared (the page then shows its placeholder, not a stale name).
/// `follow_loader` lets a newly picked instance set the loader filter; a switch made by a filter keeps the loader.
pub(crate) fn settle_instance(ui: &AppWindow, c: &mut Ctl, follow_loader: bool) {
    let horizon = c.vm.filters.horizon();
    let current = c
        .instances
        .iter()
        .find(|i| i.id == c.vm.filters.instance_id)
        .cloned();
    if let Some(instance) = current.filter(|i| i.horizon == horizon) {
        show_instance(ui, c, &instance);
        return;
    }
    match c.instances.iter().find(|i| i.horizon == horizon).cloned() {
        Some(instance) => {
            let keep = (
                c.vm.filters.loader.clone(),
                c.vm.filters.source.clone(),
                c.vm.filters.kind.clone(),
            );
            c.vm.select_instance(&instance);
            if !follow_loader {
                (c.vm.filters.loader, c.vm.filters.source, c.vm.filters.kind) = keep;
            }
            show_instance(ui, c, &instance);
        }
        None => {
            let state = ui.global::<DiscoverState>();
            state.set_instance_name("".into());
            state.set_instance_id("".into());
            c.vm.instance_name.clear();
            c.vm.filters.instance_id.clear();
            c.vm.results = SearchResults::default();
            c.vm.result_state = if horizon {
                ResultState::NoHorizonInstance
            } else {
                ResultState::Loading
            };
        }
    }
}

/// Writes an instance's label and id to the Install-to field.
pub(crate) fn show_instance(ui: &AppWindow, c: &Ctl, instance: &Instance) {
    let label = c
        .labels
        .iter()
        .find(|(_, id)| *id == instance.id)
        .map(|(l, _)| l.clone())
        .unwrap_or_default();
    let state = ui.global::<DiscoverState>();
    state.set_instance_name(label.as_str().into());
    state.set_instance_id(instance.id.as_str().into());
}

/// Fills the category menu with the names that the current source has, and drops a pick the source lacks.
pub(crate) fn show_categories(ui: &AppWindow, c: &mut Ctl) {
    let names = category_menu(&c.category_rows, &c.vm.filters.source);
    let state = ui.global::<DiscoverState>();
    let has_rows = c
        .category_rows
        .as_array()
        .is_some_and(|rows| !rows.is_empty());
    let pick = c.vm.filters.category.clone();
    if has_rows
        && !pick.is_empty()
        && !names
            .iter()
            .any(|n| category_slug(&c.category_rows, n) == pick)
    {
        c.vm.filters.category.clear();
        state.set_category_value("All categories".into());
    }
    state.set_categories(strings(names));
}

/// Menu names for the categories one source offers. "All categories" comes first.
pub(crate) fn category_menu(rows: &serde_json::Value, source: &str) -> Vec<String> {
    let mut names: Vec<String> = rows
        .as_array()
        .into_iter()
        .flatten()
        .filter(|row| {
            // Horizon and unknown sources have no category list of their own: show every name.
            !matches!(source, "curseforge" | "modrinth")
                || row["sources"]
                    .as_array()
                    .is_some_and(|sources| sources.iter().any(|s| s.as_str() == Some(source)))
        })
        .filter_map(|row| row["name"].as_str().map(str::to_owned))
        .collect();
    names.insert(0, "All categories".into());
    names
}

/// The page label for a view-model kind, loader and source (the inverse of the label mappers).
pub(crate) fn kind_label(kind: &str) -> &'static str {
    match kind {
        "modpack" => "Modpacks",
        "shader" => "Shaders",
        "resourcepack" => "Resource packs",
        "datapack" => "Data packs",
        "world" => "Worlds",
        "horizon_mod" => "Horizon mods",
        _ => "Mods",
    }
}

pub(crate) fn loader_label(loader: &str) -> &'static str {
    match loader {
        "quilt" => "Quilt",
        "forge" => "Forge",
        "neoforge" => "NeoForge",
        "horizon" => "Horizon",
        _ => "Fabric",
    }
}

pub(crate) fn source_label(source: &str) -> &'static str {
    match source {
        "modrinth" => "Modrinth",
        "horizon" => "Horizon",
        _ => "CurseForge",
    }
}
