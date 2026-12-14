//! What the registry browser shows (horizon_browser.py): search with filters, one project's page, and what is new.
//! Everything comes from `index.json`, which is untrusted: text is cut to size and stripped of control characters, and
//! images load only from the registry's own site, the one host the page's CSP lets through.

use crate::compat::CODE_FREE;
use crate::registry::{ext_of, Registry};
use regex::Regex;
use serde_json::{json, Map, Value};
use std::collections::BTreeSet;
use std::sync::{Arc, LazyLock};
use vx_core::{VxError, VxResult};

pub const IMAGE_HOSTS: &[&str] = &["horizon-rust.github.io"];
static CONTROL: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new("[\x00-\x08\x0b\x0c\x0e-\x1f\x7f\u{202a}-\u{202e}\u{2066}-\u{2069}]").unwrap()
});
pub const SHOTS: usize = 8;
pub const MAX_HITS: usize = 200;
pub const SORTS: &[&str] = &["downloads", "name", "newest"];

pub fn clean(value: &Value, limit: usize) -> String {
    value
        .as_str()
        .map(|s| crate::cut(&CONTROL.replace_all(s, ""), limit))
        .unwrap_or_default()
}

pub fn image_url(value: &Value) -> String {
    let Some(v) = value.as_str().filter(|v| v.chars().count() <= 500) else {
        return String::new();
    };
    match url::Url::parse(v) {
        Ok(u)
            if u.scheme() == "https"
                && u.host_str().is_some_and(|h| IMAGE_HOSTS.contains(&h))
                && u.username().is_empty()
                && u.password().is_none()
                && u.port().is_none() =>
        {
            v.to_string()
        }
        _ => String::new(),
    }
}

pub fn strings(value: &Value, count: usize, limit: usize) -> Vec<Value> {
    value
        .as_array()
        .map(|a| {
            a.iter()
                .take(count)
                .filter(|v| v.is_string())
                .map(|v| json!(clean(v, limit)))
                .collect()
        })
        .unwrap_or_default()
}

/// Why this version cannot be installed here, or "".
pub fn blocked(project: &Value, version: &Value) -> String {
    // only the new Rust source bundle (.hmod); .hnmod native mods install as before
    if project["kind"] == "native-mod"
        && version["file"]["name"]
            .as_str()
            .is_some_and(|n| n.ends_with(".hmod"))
    {
        return format!("{}.", crate::bundle::NEW_FORMAT);
    }
    if ext_of(&project["kind"]).is_none() {
        return format!(
            "VortexMC can't install {} files yet.",
            clean(&project["kind"], 32)
        );
    }
    if project["kind"] == "mod"
        && version["capabilities"]
            .as_array()
            .is_some_and(|c| c.iter().any(|x| !CODE_FREE.iter().any(|f| x == f)))
    {
        return "This mod holds code, which content mods can no longer run.".into();
    }
    String::new()
}

pub struct Browser {
    pub registry: Arc<Registry>,
}

impl Browser {
    fn hit(&self, p: &Value, v: &Value, installed: &Map<String, Value>) -> Value {
        let mut hit = self.registry.hit(p, v);
        let mine = installed.get(&crate::pystr(&p["id"]));
        let sha = crate::pystr(&v["file"]["sha256"]);
        hit["title"] = json!(clean(&hit["title"], 120));
        hit["summary"] = json!(clean(&hit["summary"], 200));
        hit["author"] = json!(clean(&hit["author"], 80));
        hit["icon"] = json!(image_url(&p["icon"]));
        hit["categories"] = json!(strings(&p["categories"], 3, 32));
        hit["published"] = json!(clean(&v["published"], 10));
        hit["hooks"] = if v["hooks"].is_i64() {
            v["hooks"].clone()
        } else {
            Value::Null
        };
        hit["cannot"] = json!(blocked(p, v));
        hit["installed"] = json!(mine.is_some());
        hit["has_update"] = json!(mine.is_some_and(|m| m["sha256"] != sha.as_str()));
        hit
    }

    fn installed(rows: &[Value]) -> Map<String, Value> {
        rows.iter()
            .filter(|r| vx_core::bridge::truthy(&r["id"]))
            .map(|r| (crate::pystr(&r["id"]), r.clone()))
            .collect()
    }

