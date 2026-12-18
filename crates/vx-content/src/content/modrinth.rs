//! services/modrinth.py: Modrinth API v2: search, versions, projects. No key needed; every call is cached and the web
//! client backs off on the rate-limit headers.

use super::source::Source;
use super::types::check_ref;
use serde_json::{json, Map, Value};
use std::collections::HashMap;
use std::sync::Arc;
use vx_core::{VxError, VxResult};
use vx_net::apicache::ApiCache;
use vx_net::webapi::WebApi;

pub const API: &str = "https://api.modrinth.com/v2";
pub const SEARCH_TTL: f64 = 600.0;
pub const VERSIONS_TTL: f64 = 1800.0;
pub const TAGS_TTL: f64 = 86400.0;
const SKIP_FILE_TYPES: [&str; 4] = ["sources-jar", "dev-jar", "javadoc-jar", "signature"];
const LOADER_TAGS: [&str; 4] = ["fabric", "quilt", "forge", "neoforge"];

/// Facets are an array of arrays: inner lists are OR, outer lists are AND. Data packs are mods whose loader is
/// "datapack" on Modrinth, so they are found through categories.
pub fn build_facets(kind: &str, mc: &str, loaders: &[String], category: &str) -> String {
    let mut groups: Vec<Vec<String>> = vec![vec![format!(
        "project_type:{}",
        if kind == "datapack" { "mod" } else { kind }
    )]];
    if kind == "datapack" {
        groups.push(vec!["categories:datapack".into()])
    }
    if !mc.is_empty() {
        groups.push(vec![format!("versions:{mc}")])
    }
    if !loaders.is_empty() {
        groups.push(loaders.iter().map(|x| format!("categories:{x}")).collect())
    }
    if !category.is_empty() {
        groups.push(vec![format!("categories:{category}")])
    }
    vx_core::pyjson::dumps(&json!(groups), vx_core::pyjson::Style::Default)
}

fn text(v: &Value) -> String {
    v.as_str().unwrap_or("").to_string()
}

fn or_str(a: &Value, b: &Value) -> String {
    if vx_core::bridge::truthy(a) {
        crate::pystr(a)
    } else {
        crate::pystr(b)
    }
}

pub fn hit(h: &Value, kind: &str) -> Value {
    let slug = if vx_core::bridge::truthy(&h["slug"]) {
        h["slug"].clone()
    } else {
        h["project_id"].clone()
    };
    let slug_s = if vx_core::bridge::truthy(&slug) {
        crate::pystr(&slug)
    } else {
        String::new()
    };
    let list = |k: &str| h[k].as_array().cloned().unwrap_or_default();
    json!({"source": "modrinth", "id": if vx_core::bridge::truthy(&h["project_id"]) { crate::pystr(&h["project_id"]) } else { String::new() }, "slug": slug_s, "kind": kind,
        "title": text(&h["title"]), "summary": text(&h["description"]), "author": text(&h["author"]), "icon": text(&h["icon_url"]),
        "downloads": h["downloads"].as_i64().unwrap_or(0), "categories": list("display_categories").into_iter().take(4).collect::<Vec<_>>(),
        "mc_versions": list("versions"), "loaders": list("categories").into_iter().filter(|c| LOADER_TAGS.contains(&c.as_str().unwrap_or(""))).collect::<Vec<_>>(),
        "updated": text(&h["date_modified"]),
        "page": if slug_s.is_empty() { String::new() } else { format!("https://modrinth.com/{kind}/{slug_s}") }})
}

