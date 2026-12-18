use serde::{Deserialize, Serialize};
use serde_json::Value;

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
    /// Source ids whose request failed (for example "curseforge"). Empty when every source answered.
    #[serde(default)]
    pub failed_sources: Vec<String>,
}

/// Display name for a source id, as the page shows it in "Couldn't reach <source>".
pub fn source_name(id: &str) -> String {
    match id {
        "curseforge" => "CurseForge".into(),
        "modrinth" => "Modrinth".into(),
        "horizon" => "Horizon".into(),
        "" => "the source".into(),
        other => other.to_string(),
    }
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Instance {
    pub id: String,
    pub name: String,
    pub loader: String,
    pub mc_version: String,
    pub horizon: bool,
}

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
        failed_sources: value
            .get("errors")
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
            .filter_map(|error| error.get("source").and_then(Value::as_str))
            .map(str::to_string)
            .collect(),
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
        .map(|item| (str_field(item, "source"), str_field(item, "project_id")))
        .collect();
    for result in &mut results.items {
        result.installed = installed.contains(&(result.source.clone(), result.id.clone()));
    }
}
pub fn parse_categories(value: &Value) -> Vec<String> {
    let mut categories: Vec<String> = value
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|item| {
            item.as_str()
                .or_else(|| item.get("name").and_then(Value::as_str))
                .map(str::to_string)
        })
        .collect();
    categories.retain(|name| name != "All categories");
    categories.insert(0, "All categories".into());
    categories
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

pub fn append_page(current: &mut SearchResults, next: SearchResults) {
    current.items.extend(next.items);
    current.categories = next.categories;
    current.has_more = next.has_more;
    current.total = next.total;
    current.failed_sources = next.failed_sources;
}

pub fn filter_compatible(items: &[ResultItem], show_incompatible: bool) -> Vec<ResultItem> {
    items
        .iter()
        .filter(|item| show_incompatible || item.compatible != Some(false))
        .cloned()
        .collect()
}
