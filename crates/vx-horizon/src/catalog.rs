//! One view's read of the registry index. The index is read once and indexed here, so every row of a view looks up its
//! file, project and revocation in a map instead of rescanning or re-cloning the index. The answers are the same as
//! `Registry::find_file`, `newest`, `revoked`, `projects` and `signature_status`, which other callers still use.

use crate::bundle::ID;
use crate::minisign::{check, read_key};
use crate::registry::Registry;
use serde_json::{json, Value};
use std::collections::HashMap;
use std::path::Path;

pub struct Catalog {
    /// the index's projects with a valid id, in index order
    projects: Vec<Value>,
    /// project id -> its first entry in `projects`
    by_id: HashMap<String, usize>,
    /// (mod id, sha256) -> (project index, version index in that project's `versions`) of the first entry with those bytes
    files: HashMap<(String, String), (usize, usize)>,
    /// mod id -> the revocations for it in index order: (sha256 it applies to, or None for all, and the reason)
    revoked: HashMap<String, Vec<(Option<String>, String)>>,
}

impl Catalog {
    /// Reads the index once. An unreadable index gives an empty catalog, as the registry's own lookups give nothing.
    pub fn load(registry: &Registry) -> Self {
        let mut index = registry.index(false).unwrap_or_else(|_| json!({}));
        let raw = match index["projects"].take() {
            Value::Array(list) => list,
            _ => Vec::new(),
        };
        let projects: Vec<Value> = raw
            .into_iter()
            .filter(|p| p["id"].as_str().is_some_and(|i| ID.is_match(i)))
            .collect();
        let mut by_id = HashMap::new();
        let mut files = HashMap::new();
        for (pi, p) in projects.iter().enumerate() {
            let id = p["id"].as_str().unwrap_or_default().to_string();
            by_id.entry(id.clone()).or_insert(pi);
            for (vi, v) in p["versions"].as_array().into_iter().flatten().enumerate() {
                if !v["file"].is_object() {
                    continue;
                }
                if let Some(sha) = v["file"]["sha256"].as_str() {
                    files
                        .entry((id.clone(), sha.to_string()))
                        .or_insert((pi, vi));
                }
            }
        }
        let revoked_list = index["revoked"].take();
        let mut revoked: HashMap<String, Vec<(Option<String>, String)>> = HashMap::new();
        for r in revoked_list
            .as_array()
            .into_iter()
            .flatten()
            .filter(|r| r.is_object())
        {
            let Some(id) = r["id"].as_str() else {
                continue;
            };
            let sha = if !vx_core::bridge::truthy(&r["sha256"]) {
                None
            } else if let Some(s) = r["sha256"].as_str() {
                Some(s.to_string())
            } else {
                continue; // a checksum that is not text never matches a file
            };
            let reason = if vx_core::bridge::truthy(&r["reason"]) {
                crate::pystr(&r["reason"])
            } else {
                "It was taken down.".into()
            };
            revoked
                .entry(id.to_string())
                .or_default()
                .push((sha, crate::cut(&reason, 300)));
        }
        Self {
            projects,
            by_id,
            files,
            revoked,
        }
    }

    /// The index entry the Mods table joins a row to, by its id.
    pub fn project(&self, id: &Value) -> Option<&Value> {
        id.as_str()
            .and_then(|s| self.by_id.get(s))
            .map(|&i| &self.projects[i])
    }

    /// The reason a mod's file (or, with no checksum, the mod) was taken down.
    pub fn revoked(&self, mod_id: &str, sha256: &str) -> Option<String> {
        self.revoked
            .get(mod_id)?
            .iter()
            .find(|(sha, _)| sha.as_deref().is_none_or(|s| s == sha256))
            .map(|(_, reason)| reason.clone())
    }

    /// The registry entry of exactly these bytes.
    pub fn find_file(&self, mod_id: &str, sha256: &str) -> Option<(&Value, &Value)> {
        let &(pi, vi) = self.files.get(&(mod_id.to_string(), sha256.to_string()))?;
        let project = &self.projects[pi];
        Some((project, &project["versions"][vi]))
    }

    /// The newest version for `game` that is not taken down, as `Registry::newest`.
    pub fn newest(&self, project: &Value, game: &str) -> Option<Value> {
        let id = crate::pystr(&project["id"]);
        project["versions"]
            .as_array()
            .into_iter()
            .flatten()
            .filter(|v| v["file"].is_object())
            .find(|v| {
                (game.is_empty() || v.get("game").is_none_or(Value::is_null) || v["game"] == game)
                    && self
                        .revoked(&id, &crate::pystr(&v["file"]["sha256"]))
                        .is_none()
            })
            .cloned()
    }

