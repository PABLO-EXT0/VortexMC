//! Discover page controller and presentation model.
//!
//! Network responses are normalized here; the view only receives display-ready strings and stable ids.
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;
use vx_ui_bridge::{ApiError, Bridge};
use vx_ui_core::upgrade_in_event_loop;

pub const CONTENT_KINDS: &[(&str, &str)] = &[
    ("mod", "Mods"),
    ("modpack", "Modpacks"),
    ("shader", "Shaders"),
    ("resourcepack", "Resource packs"),
    ("datapack", "Data packs"),
    ("world", "Worlds"),
];
pub const LOADERS: &[&str] = &["Fabric", "Quilt", "Forge", "NeoForge", "Horizon"];
pub const SOURCES: &[(&str, &str)] = &[("curseforge", "CurseForge"), ("modrinth", "Modrinth")];
pub const SORTS: &[(&str, &str)] = &[
    ("relevance", "Relevance"),
    ("downloads", "Downloads"),
    ("updated", "Recently updated"),
    ("newest", "Newest"),
];

pub fn kind_from_label(label: &str) -> &'static str {
    match label {
        "Modpacks" => "modpack",
        "Shaders" => "shader",
        "Resource packs" => "resourcepack",
        "Data packs" => "datapack",
        "Worlds" => "world",
        "Horizon mods" => "horizon_mod",
        _ => "mod",
    }
}
pub fn loader_from_label(label: &str) -> &'static str {
    match label {
        "Quilt" => "quilt",
        "Forge" => "forge",
        "NeoForge" => "neoforge",
        "Horizon" => "horizon",
        _ => "fabric",
    }
}
pub fn source_from_label(label: &str) -> &'static str {
    match label {
        "Modrinth" => "modrinth",
        "Horizon" => "horizon",
        _ => "curseforge",
    }
}
pub fn sort_from_label(label: &str) -> &'static str {
    match label {
        "Downloads" => "downloads",
        "Recently updated" => "updated",
        "Newest" => "newest",
        _ => "relevance",
    }
}
pub fn category_slug(categories: &Value, label: &str) -> String {
    if label == "All categories" || label.is_empty() {
        return String::new();
    }
    categories
        .as_array()
        .into_iter()
        .flatten()
        .find(|item| item.get("name").and_then(Value::as_str) == Some(label))
        .and_then(|item| item.get("slug").and_then(Value::as_str))
        .unwrap_or(label)
        .to_string()
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct ResultItem {
    pub id: String,
    pub source: String,
    pub title: String,
    pub author: String,
    pub icon: String,
    pub category: String,
    pub relative_updated: String,
    pub summary: String,
    pub downloads: u64,
    pub compatible: Option<bool>,
    pub installed: bool,
    pub can_install: bool,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct SearchResults {
    pub items: Vec<ResultItem>,
    pub categories: Vec<String>,
    pub has_more: bool,
    pub total: usize,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Instance {
    pub id: String,
    pub name: String,
    pub loader: String,
    pub mc_version: String,
    pub horizon: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Filters {
    pub query: String,
    pub kind: String,
    pub source: String,
    pub loader: String,
    pub mc_version: String,
    pub category: String,
    pub sort: String,
    pub instance_id: String,
    pub show_incompatible: bool,
    pub page: u32,
}
impl Default for Filters {
    fn default() -> Self {
        Self {
            query: String::new(),
            kind: "mod".into(),
            source: "curseforge".into(),
            loader: "fabric".into(),
            mc_version: String::new(),
            category: String::new(),
            sort: "relevance".into(),
            instance_id: String::new(),
            show_incompatible: false,
            page: 0,
        }
    }
}
impl Filters {
    pub fn set_instance(&mut self, instance: &Instance) {
        self.instance_id = instance.id.clone();
        self.mc_version = instance.mc_version.clone();
        if instance.horizon {
            self.loader = "horizon".into();
            self.source = "horizon".into();
            self.kind = "horizon_mod".into();
        } else if self.loader == "horizon" || self.kind == "horizon_mod" {
            self.loader = instance.loader.to_ascii_lowercase();
            self.source = "curseforge".into();
            self.kind = "mod".into();
        }
        self.page = 0;
    }
    pub fn horizon(&self) -> bool {
        self.loader == "horizon" || self.kind == "horizon_mod"
    }
    pub fn search_call(&self) -> (&'static str, Vec<Value>) {
        if self.horizon() {
            (
                "horizon_registry_search",
                vec![
                    json!(self.instance_id),
                    json!(self.query),
                    json!(""),
                    json!(self.category),
                    json!(match self.sort.as_str() {
                        "relevance" | "downloads" => "downloads",
                        "updated" | "newest" => "newest",
                        _ => "name",
                    }),
                ],
            )
        } else {
            let sources = match self.source.as_str() {
                "curseforge" | "modrinth" => vec![self.source.clone()],
                _ => vec!["curseforge".into(), "modrinth".into()],
            };
            (
                "search_content",
                vec![json!({
                    "query": self.query, "kind": self.kind, "sources": sources,
                    "mc_version": self.mc_version, "loader": self.loader, "category": self.category,
                    "sort": self.sort, "page": self.page, "show_incompatible": self.show_incompatible
                })],
            )
        }
    }
}

/// Maps a backend hit to strings the results grid can render without parsing backend data.
pub fn parse_search(value: &Value, horizon: bool) -> SearchResults {
    parse_search_for_target(value, horizon, "", "")
}

pub fn parse_search_for_target(
    value: &Value,
    horizon: bool,
    mc_version: &str,
    loader: &str,
) -> SearchResults {
    let hits = value
        .get("hits")
        .and_then(Value::as_array)
        .cloned()
        .unwrap_or_default();
    let items = hits
        .iter()
        .map(|hit| {
            let categories = hit
                .get("categories")
                .and_then(Value::as_array)
                .cloned()
                .unwrap_or_default();
            let category = categories
                .first()
                .map(|c| {
                    c.as_str()
                        .unwrap_or_else(|| c.get("name").and_then(Value::as_str).unwrap_or(""))
                })
                .unwrap_or("")
                .to_string();
            let updated = hit.get("updated").and_then(Value::as_str).unwrap_or("");
            let compatible = if horizon {
                Some(
                    hit.get("cannot")
                        .and_then(Value::as_str)
                        .unwrap_or("")
                        .is_empty(),
                )
            } else if mc_version.is_empty() && loader.is_empty() {
                None
            } else {
                let builds = hit.get("builds").and_then(Value::as_array);
                let versions_match =
                    hit.get("mc_versions")
                        .and_then(Value::as_array)
                        .is_none_or(|versions| {
                            versions.is_empty()
                                || mc_version.is_empty()
                                || versions.iter().any(|v| v.as_str() == Some(mc_version))
                        });
                let loaders_match =
                    hit.get("loaders")
                        .and_then(Value::as_array)
                        .is_none_or(|loaders| {
                            loaders.is_empty()
                                || loader.is_empty()
                                || loaders.iter().any(|v| {
                                    v.as_str().is_some_and(|v| v.eq_ignore_ascii_case(loader))
                                })
                        });
                Some(if let Some(builds) = builds {
                    builds.iter().any(|b| {
                        (mc_version.is_empty()
                            || b.get(0)
                                .and_then(Value::as_str)
                                .is_none_or(|v| v == mc_version))
                            && (loader.is_empty()
                                || b.get(1)
                                    .and_then(Value::as_str)
                                    .is_none_or(|v| v.eq_ignore_ascii_case(loader)))
                    })
                } else {
                    versions_match && loaders_match
                })
            };
            ResultItem {
                id: str_field(hit, "id"),
                source: if horizon {
                    "horizon".into()
                } else {
                    str_field(hit, "source")
                },
                title: str_field(hit, "title"),
                author: if horizon {
                    String::new()
                } else {
                    str_field(hit, "author")
                },
                icon: str_field(hit, "icon"),
                category: if horizon { String::new() } else { category },
                relative_updated: if horizon {
                    format!("Updated {}", relative_time(updated))
                } else {
                    relative_time(updated)
                },
                summary: str_field(hit, "summary"),
                downloads: hit.get("downloads").and_then(Value::as_u64).unwrap_or(0),
                compatible,
                installed: hit
                    .get("installed")
                    .and_then(Value::as_bool)
                    .unwrap_or(false),
                can_install: hit
                    .get("cannot")
                    .and_then(Value::as_str)
                    .is_none_or(str::is_empty)
                    && compatible != Some(false),
            }
        })
        .collect();
    SearchResults {
        items,
        categories: parse_categories(value.get("categories").unwrap_or(&Value::Null)),
        has_more: value
            .get("has_more")
            .and_then(Value::as_bool)
            .unwrap_or(false),
        total: value.get("total").and_then(Value::as_u64).unwrap_or(0) as usize,
    }
}

fn str_field(v: &Value, k: &str) -> String {
    v.get(k).and_then(Value::as_str).unwrap_or("").to_string()
}

/// Stable display date from an ISO timestamp; callers may pass a captured UTC now for deterministic screenshots.
pub fn relative_time_from_seconds(seconds_ago: i64) -> String {
    if seconds_ago < 60 {
        "just now".into()
    } else if seconds_ago < 3600 {
        format!("{}m ago", seconds_ago / 60)
    } else if seconds_ago < 86_400 {
        format!("{}h ago", seconds_ago / 3600)
    } else if seconds_ago < 604_800 {
        format!("{}d ago", seconds_ago / 86_400)
    } else {
        format!("{}w ago", seconds_ago / 604_800)
    }
}
fn relative_time(iso: &str) -> String {
    use chrono::{DateTime, Utc};
    let Some(updated) = DateTime::parse_from_rfc3339(iso).ok() else {
        return "date unavailable".into();
    };
    relative_time_from_seconds(
        Utc::now()
            .signed_duration_since(updated.with_timezone(&Utc))
            .num_seconds()
            .max(0),
    )
}

pub fn format_downloads(value: u64) -> String {
    if value >= 1_000_000_000 {
        format_one_decimal(value, 1_000_000_000, "B")
    } else if value >= 1_000_000 {
        format_one_decimal(value, 1_000_000, "M")
    } else if value >= 1_000 {
        format_one_decimal(value, 1_000, "k")
    } else {
        value.to_string()
    }
}
fn format_one_decimal(value: u64, base: u64, suffix: &str) -> String {
    let tenths = value.saturating_mul(10) / base;
    format!("{}.{}{}", tenths / 10, tenths % 10, suffix)
}

pub fn parse_instances(value: &Value) -> Vec<Instance> {
    value
        .get("instances")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .map(|item| Instance {
            id: str_field(item, "id"),
            name: str_field(item, "name"),
            loader: str_field(item, "loader"),
            mc_version: str_field(item, "mc_version"),
            horizon: str_field(item, "type") == "horizon",
        })
        .collect()
}

pub fn mark_installed(results: &mut SearchResults, listing: &Value) {
    let installed: std::collections::HashSet<(String, String)> = listing
        .as_array()
        .into_iter()
        .flatten()
        .filter(|item| item.get("present").and_then(Value::as_bool) == Some(true))
        .filter_map(|item| Some((str_field(item, "source"), str_field(item, "project_id"))))
        .collect();
    for result in &mut results.items {
        result.installed = installed.contains(&(result.source.clone(), result.id.clone()));
    }
}

pub fn spawn_installed<T: slint::ComponentHandle + 'static>(
    bridge: &Bridge,
    weak: slint::Weak<T>,
    instance_id: String,
    done: impl FnOnce(T, Result<Value, ApiError>) + Send + 'static,
) {
    bridge.spawn(
        "list_installed_content",
        vec![json!(instance_id)],
        move |result| {
            upgrade_in_event_loop(weak, move |ui| done(ui, result));
        },
    );
}

pub fn parse_categories(value: &Value) -> Vec<String> {
    value
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|item| {
            item.as_str()
                .or_else(|| item.get("name").and_then(Value::as_str))
                .map(str::to_string)
        })
        .collect()
}

pub fn parse_release_versions(value: &Value) -> Vec<String> {
    value
        .get("versions")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter(|item| {
            item.get("type")
                .and_then(Value::as_str)
                .is_none_or(|kind| kind == "release")
        })
        .filter_map(|item| item.get("id").and_then(Value::as_str).map(str::to_string))
        .collect()
}

/// Fetch the install target and release list at page mount. The caller applies each result on the UI thread.
pub fn spawn_bootstrap<T: slint::ComponentHandle + 'static>(
    bridge: &Bridge,
    weak: slint::Weak<T>,
    done: impl FnOnce(T, Result<(Vec<Instance>, Vec<String>), ApiError>) + Send + 'static,
) {
    let (b1, b2) = (bridge.clone(), bridge.clone());
    std::thread::Builder::new()
        .name("vx-discover-bootstrap".into())
        .spawn(move || {
            let instances = b1.call("list_instances", vec![]);
            let versions = b2.call("list_versions", vec![json!(false)]);
            let result = instances
                .and_then(|i| versions.map(|v| (parse_instances(&i), parse_release_versions(&v))));
            upgrade_in_event_loop(weak, move |ui| done(ui, result));
        })
        .ok();
}

pub fn spawn_categories<T: slint::ComponentHandle + 'static>(
    bridge: &Bridge,
    weak: slint::Weak<T>,
    kind: String,
    done: impl FnOnce(T, Result<Vec<String>, ApiError>) + Send + 'static,
) {
    bridge.spawn(
        "list_content_categories",
        vec![json!(kind)],
        move |result| {
            let result = result.map(|value| parse_categories(&value));
            upgrade_in_event_loop(weak, move |ui| done(ui, result));
        },
    );
}

