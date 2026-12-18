use crate::Instance;
use serde_json::{json, Value};

/// Which build to install from a project's version list. A picked id is used when it is in `versions` (so an id
/// picked for another project is never applied here). Otherwise: the newest downloadable build whose game versions
/// contain `mc_version` (any game version when empty), release before beta before alpha, then newest first. `None`
/// when no build fits. Reads `id`, `mc_versions`, `channel`, `date` and `downloadable`, as the content bridge shapes them.
pub fn choose_version(versions: &[Value], selected: &str, mc_version: &str) -> Option<String> {
    if !selected.is_empty() && versions.iter().any(|v| v["id"].as_str() == Some(selected)) {
        return Some(selected.to_string());
    }
    let channel_rank = |v: &Value| match v["channel"].as_str().unwrap_or("") {
        "release" => 0,
        "beta" => 1,
        "alpha" => 2,
        _ => 3,
    };
    versions
        .iter()
        .filter(|v| v["downloadable"].as_bool() == Some(true))
        .filter(|v| {
            mc_version.is_empty()
                || v["mc_versions"]
                    .as_array()
                    .is_some_and(|list| list.iter().any(|g| g.as_str() == Some(mc_version)))
        })
        .max_by(|a, b| {
            channel_rank(b).cmp(&channel_rank(a)).then_with(|| {
                a["date"]
                    .as_str()
                    .unwrap_or("")
                    .cmp(b["date"].as_str().unwrap_or(""))
            })
        })
        .and_then(|v| v["id"].as_str().map(String::from))
}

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
/// The bridge takes a category slug (lowercase, dashed) and rejects anything else; "All categories" means none.
pub fn category_from_label(label: &str) -> String {
    if label == "All categories" || label.trim().is_empty() {
        return String::new();
    }
    label
        .trim()
        .to_ascii_lowercase()
        .split_whitespace()
        .collect::<Vec<_>>()
        .join("-")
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

#[derive(Clone, Debug, PartialEq)]
pub struct Filters {
    pub query: String,
    pub kind: String,
    pub source: String,
    pub loader: String,
    pub mc_version: String,
    /// The build the user picked for the install; empty means the newest that fits `mc_version`.
    pub version_id: String,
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
            version_id: String::new(),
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
                    json!("native-mod"),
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

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn v(id: &str, mc: &[&str], date: &str, channel: &str, downloadable: bool) -> Value {
        json!({"id": id, "mc_versions": mc, "date": date, "channel": channel, "downloadable": downloadable})
    }

    fn list() -> Vec<Value> {
        vec![
            v(
                "pack-1.2.1.11",
                &["1.21.1"],
                "2026-05-01T00:00:00Z",
                "release",
                true,
            ),
            v(
                "pack-1.2.1.10",
                &["1.21.1"],
                "2026-04-01T00:00:00Z",
                "release",
                true,
            ),
            v(
                "pack-1.2.2.0",
                &["1.21.4"],
                "2026-06-01T00:00:00Z",
                "release",
                true,
            ),
            v(
                "pack-beta",
                &["1.21.1"],
                "2026-06-10T00:00:00Z",
                "beta",
                true,
            ),
            v(
                "pack-no-file",
                &["1.21.1"],
                "2026-06-20T00:00:00Z",
                "release",
                false,
            ),
        ]
    }

    #[test]
    fn picked_version_is_used_even_when_newer_builds_exist() {
        assert_eq!(
            choose_version(&list(), "pack-1.2.1.10", "1.21.1").as_deref(),
            Some("pack-1.2.1.10")
        );
        assert_eq!(
            choose_version(&list(), "pack-1.2.1.10", "").as_deref(),
            Some("pack-1.2.1.10")
        );
    }

    #[test]
    fn picked_id_from_another_project_is_ignored() {
        assert_eq!(
            choose_version(&list(), "someone-elses-build", "1.21.1").as_deref(),
            Some("pack-1.2.1.11")
        );
    }

    #[test]
    fn game_version_filter_picks_newest_release_for_that_game_version() {
        assert_eq!(
            choose_version(&list(), "", "1.21.1").as_deref(),
            Some("pack-1.2.1.11")
        );
        assert_eq!(
            choose_version(&list(), "", "1.21.4").as_deref(),
            Some("pack-1.2.2.0")
        );
    }

    #[test]
    fn nothing_selected_and_no_filter_picks_newest_release_overall() {
        assert_eq!(
            choose_version(&list(), "", "").as_deref(),
            Some("pack-1.2.2.0")
        );
    }

    #[test]
    fn beta_only_chosen_when_no_release_fits_and_undownloadable_is_skipped() {
        let versions = vec![
            v(
                "beta-new",
                &["1.21.1"],
                "2026-06-10T00:00:00Z",
                "beta",
                true,
            ),
            v(
                "release-no-file",
                &["1.21.1"],
                "2026-06-20T00:00:00Z",
                "release",
                false,
            ),
        ];
        assert_eq!(
            choose_version(&versions, "", "1.21.1").as_deref(),
            Some("beta-new")
        );
    }

    #[test]
    fn no_fitting_build_gives_none() {
        assert_eq!(choose_version(&list(), "", "1.20.1"), None);
        assert_eq!(choose_version(&[], "", ""), None);
    }
}