    pub fn search(
        &self,
        query: &str,
        kind: &str,
        category: &str,
        sort: &str,
        game: &str,
        rows: &[Value],
    ) -> VxResult<Value> {
        let words: Vec<String> = query
            .to_lowercase()
            .split_whitespace()
            .map(String::from)
            .collect();
        let installed = Self::installed(rows);
        let (mut hits, mut categories) = (Vec::new(), BTreeSet::new());
        for p in self.registry.projects(true)? {
            if ext_of(&p["kind"]).is_none() || (!kind.is_empty() && p["kind"] != kind) {
                continue;
            }
            let Some(version) = self.registry.newest(&p, game) else {
                continue;
            };
            categories.extend(
                strings(&p["categories"], 3, 32)
                    .into_iter()
                    .map(|c| crate::pystr(&c)),
            );
            let authors = strings(&p["authors"], 8, 80)
                .iter()
                .map(crate::pystr)
                .collect::<Vec<_>>()
                .join(" ");
            let t = format!(
                "{} {}",
                ["id", "name", "summary"]
                    .iter()
                    .map(|k| clean(&p[*k], 400))
                    .collect::<Vec<_>>()
                    .join(" ")
                    .to_lowercase(),
                authors.to_lowercase()
            );
            let in_cat = category.is_empty()
                || p["categories"]
                    .as_array()
                    .is_some_and(|c| c.iter().any(|x| x == category));
            if words.iter().all(|w| t.contains(w.as_str())) && in_cat {
                hits.push(self.hit(&p, &version, &installed));
            }
        }
        let title = |h: &Value| crate::pystr(&h["title"]).to_lowercase();
        match sort {
            "name" => hits.sort_by_key(title),
            "newest" => hits
                .sort_by(|a, b| crate::pystr(&b["published"]).cmp(&crate::pystr(&a["published"]))),
            _ => hits.sort_by(|a, b| {
                (-a["downloads"].as_i64().unwrap_or(0), title(a))
                    .cmp(&(-b["downloads"].as_i64().unwrap_or(0), title(b)))
            }),
        }
        hits.truncate(MAX_HITS);
        Ok(json!({"hits": hits, "categories": categories}))
    }

    pub fn detail(&self, project_id: &str, game: &str, rows: &[Value]) -> VxResult<Value> {
        let p = self.registry.project(project_id)?;
        let versions = Registry::versions(&p);
        let Some(newest) = self
            .registry
            .newest(&p, game)
            .or_else(|| versions.first().cloned())
        else {
            return Err(VxError::internal("no versions"));
        };
        let mut out = self.hit(&p, &newest, &Self::installed(rows));
        let mine = rows.iter().find(|r| r["id"] == p["id"]);
        let id = crate::pystr(&p["id"]);
        let fits = |v: &Value| !vx_core::bridge::truthy(&v["game"]) || v["game"] == game;
        let size = |v: &Value| {
            if v["file"]["size"].is_i64() {
                v["file"]["size"].clone()
            } else {
                json!(0)
            }
        };
        let shots: Vec<Value> = p["screenshots"]
            .as_array()
            .into_iter()
            .flatten()
            .take(SHOTS)
            .map(image_url)
            .filter(|u| !u.is_empty())
            .map(Value::from)
            .collect();
        let requires: Vec<Value> = newest["requires"]
            .as_array()
            .into_iter()
            .flatten()
            .take(64)
            .filter(|r| r.is_object())
            .map(|r| json!({"id": clean(&r["id"], 64), "version": clean(&r["version"], 64)}))
            .collect();
        let vs: Vec<Value> = versions.iter().take(20).map(|v| json!({
            "version": clean(&v["version"], 64), "published": clean(&v["published"], 10), "changelog": clean(&v["changelog"], 6000),
            "game": clean(&v["game"], 16), "size": size(v), "fits": fits(v),
            "revoked": self.registry.revoked(&id, &crate::pystr(&v["file"]["sha256"]), false).is_some(),
        })).collect();
        let extra = json!({
            "description": clean(&p["description"], 20_000), "tags": strings(&p["tags"], 10, 24), "owners": strings(&p["owners"], 8, 40),
            "screenshots": shots, "source_url": out["page"], "installed_version": mine.map(|m| m["version"].clone()).unwrap_or(json!("")),
            "game": clean(&newest["game"], 16), "game_ok": fits(&newest), "capabilities": strings(&newest["capabilities"], 16, 40),
            "side": clean(&newest["side"], 16), "requires": requires,
            "revoked": self.registry.revoked(&id, &crate::pystr(&newest["file"]["sha256"]), false).unwrap_or_default(),
            "versions": vs,
        });
        for (k, v) in extra.as_object().unwrap() {
            out[k] = v.clone();
        }
        Ok(out)
    }
}