/// Install one hit using the best downloadable build. Horizon content uses its registry's batch installer.
pub fn spawn_install<T: slint::ComponentHandle + 'static>(
    bridge: &Bridge,
    weak: slint::Weak<T>,
    instance_id: String,
    hit: ResultItem,
    kind: String,
    mc_version: String,
    loader: String,
    done: impl FnOnce(T, Result<Value, ApiError>) + Send + 'static,
) {
    let b = bridge.clone();
    std::thread::Builder::new().name("vx-discover-install".into()).spawn(move || {
        let result = (|| -> Result<Value, ApiError> { if hit.source == "horizon" {
            b.call("horizon_registry_install", vec![json!(instance_id), json!([hit.id])])
        } else {
            let versions = b.call("list_content_versions", vec![json!(hit.source), json!(hit.id), json!(kind), json!(mc_version), json!(loader), json!(false)])?;
            let build = versions.as_array().and_then(|list| list.iter().find(|v| v.get("downloadable").and_then(Value::as_bool) == Some(true)));
            match build.and_then(|v| v.get("id").and_then(Value::as_str)) {
                None => Err(ApiError { code: "no_version".into(), message: "No downloadable version is available for this project.".into(), details: versions }),
                Some(version_id) => {
                    let args = vec![json!(instance_id), json!(hit.source), json!(hit.id), json!(kind), json!(version_id), json!("")];
                    let plan = b.call("plan_content_install", args.clone())?;
                    if plan.get("ok").and_then(Value::as_bool) != Some(true) {
                        Err(ApiError { code: "install_blocked".into(), message: "This project cannot be installed for the selected instance.".into(), details: plan })
                    } else {
                        let mut install_args = args;
                        install_args.push(json!(false));
                        b.call("install_content", install_args)
                    }
                }
            }
        } })();
        upgrade_in_event_loop(weak, move |ui| done(ui, result));
    }).ok();
}

