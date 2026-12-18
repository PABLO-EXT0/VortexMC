//! services/content_plan.py: install planning: pick a version, follow required dependencies, say what will happen and
//! what could go wrong. A plan is pure data. Nothing is written until the applier runs it, and it re-plans from ids on
//! the backend, so the UI never supplies a URL to download.

use super::source::Source;
use super::store::ContentStore;
use super::types::{loaders_for, pick_best, safe_filename, version_compatible};
use serde_json::{json, Value};
use std::collections::{HashMap, HashSet, VecDeque};
use std::sync::Arc;
use vx_core::fsutil::inside;
use vx_core::VxResult;

pub const MAX_DEPTH: usize = 8;
pub const MAX_ITEMS: usize = 40;

pub fn problem(level: &str, code: &str, message: impl Into<String>, project_id: &str) -> Value {
    json!({"level": level, "code": code, "message": message.into(), "project_id": project_id})
}

pub fn describe_target(mc: &str, loaders: &[String]) -> String {
    let name = |l: &str| {
        match l {
            "fabric" => "Fabric",
            "quilt" => "Quilt",
            "forge" => "Forge",
            "neoforge" => "NeoForge",
            o => o,
        }
        .to_string()
    };
    format!("Minecraft {mc}")
        + &loaders
            .first()
            .map(|l| format!(" on {}", name(l)))
            .unwrap_or_default()
}

/// The build names its loaders and none of them is the instance's (a build that names none is not judged).
fn other_loader(version: &Value, loaders: &[String]) -> bool {
    let named = version["loaders"].as_array().is_some_and(|l| !l.is_empty());
    named && !version_compatible(version, "", loaders)
}

pub struct PlanRequest<'a> {
    pub instance: &'a Value,
    pub source: &'a str,
    pub project_id: &'a str,
    pub version_id: &'a str,
    pub kind: &'a str,
    pub folder: &'a str,
    /// "Add anyway": take a build for another Minecraft version when none fits. Never one for another loader.
    pub anyway: bool,
    pub download_ok: &'a dyn Fn(&str) -> bool,
}

pub struct Planner {
    pub sources: HashMap<String, Arc<dyn Source>>,
    pub store: Arc<ContentStore>,
}

fn s<'a>(v: &'a Value, k: &str) -> &'a str {
    v[k].as_str().unwrap_or("")
}

/// A CurseForge file its author keeps off third-party apps has no link. The same jar on Modrinth, matched by its
/// sha1, has one: that file replaces it (Modrinth's link, name and size; its sha1 is the same). Else `ver` as it was.
fn modrinth_copy(modrinth: Option<&dyn Source>, ver: Value) -> Value {
    let sha1 = s(&ver, "sha1");
    if ver["downloadable"] == true || s(&ver, "source") != "curseforge" || sha1.is_empty() {
        return ver;
    }
    let Some(mr) = modrinth else {
        return ver;
    };
    // a failed lookup leaves the file blocked, as it was before: never a reason to fail the whole plan
    let found = mr.files_by_hashes(&[sha1.to_string()]).unwrap_or_default();
    let Some(hit) = found
        .get(sha1)
        .filter(|h| vx_core::bridge::truthy(&h["url"]))
    else {
        return ver;
    };
    let mut out = ver.clone();
    out["source"] = json!("modrinth");
    out["project_id"] = hit["project_id"].clone();
    out["id"] = hit["version_id"].clone();
    out["downloadable"] = json!(true);
    out["file"] = json!({"name": hit["name"], "url": hit["url"], "size": hit["size"], "sha1": sha1, "sha512": hit["sha512"]});
    out
}

impl Planner {
    pub fn new(sources: HashMap<String, Arc<dyn Source>>, store: Arc<ContentStore>) -> Self {
        Self { sources, store }
    }

