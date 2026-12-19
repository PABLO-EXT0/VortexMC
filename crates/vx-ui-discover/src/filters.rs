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

/// The picker row that leaves the choice to `choose_version` (no build picked for that pack).
pub const DEFAULT_VERSION_LABEL: &str = "Newest compatible";

/// The picker rows for a pack's builds that can be downloaded: (label, version id), in list order. A build without
/// a name shows its id, and a repeated label gets " (2)", " (3)"... so every row picks its own build.
pub fn pack_version_rows(versions: &[Value]) -> Vec<(String, String)> {
    let mut rows: Vec<(String, String)> = vec![];
    for v in versions
        .iter()
        .filter(|v| v["downloadable"].as_bool() == Some(true))
    {
        let Some(id) = v["id"].as_str().filter(|s| !s.is_empty()) else {
            continue;
        };
        let name = v["name"]
            .as_str()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .unwrap_or(id);
        let mut label = name.to_string();
        let mut n = 2;
        while rows.iter().any(|(l, _)| *l == label) {
            label = format!("{name} ({n})");
            n += 1;
        }
        rows.push((label, id.to_string()));
    }
    rows
}

/// The build picked for each modpack in the results: the picker is open for one hit (`hit`) with its rows, and a
/// pick is kept per hit id until the next search. Nothing picked for a hit means the default (`choose_version`).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct PackPicks {
    hit: String,
    rows: Vec<(String, String)>,
    picked: std::collections::HashMap<String, (String, String)>,
}