pub fn advance_page(filters: &mut Filters) -> Option<(&'static str, Vec<Value>)> {
    if filters.horizon() {
        return None;
    }
    filters.page = filters.page.saturating_add(1);
    Some(filters.search_call())
}

pub fn append_page(current: &mut SearchResults, next: SearchResults) {
    current.items.extend(next.items);
    current.categories = next.categories;
    current.has_more = next.has_more;
    current.total = next.total;
}

pub fn filter_compatible(items: &[ResultItem], show_incompatible: bool) -> Vec<ResultItem> {
    items
        .iter()
        .filter(|item| show_incompatible || item.compatible != Some(false))
        .cloned()
        .collect()
}

/// Demo fixtures may only be used by screenshot tooling. No fixture is returned by normal bridge calls.
pub fn screenshot_states() -> &'static [&'static str] {
    &[
        "default",
        "empty",
        "loading",
        "error",
        "10-content",
        "11-loader",
        "12-minecraft",
        "13-category",
        "14-source",
        "15-sort-by",
        "16-horizon",
    ]
}
pub fn fixture_data(state: &str) -> Option<SearchResults> {
    if matches!(state, "loading" | "error" | "empty") {
        return Some(SearchResults::default());
    }
    if !screenshot_states().contains(&state) {
        return None;
    }
    let horizon = state == "16-horizon";
    let names: &[&str] = if horizon {
        &[
            "Terrain Tools",
            "Light Meter",
            "Map Markers",
            "Inventory Search",
            "Zoom",
            "Chunk Viewer",
            "Block Overlay",
            "Quick Sort",
            "Biome Compass",
            "Craft Helper",
            "HUD Tools",
            "World Clock",
            "Better Fog",
            "Frame Monitor",
            "Native Core",
        ]
    } else {
        &[
            "Sodium",
            "Iris Shaders",
            "AppleSkin",
            "Lithium",
            "Jade",
            "Modern Menu",
            "FerriteCore",
            "Waystones",
            "Cloth Config",
            "Entity Culling",
            "Nature's Compass",
            "Continuity",
            "BetterF3",
            "Mouse Tweaks",
            "Fabric API",
        ]
    };
    Some(SearchResults {
        categories: vec![],
        items: names
            .iter()
            .enumerate()
            .map(|(i, name)| ResultItem {
                id: format!("fixture-{i}"),
                source: if horizon { "horizon" } else { "curseforge" }.into(),
                title: (*name).into(),
                author: if horizon {
                    String::new()
                } else {
                    "Example author".into()
                },
                category: "Performance".into(),
                relative_updated: if horizon { "Updated 2h ago" } else { "2h ago" }.into(),
                summary: String::new(),
                downloads: 100_000,
                compatible: Some(true),
                installed: false,
                can_install: true,
                icon: String::new(),
            })
            .collect(),
        has_more: true,
        total: 45,
    })
}