    pub fn plan(&self, r: PlanRequest) -> VxResult<Value> {
        let mc = s(r.instance, "mc_version");
        let loaders = loaders_for(r.kind, s(r.instance, "loader"));
        let client = self.sources[r.source].as_ref();
        let target = describe_target(mc, &loaders);
        let (mut items, mut problems): (Vec<Value>, Vec<Value>) = (vec![], vec![]);
        let mut seen: HashSet<String> = HashSet::new();
        let iid = s(r.instance, "id");
        let installed: HashSet<String> = self
            .store
            .read(iid)?
            .values()
            .filter(|e| e["source"] == r.source)
            .filter_map(|e| e["project_id"].as_str().map(String::from))
            .collect();
        let mut queue: VecDeque<(String, String, &str, usize)> = VecDeque::from([(
            r.project_id.to_string(),
            r.version_id.to_string(),
            "main",
            0,
        )]);
        while let Some((pid, vid, role, depth)) = queue.pop_front() {
            if seen.contains(&pid) {
                continue;
            }
            seen.insert(pid.clone());
            if items.len() >= MAX_ITEMS {
                problems.push(problem(
                    "blocking",
                    "too_many",
                    "This needs too many other projects to install automatically.",
                    "",
                ));
                break;
            }
            let Some(ver) = self.choose(
                client,
                &pid,
                &vid,
                role,
                mc,
                &loaders,
                &target,
                r.anyway,
                &mut problems,
            )?
            else {
                continue;
            };
            let pid = if s(&ver, "project_id").is_empty() {
                pid
            } else {
                s(&ver, "project_id").to_string()
            };
            // a file swapped for its Modrinth copy is recorded under Modrinth, not under the site that was asked
            let src = if s(&ver, "source").is_empty() {
                r.source
            } else {
                s(&ver, "source")
            };
            // a project asked for by slug is known only by its real id now: a dependency that leads back to it
            // must not plan it a second time
            seen.insert(pid.clone());
            let Some(item) = self.item(
                r.instance,
                src,
                &ver,
                role,
                r.folder,
                &mut problems,
                r.download_ok,
            )?
            else {
                continue;
            };
            items.push(item.clone());
            if depth >= MAX_DEPTH {
                continue;
            }
            let _ = pid;
            for dep in ver["deps"].as_array().into_iter().flatten() {
                let mut dep_pid = dep["project_id"]
                    .as_str()
                    .map(String::from)
                    .filter(|p| !p.is_empty());
                let ty = s(dep, "type");
                if ty == "incompatible" && dep_pid.as_ref().is_some_and(|p| installed.contains(p)) {
                    let p = dep_pid.clone().unwrap();
                    let title = if s(&item, "title").is_empty() {
                        s(&ver, "name")
                    } else {
                        s(&item, "title")
                    };
                    problems.push(problem("warning", "conflict",
                        format!("{title} does not work with a project you already have installed (id {p})."), &p));
                }
                if ty != "required" {
                    continue;
                }
                if dep_pid.is_none() && dep["version_id"].as_str().is_some_and(|v| !v.is_empty()) {
                    dep_pid = match client.version("", s(dep, "version_id")) {
                        Ok(v) => Some(s(&v, "project_id").to_string()).filter(|p| !p.is_empty()),
                        Err(e) if e.code == "not_found" || e.code == "validation" => None,
                        Err(e) => return Err(e),
                    };
                }
                if let Some(p) = dep_pid {
                    if !seen.contains(&p) {
                        queue.push_back((
                            p,
                            s(dep, "version_id").to_string(),
                            "dependency",
                            depth + 1,
                        ));
                    }
                }
            }
        }
        self.titles(&mut items);
        self.check_files(r.instance, &items, &mut problems)?;
        let ok = !problems.iter().any(|p| p["level"] == "blocking");
        let bytes: i64 = items
            .iter()
            .filter(|i| i["action"] != "skip")
            .map(|i| i["file"]["size"].as_i64().unwrap_or(0))
            .sum();
        Ok(
            json!({"instance_id": iid, "kind": r.kind, "source": r.source, "items": items, "problems": problems, "ok": ok, "bytes": bytes}),
        )
    }