pub fn version(v: &Value) -> Value {
    let files: Vec<&Value> = v["files"]
        .as_array()
        .into_iter()
        .flatten()
        .filter(|f| {
            f.is_object()
                && !f["file_type"]
                    .as_str()
                    .is_some_and(|t| SKIP_FILE_TYPES.contains(&t))
        })
        .collect();
    let chosen = files
        .iter()
        .find(|f| vx_core::bridge::truthy(&f["primary"]))
        .or(files.first());
    let file = chosen.filter(|c| vx_core::bridge::truthy(&c["url"]) && vx_core::bridge::truthy(&c["filename"]))
        .map(|c| json!({"name": c["filename"], "url": c["url"], "size": c["size"], "sha1": c["hashes"]["sha1"]}));
    let deps: Vec<Value> = v["dependencies"].as_array().into_iter().flatten()
        .filter(|d| d.is_object() && (vx_core::bridge::truthy(&d["project_id"]) || vx_core::bridge::truthy(&d["version_id"])))
        .map(|d| json!({"project_id": d["project_id"], "version_id": d["version_id"],
            "type": if vx_core::bridge::truthy(&d["dependency_type"]) { crate::pystr(&d["dependency_type"]).to_lowercase() } else { "required".into() }})).collect();
    let nm = if vx_core::bridge::truthy(&v["name"]) {
        &v["name"]
    } else {
        &v["version_number"]
    };
    json!({"source": "modrinth", "project_id": if vx_core::bridge::truthy(&v["project_id"]) { crate::pystr(&v["project_id"]) } else { String::new() },
        "id": if vx_core::bridge::truthy(&v["id"]) { crate::pystr(&v["id"]) } else { String::new() },
        "name": if vx_core::bridge::truthy(nm) { nm.clone() } else { json!("") }, "number": text(&v["version_number"]),
        "channel": if vx_core::bridge::truthy(&v["version_type"]) { v["version_type"].clone() } else { json!("release") },
        "date": text(&v["date_published"]), "mc_versions": v["game_versions"].as_array().cloned().unwrap_or_default(),
        "loaders": v["loaders"].as_array().cloned().unwrap_or_default(), "downloadable": file.is_some(), "file": file.unwrap_or(Value::Null), "deps": deps})
}

fn list(data: &Value, what: &str) -> VxResult<Vec<Value>> {
    data.as_array()
        .cloned()
        .ok_or_else(|| VxError::network(format!("Modrinth sent invalid {what}")))
}

fn params(pairs: &[(&str, Value)]) -> Map<String, Value> {
    pairs
        .iter()
        .map(|(k, v)| (k.to_string(), v.clone()))
        .collect()
}

pub struct Modrinth {
    pub http: WebApi,
}

impl Modrinth {
    pub fn new(cache: Arc<ApiCache>, base: &str) -> Self {
        Self {
            http: WebApi::new("Modrinth", base, cache, None),
        }
    }

    /// `{sha1: {project_id, version_id, name, url, size, sha512}}` for files Modrinth knows (used by pack export).
    pub fn files_by_hashes(&self, sha1s: &[String]) -> VxResult<HashMap<String, Value>> {
        let mut out = HashMap::new();
        for chunk in sha1s.chunks(200) {
            let body = self.http.post(
                "version_files",
                &json!({"hashes": chunk, "algorithm": "sha1"}),
            )?;
            let Some(o) = body.as_object() else {
                return Err(VxError::network("Modrinth sent invalid file data"));
            };
            for (digest, v) in o {
                if !v.is_object() {
                    continue;
                }
                let f = v["files"]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .find(|x| x.is_object() && x["hashes"]["sha1"] == digest.as_str());
                if let Some(f) = f.filter(|f| vx_core::bridge::truthy(&f["url"])) {
                    out.insert(digest.clone(), json!({"project_id": or_str(&v["project_id"], &json!("")), "version_id": or_str(&v["id"], &json!("")),
                        "name": text(&f["filename"]), "url": f["url"], "size": f["size"], "sha512": f["hashes"]["sha512"]}));
                }
            }
        }
        Ok(out)
    }
}

impl Source for Modrinth {
    fn http(&self) -> Option<&vx_net::webapi::WebApi> {
        Some(&self.http)
    }

    fn files_by_hashes(&self, sha1s: &[String]) -> VxResult<HashMap<String, Value>> {
        Modrinth::files_by_hashes(self, sha1s) // the inherent method
    }