/// Bridges page searches to the view's UI-thread callback. `begin` invalidates older replies.
#[derive(Clone, Default)]
pub struct SearchGate(Arc<AtomicU64>);
impl SearchGate {
    pub fn begin(&self) -> u64 {
        self.0.fetch_add(1, Ordering::SeqCst) + 1
    }
    pub fn is_current(&self, token: u64) -> bool {
        self.0.load(Ordering::SeqCst) == token
    }
}

pub fn spawn_search<T: slint::ComponentHandle + 'static>(
    bridge: &Bridge,
    weak: slint::Weak<T>,
    filters: Filters,
    token: u64,
    gate: SearchGate,
    done: impl FnOnce(T, Result<SearchResults, ApiError>) + 'static + Send,
) {
    let (method, args) = filters.search_call();
    let horizon = filters.horizon();
    let (mc_version, loader) = (filters.mc_version.clone(), filters.loader.clone());
    bridge.spawn(method, args, move |result| {
        let parsed =
            result.map(|value| parse_search_for_target(&value, horizon, &mc_version, &loader));
        upgrade_in_event_loop(weak, move |ui| {
            if gate.is_current(token) {
                done(ui, parsed);
            }
        });
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn filter_labels_map_to_bridge_values() {
        assert_eq!(kind_from_label("Resource packs"), "resourcepack");
        assert_eq!(loader_from_label("NeoForge"), "neoforge");
        assert_eq!(source_from_label("Modrinth"), "modrinth");
        assert_eq!(sort_from_label("Recently updated"), "updated");
        assert_eq!(
            category_slug(&json!([{"slug":"magic","name":"Magic"}]), "Magic"),
            "magic"
        );
        assert_eq!(category_slug(&json!([]), "All categories"), "");
    }
    #[test]
    fn search_params_include_every_filter_and_source_ids() {
        let f = Filters {
            query: "iris".into(),
            kind: "mod".into(),
            source: "modrinth".into(),
            loader: "fabric".into(),
            mc_version: "1.21.1".into(),
            category: "performance".into(),
            sort: "downloads".into(),
            instance_id: "i1".into(),
            show_incompatible: true,
            page: 2,
        };
        let (method, args) = f.search_call();
        assert_eq!(method, "search_content");
        assert_eq!(args[0]["sources"], json!(["modrinth"]));
        assert_eq!(args[0]["page"], json!(2));
        assert_eq!(args[0]["show_incompatible"], json!(true));
    }
    #[test]
    fn horizon_instance_forces_horizon_search() {
        let mut f = Filters::default();
        f.set_instance(&Instance {
            id: "northstar".into(),
            name: "Northstar".into(),
            loader: "horizon".into(),
            mc_version: "1.21.4".into(),
            horizon: true,
        });
        let (method, args) = f.search_call();
        assert_eq!(method, "horizon_registry_search");
        assert_eq!(args[0], json!("northstar"));
        assert_eq!(args[2], json!("native-mod"));
        assert_eq!(args[4], json!("downloads"));
        assert_eq!(f.mc_version, "1.21.4");
    }
    #[test]
    fn parsing_handles_long_text_and_horizon_install_state() {
        let value = json!({"hits":[{"id":"a","title":"A very long project name","categories":[{"name":"Performance"}],"cannot":"blocked","installed":true}]});
        let parsed = parse_search(&value, true);
        assert_eq!(parsed.items[0].category, "Performance");
        assert_eq!(parsed.items[0].compatible, Some(false));
        assert!(parsed.items[0].installed);
        assert!(!parsed.items[0].can_install);
    }
    #[test]
    fn backend_lists_filter_snapshots_and_map_names() {
        assert_eq!(
            parse_release_versions(
                &json!({"versions":[{"id":"1.21","type":"release"},{"id":"24w01a","type":"snapshot"}]})
            ),
            vec!["1.21"]
        );
        assert_eq!(
            parse_categories(&json!([{"slug":"magic","name":"Magic"}])),
            vec!["Magic"]
        );
        assert_eq!(parse_instances(&json!({"instances":[{"id":"n","name":"Northstar","type":"horizon","mc_version":"1.21.4"}]}))[0].horizon, true);
    }
    #[test]
    fn pages_append_and_horizon_disables_paging() {
        let mut current = SearchResults {
            items: vec![ResultItem {
                id: "a".into(),
                ..Default::default()
            }],
            has_more: true,
            total: 3,
        };
        append_page(
            &mut current,
            SearchResults {
                items: vec![ResultItem {
                    id: "b".into(),
                    ..Default::default()
                }],
                has_more: false,
                total: 3,
            },
        );
        assert_eq!(current.items.len(), 2);
        assert!(!current.has_more);
        let mut filters = Filters::default();
        assert!(advance_page(&mut filters).is_some());
        filters.loader = "horizon".into();
        assert!(advance_page(&mut filters).is_none());
    }
    #[test]
    fn installed_marks_match_source_and_project_id() {
        let mut results = SearchResults {
            items: vec![ResultItem {
                id: "p1".into(),
                source: "modrinth".into(),
                ..Default::default()
            }],
            ..Default::default()
        };
        mark_installed(
            &mut results,
            &json!([{"present":true,"source":"modrinth","project_id":"p1"}]),
        );
        assert!(results.items[0].installed);
    }
    #[test]
    fn compatibility_and_number_formatting_are_stable() {
        let values = vec![
            ResultItem {
                compatible: Some(false),
                ..Default::default()
            },
            ResultItem {
                compatible: Some(true),
                ..Default::default()
            },
        ];
        assert_eq!(filter_compatible(&values, false).len(), 1);
        assert_eq!(filter_compatible(&values, true).len(), 2);
        assert_eq!(format_downloads(1_240_000), "1.2M");
        assert_eq!(relative_time_from_seconds(7200), "2h ago");
    }
}