impl PackPicks {
    /// The picker opens for `hit` with its rows.
    pub fn open(&mut self, hit: &str, rows: Vec<(String, String)>) {
        self.hit = hit.to_string();
        self.rows = rows;
    }
    pub fn rows(&self) -> &[(String, String)] {
        &self.rows
    }
    /// Applies the row labelled `label` to the open hit. Returns false when no row has that label.
    pub fn choose(&mut self, label: &str) -> bool {
        if label == DEFAULT_VERSION_LABEL {
            self.picked.remove(&self.hit);
            return true;
        }
        match self.rows.iter().find(|(l, _)| l == label).cloned() {
            Some((l, id)) => {
                self.picked.insert(self.hit.clone(), (id, l));
                true
            }
            None => false,
        }
    }
    /// The picked version id for `hit`, None for the default.
    pub fn version_id(&self, hit: &str) -> Option<String> {
        self.picked.get(hit).map(|(id, _)| id.clone())
    }
    /// The label shown on the hit's picker button.
    pub fn label(&self, hit: &str) -> String {
        self.picked
            .get(hit)
            .map(|(_, l)| l.clone())
            .unwrap_or_else(|| DEFAULT_VERSION_LABEL.to_string())
    }
    /// Forgets every pick (a new search replaces the hits they were made for).
    pub fn clear(&mut self) {
        self.hit.clear();
        self.rows.clear();
        self.picked.clear();
    }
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
            // Modrinth is the default provider; the Source menu can still switch to CurseForge.
            source: "modrinth".into(),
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
        // Horizon instances take resource packs and shaders from the sites: keep the kind (and the site) then.
        let packs =
            matches!(self.kind.as_str(), "resourcepack" | "shader") && self.loader != "horizon";
        if instance.horizon && packs {
            if self.source == "horizon" {
                self.source = "modrinth".into();
            }
        } else if instance.horizon {
            self.loader = "horizon".into();
            self.source = "horizon".into();
            self.kind = "horizon_mod".into();
        } else {
            if self.loader == "horizon" || self.kind == "horizon_mod" {
                self.source = "modrinth".into();
                self.kind = "mod".into();
            }
            // The loader filter follows the instance, as the Minecraft version already does. Vanilla has no loader
            // menu entry, so the current loader stays for it.
            let loader = instance.loader.to_ascii_lowercase();
            if matches!(loader.as_str(), "fabric" | "quilt" | "forge" | "neoforge") {
                self.loader = loader;
            } else if self.loader == "horizon" {
                self.loader = "fabric".into();
            }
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

#[cfg(test)]
mod pack_picker_tests {
    use super::*;
    use serde_json::json;

    fn build(id: &str, name: &str, downloadable: bool) -> Value {
        json!({"id": id, "name": name, "downloadable": downloadable})
    }

    #[test]
    fn rows_list_only_downloadable_builds_by_name_in_order() {
        let list = vec![
            build("f-1", "1.2.1.11", true),
            build("f-2", "1.2.1.10", false),
            build("f-3", "1.2.1.9", true),
        ];
        assert_eq!(
            pack_version_rows(&list),
            vec![
                ("1.2.1.11".to_string(), "f-1".to_string()),
                ("1.2.1.9".to_string(), "f-3".to_string()),
            ]
        );
    }

    #[test]
    fn rows_fall_back_to_the_id_and_number_repeated_names() {
        let list = vec![
            build("a", "", true),
            build("b", "  Hotfix ", true),
            build("c", "Hotfix", true),
            build("d", "Hotfix", true),
        ];
        let labels: Vec<String> = pack_version_rows(&list)
            .into_iter()
            .map(|(l, _)| l)
            .collect();
        assert_eq!(labels, ["a", "Hotfix", "Hotfix (2)", "Hotfix (3)"]);
    }

    #[test]
    fn picking_a_row_sets_that_hit_and_the_default_clears_it() {
        let mut picks = PackPicks::default();
        picks.open(
            "hit-1",
            vec![
                ("1.2.1.11".to_string(), "f-1".to_string()),
                ("1.2.1.10".to_string(), "f-2".to_string()),
            ],
        );
        assert!(picks.choose("1.2.1.10"));
        assert_eq!(picks.version_id("hit-1").as_deref(), Some("f-2"));
        assert_eq!(picks.label("hit-1"), "1.2.1.10");
        assert_eq!(picks.version_id("hit-2"), None, "a pick belongs to its hit");
        assert_eq!(picks.label("hit-2"), DEFAULT_VERSION_LABEL);

        assert!(picks.choose(DEFAULT_VERSION_LABEL));
        assert_eq!(picks.version_id("hit-1"), None);
        assert_eq!(picks.label("hit-1"), DEFAULT_VERSION_LABEL);
    }

    #[test]
    fn an_unknown_label_changes_nothing() {
        let mut picks = PackPicks::default();
        picks.open("hit-1", vec![("1.2.1.11".to_string(), "f-1".to_string())]);
        assert!(!picks.choose("9.9.9"));
        assert_eq!(picks.version_id("hit-1"), None);
    }

    #[test]
    fn a_new_search_forgets_every_pick() {
        let mut picks = PackPicks::default();
        picks.open("hit-1", vec![("1.2.1.11".to_string(), "f-1".to_string())]);
        assert!(picks.choose("1.2.1.11"));
        picks.clear();
        assert_eq!(picks.version_id("hit-1"), None);
        assert!(picks.rows().is_empty());
    }

    #[test]
    fn a_picked_build_reaches_the_install_choice_unchanged() {
        // The picker's id goes to choose_version, which installs exactly that build even when a newer one exists.
        let versions = vec![
            json!({"id": "f-2", "name": "1.2.1.10", "downloadable": true, "mc_versions": ["1.21.1"], "channel": "release", "date": "2026-04-01T00:00:00Z"}),
            json!({"id": "f-1", "name": "1.2.1.11", "downloadable": true, "mc_versions": ["1.21.1"], "channel": "release", "date": "2026-05-01T00:00:00Z"}),
        ];
        let mut picks = PackPicks::default();
        picks.open("hit-1", pack_version_rows(&versions));
        assert!(picks.choose("1.2.1.10"));
        let selected = picks.version_id("hit-1").unwrap_or_default();
        assert_eq!(
            choose_version(&versions, &selected, "1.21.1").as_deref(),
            Some("f-2")
        );
        // No pick: the newest for the filter, as before.
        let none = picks.version_id("hit-2").unwrap_or_default();
        assert_eq!(
            choose_version(&versions, &none, "1.21.1").as_deref(),
            Some("f-1")
        );
    }

    fn inst(horizon: bool) -> Instance {
        Instance {
            id: if horizon { "h1" } else { "n1" }.into(),
            name: "Lake".into(),
            loader: "fabric".into(),
            mc_version: "1.21.1".into(),
            horizon,
        }
    }

    fn with_kind(kind: &str, loader: &str) -> Filters {
        Filters {
            kind: kind.into(),
            loader: loader.into(),
            source: "modrinth".into(),
            ..Filters::default()
        }
    }

    #[test]
    fn packs_keep_their_kind_and_site_on_a_horizon_instance() {
        for kind in ["resourcepack", "shader"] {
            let mut f = with_kind(kind, "fabric");
            f.set_instance(&inst(true));
            assert_eq!(f.kind, kind);
            assert_eq!(f.source, "modrinth");
            assert_eq!(f.instance_id, "h1");
            assert!(!f.horizon(), "{kind} must search Modrinth or CurseForge");
        }
    }

    #[test]
    fn mods_and_the_horizon_loader_still_switch_to_horizon_mods() {
        let mut f = with_kind("mod", "fabric");
        f.set_instance(&inst(true));
        assert_eq!(
            (f.kind.as_str(), f.loader.as_str(), f.source.as_str()),
            ("horizon_mod", "horizon", "horizon")
        );
        let mut f = with_kind("resourcepack", "horizon");
        f.set_instance(&inst(true));
        assert_eq!(f.kind, "horizon_mod");
        assert!(f.horizon());
    }

    #[test]
    fn packs_go_back_to_a_normal_instance_untouched_and_horizon_mods_return_to_mods() {
        let mut f = with_kind("shader", "fabric");
        f.set_instance(&inst(false));
        assert_eq!((f.kind.as_str(), f.loader.as_str()), ("shader", "fabric"));
        let mut f = with_kind("horizon_mod", "horizon");
        f.set_instance(&inst(false));
        assert_eq!(
            (f.kind.as_str(), f.loader.as_str(), f.source.as_str()),
            ("mod", "fabric", "modrinth")
        );
    }
}