    /// Sets each row's `signature` and `revoked`. Each file is checked once here, against this catalog.
    pub fn annotate(&self, rows: &mut [Value], game_dir: &Path) {
        for row in rows.iter_mut() {
            let (id, sha) = (crate::pystr(&row["id"]), crate::pystr(&row["sha256"]));
            let has = !sha.is_empty();
            let path = game_dir.join(crate::pystr(&row["file"]));
            row["signature"] = json!(if has {
                self.signature(&id, &sha, &path)
            } else {
                "unsigned"
            });
            row["revoked"] = if has {
                json!(self.revoked(&id, &sha))
            } else {
                Value::Null
            };
        }
    }

    /// minisign | registry | unsigned, as `Registry::signature_status`.
    fn signature(&self, mod_id: &str, sha256: &str, path: &Path) -> &'static str {
        let Some((project, version)) = self.find_file(mod_id, sha256) else {
            return "unsigned";
        };
        if vx_core::bridge::truthy(&project["key"]) {
            let ok = read_key(&project["key"]).and_then(|k| {
                std::fs::read(path)
                    .map_err(|e| crate::fs_err(&e, path))
                    .and_then(|d| check(&d, &version["file"]["signature"], &k))
            });
            return if ok.is_ok() { "minisign" } else { "unsigned" };
        }
        "registry"
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Arc;
    use vx_net::downloader::Downloader;

    fn index() -> Value {
        json!({"schema": 1, "projects": [
            {"id": "alpha", "kind": "mod", "versions": [
                {"version": "1.0", "game": "1.21", "file": {"sha256": "aa", "name": "alpha-1.0.hmod"}},
                {"version": "1.1", "game": "1.21", "file": {"sha256": "bb"}},
                {"version": "1.2", "game": "1.20", "file": {"sha256": "cc"}},
                {"version": "1.3", "file": {"sha256": "dd"}},
                {"version": "0.9", "file": "not an object"}
            ]},
            {"id": "alpha", "versions": [{"version": "9", "file": {"sha256": "aa"}}]},
            {"id": "Bad Id", "versions": [{"version": "1", "file": {"sha256": "ee"}}]},
            {"id": "beta", "versions": [{"version": "2", "file": {"sha256": "ff"}}]}
        ], "revoked": [
            {"id": "alpha", "sha256": "bb", "reason": "bad"},
            {"id": "alpha", "sha256": "dd"},
            {"id": "beta"},
            {"id": "beta", "sha256": 5}
        ]})
    }

    #[test]
    fn answers_match_the_registry() {
        let reg = Registry::new(
            Path::new("unused"),
            Arc::new(Downloader::new(Arc::new(|| 1), None, None)),
        );
        *reg.index_override.lock().unwrap() = Some(index());
        let cat = Catalog::load(&reg);
        let shas = ["aa", "bb", "cc", "dd", "ee", "ff", "zz", ""];
        let projects = reg.projects(false).unwrap();
        for id in ["alpha", "beta", "Bad Id", "gamma"] {
            for sha in shas {
                let got = cat.find_file(id, sha).map(|(p, v)| (p.clone(), v.clone()));
                assert_eq!(got, reg.find_file(id, sha), "find_file {id} {sha}");
                assert_eq!(
                    cat.revoked(id, sha),
                    reg.revoked(id, sha, false),
                    "revoked {id} {sha}"
                );
            }
            let want = projects.iter().find(|p| p["id"] == id).cloned();
            assert_eq!(cat.project(&json!(id)).cloned(), want, "project {id}");
        }
        assert!(cat.project(&json!(3)).is_none());
        for p in &projects {
            for game in ["", "1.21", "1.20", "1.22"] {
                assert_eq!(cat.newest(p, game), reg.newest(p, game), "newest {game}");
            }
        }
        let mut rows = vec![
            json!({"id": "alpha", "sha256": "bb", "file": "mods/a.hmod"}),
            json!({"id": "beta", "sha256": "ff", "file": "mods/b.hmod"}),
            json!({"id": "alpha", "sha256": "", "file": "mods/c.hmod"}),
            json!({"id": 3, "sha256": "aa", "file": "mods/d.hmod"}),
        ];
        cat.annotate(&mut rows, Path::new("/nonexistent"));
        for row in &rows {
            let (id, sha) = (crate::pystr(&row["id"]), crate::pystr(&row["sha256"]));
            let path = Path::new("/nonexistent").join(crate::pystr(&row["file"]));
            let (sig, rev) = if sha.is_empty() {
                ("unsigned".to_string(), Value::Null)
            } else {
                (
                    reg.signature_status(&id, &sha, &path).to_string(),
                    json!(reg.revoked(&id, &sha, false)),
                )
            };
            assert_eq!(row["signature"], sig, "signature {id} {sha}");
            assert_eq!(row["revoked"], rev, "revoked {id} {sha}");
        }
    }
}
