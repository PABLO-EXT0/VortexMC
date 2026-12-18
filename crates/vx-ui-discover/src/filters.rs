use crate::Instance;
use serde_json::{json, Value};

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