    #[allow(clippy::too_many_arguments)]
    fn choose(
        &self,
        client: &dyn Source,
        pid: &str,
        vid: &str,
        role: &str,
        mc: &str,
        loaders: &[String],
        target: &str,
        anyway: bool,
        problems: &mut Vec<Value>,
    ) -> VxResult<Option<Value>> {
        let level = if role == "main" {
            "blocking"
        } else {
            "warning"
        };
        let mut refused = false;
        let found = (|| -> VxResult<Option<Value>> {
            let mut ver: Option<Value> = None;
            if !vid.is_empty() {
                let v = client.version(pid, vid)?;
                if !s(&v, "project_id").is_empty() && s(&v, "project_id") != pid {
                    return Err(vx_core::VxError::validation(
                        "That version belongs to another project",
                    ));
                }
                if other_loader(&v, loaders) {
                    if role == "main" {
                        problems.push(problem(
                            "blocking",
                            "wrong_loader",
                            format!(
                                "{} is made for another mod loader, not for {target}.",
                                s(&v, "name")
                            ),
                            pid,
                        ));
                        refused = true;
                        return Ok(None);
                    } // a pinned dependency for another loader: look for one that fits
                } else if !version_compatible(&v, mc, loaders) {
                    if role == "main" {
                        problems.push(problem(
                            "warning",
                            "incompatible_version",
                            format!(
                                "{} is not listed for {target}. It may not load.",
                                s(&v, "name")
                            ),
                            pid,
                        ));
                        ver = Some(v);
                    } // a pinned dependency that does not fit: look for one that does
                } else {
                    ver = Some(v);
                }
            }
            if ver.is_none() {
                ver = pick_best(&client.versions(pid, mc, loaders)?, mc, loaders);
            }
            if ver.is_none() && anyway {
                ver = pick_best(&client.versions(pid, "", loaders)?, "", loaders);
                if let Some(v) = &ver {
                    problems.push(problem(
                        "warning",
                        "incompatible_version",
                        format!(
                            "{} is not listed for {target}. It may not load.",
                            s(v, "name")
                        ),
                        pid,
                    ));
                }
            }
            Ok(ver)
        })();
        let ver = match found {
            Ok(v) => v,
            Err(e) if e.code == "not_found" => None,
            Err(e) => return Err(e),
        };
        if refused {
            return Ok(None);
        }
        let Some(ver) = ver else {
            let what = if role == "main" {
                "This project has".to_string()
            } else {
                format!("A required project (id {pid}) has")
            };
            problems.push(problem(
                level,
                "no_version",
                format!("{what} no build for {target}."),
                pid,
            ));
            return Ok(None);
        };
        let ver = modrinth_copy(self.sources.get("modrinth").map(|m| m.as_ref()), ver);
        if ver["downloadable"] != true {
            let what = if s(&ver, "source") == "curseforge" {
                "can only be downloaded from its CurseForge page"
            } else {
                "has no downloadable file"
            };
            problems.push(problem(
                level,
                "manual_download",
                format!("{} {what}.", s(&ver, "name")),
                pid,
            ));
            return Ok(None);
        }
        Ok(Some(ver))
    }

    fn item(
        &self,
        instance: &Value,
        source: &str,
        ver: &Value,
        role: &str,
        folder: &str,
        problems: &mut Vec<Value>,
        download_ok: &dyn Fn(&str) -> bool,
    ) -> VxResult<Option<Value>> {
        let file = &ver["file"];
        let level = if role == "main" {
            "blocking"
        } else {
            "warning"
        };
        let checked = safe_filename(&file["name"]).and_then(|name| {
            if download_ok(s(file, "url")) {
                Ok(name)
            } else {
                Err(vx_core::VxError::validation(format!(
                    "{name} is hosted outside the trusted download sites, so it was not offered."
                )))
            }
        });
        let name = match checked {
            Ok(n) => n,
            Err(e) => {
                problems.push(problem(level, "bad_file", e.message, s(ver, "project_id")));
                return Ok(None);
            }
        };
        let path = format!("{folder}/{name}");
        let have = self
            .store
            .find(s(instance, "id"), source, s(ver, "project_id"))?;
        let (mut action, mut replaces) = ("install", Value::Null);
        if let Some((hp, he)) = &have {
            if role == "dependency" || he["version_id"] == ver["id"] {
                action = "skip"; // a dependency you already have is left alone
            } else {
                action = "replace";
                if *hp != path {
                    replaces = json!(hp)
                }
            }
        }
        let number = if s(ver, "number").is_empty() {
            &ver["name"]
        } else {
            &ver["number"]
        };
        Ok(Some(
            json!({"role": role, "source": source, "project_id": ver["project_id"], "title": "", "version_id": ver["id"],
            "version": number, "channel": ver["channel"], "file": file, "path": path, "action": action, "replaces": replaces, "name": ver["name"]}),
        ))
    }

