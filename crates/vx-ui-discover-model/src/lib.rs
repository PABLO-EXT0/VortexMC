//! Discover data model: parses search, instance and version responses into rows. Pure data, no UI.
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
                title: plain(&str_field(hit, "title")),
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
                summary: plain(&str_field(hit, "summary")),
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
            // "skipped" means the source has no such category, so it was not asked; that is not a failed source.
            .filter(|error| error.get("code").and_then(Value::as_str) != Some("skipped"))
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
    vx_ui_core::age::relative_age_compact(seconds_ago.max(0) as u64)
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

/// True when an instance's content listing (`list_installed_content` rows) already has the project `source`/`project_id`
/// on disk. Only rows whose file is still present count, so a mod the user deleted can be installed again. Matching is by
/// provider project id: an empty id never matches.
pub fn is_installed(listing: &Value, source: &str, project_id: &str) -> bool {
    !project_id.is_empty()
        && present_rows(listing).any(|item| {
            str_field(item, "source") == source && str_field(item, "project_id") == project_id
        })
}

/// `is_installed`, or the same mod installed from the other provider: a present row from a different source whose
/// title matches once case, spaces and punctuation are ignored (Sodium from CurseForge is Sodium on Modrinth).
pub fn is_installed_hit(listing: &Value, source: &str, project_id: &str, title: &str) -> bool {
    let key = title_key(title);
    is_installed(listing, source, project_id)
        || (key.len() >= 3
            && present_rows(listing).any(|item| {
                str_field(item, "source") != source && title_key(&str_field(item, "title")) == key
            }))
}

fn present_rows(listing: &Value) -> impl Iterator<Item = &Value> {
    listing
        .as_array()
        .into_iter()
        .flatten()
        .filter(|item| item.get("present").and_then(Value::as_bool) == Some(true))
}

fn title_key(title: &str) -> String {
    title
        .chars()
        .filter(|c| c.is_alphanumeric())
        .flat_map(char::to_lowercase)
        .collect()
}

/// Marks every result that the instance's listing already has. It only ever sets `installed`, so a flag the search
/// reply already carried stays set.
pub fn mark_installed(results: &mut SearchResults, listing: &Value) {
    for result in &mut results.items {
        if is_installed_hit(listing, &result.source, &result.id, &result.title) {
            result.installed = true;
        }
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

/// `text` without emoji. Authors put them in names; the launcher's font has none, and looking for one that does holds
/// the window up. A text made of nothing else stays as it is.
fn plain(text: &str) -> String {
    let emoji = |c: char| {
        matches!(c as u32,
            0x200D | 0x20E3 | 0x2190..=0x21FF | 0x2300..=0x23FF | 0x2460..=0x27BF
            | 0x2900..=0x2BFF | 0xFE00..=0xFE0F | 0x1F000..=0x1FFFF | 0xE0000..=0xE007F)
    };
    if !text.contains(emoji) {
        return text.to_owned();
    }
    let kept = text.replace(emoji, " ");
    let kept = kept.split_whitespace().collect::<Vec<_>>().join(" ");
    if kept.is_empty() {
        text.to_owned()
    } else {
        kept
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn listing() -> Value {
        json!([
            {"present": true, "source": "modrinth", "project_id": "AANobbMI", "title": "Sodium"},
            {"present": false, "source": "modrinth", "project_id": "gone", "title": "Deleted"},
            {"present": true, "source": "curseforge", "project_id": "361988", "title": "Rhino"},
            {"present": true, "source": "modrinth", "project_id": "", "title": "No id"}
        ])
    }

    #[test]
    fn a_present_project_matches_by_source_and_provider_id() {
        let l = listing();
        assert!(is_installed(&l, "modrinth", "AANobbMI"));
        assert!(is_installed(&l, "curseforge", "361988"));
    }

    #[test]
    fn the_same_id_from_another_provider_is_not_a_duplicate() {
        // 361988 is a CurseForge id; a Modrinth project with that string is a different project.
        assert!(!is_installed(&listing(), "modrinth", "361988"));
        assert!(!is_installed(&listing(), "curseforge", "AANobbMI"));
    }

    #[test]
    fn the_same_mod_from_the_other_provider_matches_by_title() {
        let l = listing();
        assert!(is_installed_hit(&l, "curseforge", "394468", "sodium"));
        assert!(is_installed_hit(&l, "modrinth", "x", "Rhino"));
        assert!(!is_installed_hit(&l, "modrinth", "x", "Sodium Extra"));
    }

    #[test]
    fn a_row_whose_file_is_gone_does_not_count_as_installed() {
        assert!(!is_installed(&listing(), "modrinth", "gone"));
    }

    #[test]
    fn an_empty_project_id_never_matches_anything() {
        assert!(!is_installed(&listing(), "modrinth", ""));
        assert!(!is_installed(&json!([]), "modrinth", ""));
        assert!(!is_installed(
            &json!({"not": "a list"}),
            "modrinth",
            "AANobbMI"
        ));
    }

    #[test]
    fn marking_sets_installed_on_matches_and_keeps_existing_flags() {
        let mut results = SearchResults {
            items: vec![
                ResultItem {
                    id: "AANobbMI".into(),
                    source: "modrinth".into(),
                    ..Default::default()
                },
                ResultItem {
                    id: "other".into(),
                    source: "modrinth".into(),
                    installed: true,
                    ..Default::default()
                },
                ResultItem {
                    id: "361988".into(),
                    source: "modrinth".into(),
                    ..Default::default()
                },
            ],
            ..Default::default()
        };
        mark_installed(&mut results, &listing());
        let flags: Vec<bool> = results.items.iter().map(|i| i.installed).collect();
        assert_eq!(flags, vec![true, true, false]);
    }

    #[test]
    fn a_horizon_result_is_marked_only_when_its_listing_row_matches() {
        let mut results = SearchResults {
            items: vec![ResultItem {
                id: "nova".into(),
                source: "horizon".into(),
                ..Default::default()
            }],
            ..Default::default()
        };
        mark_installed(
            &mut results,
            &json!([{"present": true, "source": "horizon", "project_id": "nova"}]),
        );
        assert!(results.items[0].installed);
    }

    #[test]
    fn horizon_results_keep_the_icon_the_registry_sends() {
        let value = json!({"hits": [{
            "id": "nova", "title": "Nova", "source": "horizon",
            "icon": "https://horizon-rust.github.io/horizon-mods/icons/nova.png"
        }]});
        let parsed = parse_search(&value, true);
        assert_eq!(
            parsed.items[0].icon,
            "https://horizon-rust.github.io/horizon-mods/icons/nova.png"
        );
    }

    #[test]
    fn names_lose_their_emoji_and_nothing_else() {
        assert_eq!(plain("Jade \u{1F50D}"), "Jade");
        assert_eq!(plain("\u{2728} Glow \u{2764}\u{FE0F} up"), "Glow up");
        assert_eq!(
            plain("Xaero's  \u{4E16}\u{754C}™"),
            "Xaero's  \u{4E16}\u{754C}™"
        );
        assert_eq!(plain("\u{1F525}"), "\u{1F525}");
    }
}