    fn search(
        &self,
        query: &str,
        kind: &str,
        mc: &str,
        loaders: &[String],
        category: &str,
        sort: &str,
        offset: i64,
        limit: i64,
    ) -> VxResult<(Vec<Value>, i64, bool)> {
        let (data, stale) = self.http.get(
            "search",
            Some(&params(&[
                ("query", json!(query)),
                ("facets", json!(build_facets(kind, mc, loaders, category))),
                ("index", json!(sort)),
                ("offset", json!(offset)),
                ("limit", json!(limit)),
            ])),
            SEARCH_TTL,
        )?;
        let Some(hits) = data["hits"].as_array() else {
            return Err(VxError::network("Modrinth sent invalid search results"));
        };
        Ok((
            hits.iter()
                .filter(|h| h.is_object() && vx_core::bridge::truthy(&h["project_id"]))
                .map(|h| hit(h, kind))
                .collect(),
            data["total_hits"].as_i64().unwrap_or(0),
            stale,
        ))
    }

    fn versions(&self, project_id: &str, mc: &str, loaders: &[String]) -> VxResult<Vec<Value>> {
        let p = params(&[
            ("include_changelog", json!("false")),
            (
                "game_versions",
                if mc.is_empty() {
                    json!("")
                } else {
                    json!(vx_core::pyjson::dumps(
                        &json!([mc]),
                        vx_core::pyjson::Style::Default
                    ))
                },
            ),
            (
                "loaders",
                if loaders.is_empty() {
                    json!("")
                } else {
                    json!(vx_core::pyjson::dumps(
                        &json!(loaders),
                        vx_core::pyjson::Style::Default
                    ))
                },
            ),
        ]);
        let (data, _) = self.http.get(
            &format!(
                "project/{}/version",
                check_ref(&json!(project_id), "project id")?
            ),
            Some(&p),
            VERSIONS_TTL,
        )?;
        Ok(list(&data, "versions")?
            .iter()
            .filter(|v| v.is_object())
            .map(version)
            .collect())
    }

    fn version(&self, _project_id: &str, version_id: &str) -> VxResult<Value> {
        let (data, _) = self.http.get(
            &format!("version/{}", check_ref(&json!(version_id), "version id")?),
            None,
            VERSIONS_TTL,
        )?;
        if !data.is_object() {
            return Err(VxError::network("Modrinth sent an invalid version"));
        }
        Ok(version(&data))
    }

    fn titles(&self, ids: &[String]) -> VxResult<HashMap<String, String>> {
        if ids.is_empty() {
            return Ok(HashMap::new());
        }
        for i in ids {
            check_ref(&json!(i), "project id")?;
        }
        let (data, _) = self.http.get(
            "projects",
            Some(&params(&[(
                "ids",
                json!(vx_core::pyjson::dumps(
                    &json!(ids),
                    vx_core::pyjson::Style::Default
                )),
            )])),
            TAGS_TTL,
        )?;
        Ok(list(&data, "projects")?
            .iter()
            .filter(|p| p.is_object())
            .map(|p| (crate::pystr(&p["id"]), text(&p["title"])))
            .collect())
    }

    fn categories(&self, kind: &str) -> VxResult<Vec<Value>> {
        let (data, _) = self.http.get("tag/category", None, TAGS_TTL)?;
        let wanted = if kind == "datapack" { "mod" } else { kind };
        Ok(list(&data, "categories")?
            .iter()
            .filter(|c| {
                c.is_object()
                    && c["project_type"] == wanted
                    && !c["name"].as_str().is_some_and(|n| LOADER_TAGS.contains(&n))
            })
            .map(|c| {
                let n = crate::pystr(&c["name"]);
                json!({"slug": n, "name": title_case(&n.replace('-', " "))})
            })
            .collect())
    }
}

/// Python's `str.title()` for ASCII category names.
pub fn title_case(s: &str) -> String {
    let (mut out, mut start) = (String::new(), true);
    for c in s.chars() {
        if c.is_alphabetic() {
            if start {
                out.extend(c.to_uppercase())
            } else {
                out.extend(c.to_lowercase())
            }
            start = false;
        } else {
            out.push(c);
            start = true;
        }
    }
    out
}