    /// Titles come from each item's own site (a Modrinth copy's project id means nothing on CurseForge).
    fn titles(&self, items: &mut [Value]) {
        let mut by_site: HashMap<String, Vec<String>> = HashMap::new();
        for i in items.iter() {
            by_site
                .entry(s(i, "source").to_string())
                .or_default()
                .push(s(i, "project_id").to_string());
        }
        let mut found: HashMap<(String, String), String> = HashMap::new();
        for (site, ids) in &by_site {
            let Some(client) = self.sources.get(site) else {
                continue;
            };
            // a missing title must never block an install
            for (id, t) in client.titles(ids).unwrap_or_default() {
                found.insert((site.clone(), id), t);
            }
        }
        for i in items {
            let key = (s(i, "source").to_string(), s(i, "project_id").to_string());
            let t = found
                .get(&key)
                .filter(|t| !t.is_empty())
                .cloned()
                .unwrap_or_else(|| {
                    if s(i, "name").is_empty() {
                        s(i, "project_id").to_string()
                    } else {
                        s(i, "name").to_string()
                    }
                });
            i["title"] = json!(t);
        }
    }

    fn check_files(
        &self,
        instance: &Value,
        items: &[Value],
        problems: &mut Vec<Value>,
    ) -> VxResult<()> {
        let iid = s(instance, "id");
        let game = self.store.instances.game_dir(iid)?;
        let tracked = self.store.read(iid)?;
        for i in items {
            let path = s(i, "path");
            if i["action"] == "install"
                && !tracked.contains_key(path)
                && inside(&game, path)?.exists()
            {
                problems.push(problem(
                    "warning",
                    "overwrite",
                    format!("{path} already exists and will be replaced."),
                    s(i, "project_id"),
                ));
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashMap;

    /// Modrinth holding one file, by sha1 (every other method is unused here).
    struct Mr;
    impl Source for Mr {
        fn files_by_hashes(&self, sha1s: &[String]) -> VxResult<HashMap<String, Value>> {
            Ok(sha1s
                .iter()
                .filter(|h| h.as_str() == "a".repeat(40))
                .map(|h| (h.clone(), json!({"project_id": "MRP", "version_id": "MRV", "name": "x.jar", "url": "https://cdn.modrinth.com/data/MRP/versions/MRV/x.jar", "size": 3, "sha512": null})))
                .collect())
        }
        fn search(
            &self,
            _: &str,
            _: &str,
            _: &str,
            _: &[String],
            _: &str,
            _: &str,
            _: i64,
            _: i64,
        ) -> VxResult<(Vec<Value>, i64, bool)> {
            Ok((vec![], 0, false))
        }
        fn versions(&self, _: &str, _: &str, _: &[String]) -> VxResult<Vec<Value>> {
            Ok(vec![])
        }
        fn version(&self, _: &str, _: &str) -> VxResult<Value> {
            Ok(Value::Null)
        }
        fn titles(&self, _: &[String]) -> VxResult<HashMap<String, String>> {
            Ok(HashMap::new())
        }
        fn categories(&self, _: &str) -> VxResult<Vec<Value>> {
            Ok(vec![])
        }
    }

    fn blocked(sha1: &str) -> Value {
        json!({"source": "curseforge", "project_id": "1", "id": "10", "name": "CF", "downloadable": false, "file": null, "sha1": sha1, "deps": []})
    }

    #[test]
    fn blocked_curseforge_file_uses_the_modrinth_copy_when_the_hash_matches() {
        let ver = modrinth_copy(Some(&Mr), blocked(&"a".repeat(40)));
        assert_eq!(
            (
                ver["source"].as_str(),
                ver["project_id"].as_str(),
                ver["id"].as_str(),
                ver["downloadable"].clone()
            ),
            (Some("modrinth"), Some("MRP"), Some("MRV"), json!(true))
        );
        assert_eq!(
            ver["file"]["url"],
            "https://cdn.modrinth.com/data/MRP/versions/MRV/x.jar"
        );
        assert_eq!(ver["file"]["sha1"], "a".repeat(40));
    }

    #[test]
    fn blocked_curseforge_file_stays_blocked_when_modrinth_lacks_the_hash() {
        let ver = modrinth_copy(Some(&Mr), blocked(&"b".repeat(40)));
        assert_eq!(
            (ver["source"].as_str(), ver["downloadable"].clone()),
            (Some("curseforge"), json!(false))
        );
        assert!(modrinth_copy(None, blocked(&"a".repeat(40)))["downloadable"] == false);
    }
}
