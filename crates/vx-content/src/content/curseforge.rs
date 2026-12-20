//! services/curseforge.py: CurseForge API v1, reached through our own Cloudflare Worker proxy (proxy/), which holds the
//! API key and adds `x-api-key`: this client never has or sends a key. `modLoaderType` is only honoured together with `gameVersion`. A file's `downloadUrl` is null when its author
//! disallows distribution through third-party apps: we then never guess a CDN link.

use super::source::Source;
use super::types::check_num;
use regex::Regex;
use serde_json::{json, Map, Value};
use std::collections::HashMap;
use std::sync::{Arc, LazyLock};
use vx_core::{VxError, VxResult};
use vx_net::apicache::ApiCache;
use vx_net::webapi::WebApi;

/// The upstream API the proxy forwards to (documentation only; the client talks to the proxy base URL).
pub const API: &str = "https://api.curseforge.com/v1";
pub const GAME_ID: i64 = 432;
pub const SEARCH_TTL: f64 = 600.0;
pub const FILES_TTL: f64 = 1800.0;
pub const TAGS_TTL: f64 = 86400.0;
pub const PAGE_SIZE_MAX: i64 = 50;
pub const INDEX_CAP: i64 = 10_000;
pub const BATCH: usize = 100;
static MC_VERSION: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^\d[\w.+-]*$").unwrap());

pub fn class_id(kind: &str) -> i64 {
    match kind {
        "mod" => 6,
        "modpack" => 4471,
        "resourcepack" => 12,
        "shader" => 6552,
        "world" => 17,
        _ => 6945,
    }
}
pub fn loader_type(l: &str) -> Option<i64> {
    match l {
        "forge" => Some(1),
        "fabric" => Some(4),
        "quilt" => Some(5),
        "neoforge" => Some(6),
        _ => None,
    }
}
fn loader_name(n: i64) -> Option<&'static str> {
    match n {
        1 => Some("forge"),
        4 => Some("fabric"),
        5 => Some("quilt"),
        6 => Some("neoforge"),
        _ => None,
    }
}
fn sort_field(sort: &str, query: &str) -> i64 {
    match sort {
        "downloads" => 6,
        "updated" => 3,
        "newest" => 11,
        _ => {
            if query.is_empty() {
                6
            } else {
                2
            }
        }
    }
}
fn release(n: &Value) -> &'static str {
    match n.as_i64() {
        Some(1) => "release",
        Some(2) => "beta",
        Some(3) => "alpha",
        _ => "release",
    }
}
fn relation(n: &Value) -> &'static str {
    match n.as_i64() {
        Some(3) => "required",
        Some(2) | Some(4) => "optional",
        Some(5) => "incompatible",
        Some(1) | Some(6) => "embedded",
        _ => "unknown",
    }
}
/// class id -> folder, for files named by id in a modpack
pub fn pack_folder(class_id: &Value) -> Option<&'static str> {
    match class_id.as_i64() {
        Some(6) => Some("mods"),
        Some(12) => Some("resourcepacks"),
        Some(6552) => Some("shaderpacks"),
        _ => None,
    }
}

/// The other CurseForge CDN host that serves the same file. Only for the exact shape
/// `https://edge.forgecdn.net/files/<digits>/<digits>/<name>` (or `mediafilez`); any other link gets no mirror.
pub fn cf_mirrors(url: &str) -> Vec<String> {
    const EDGE: &str = "https://edge.forgecdn.net/files/";
    const MEDIA: &str = "https://mediafilez.forgecdn.net/files/";
    let (rest, other) = if let Some(r) = url.strip_prefix(EDGE) {
        (r, MEDIA)
    } else if let Some(r) = url.strip_prefix(MEDIA) {
        (r, EDGE)
    } else {
        return vec![];
    };
    let digits = |s: &str| !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit());
    let name_ok = |s: &str| {
        !s.is_empty()
            && !s.starts_with('.')
            && s.bytes()
                .all(|b| b.is_ascii_alphanumeric() || b"._-%+~".contains(&b))
    };
    match rest.split('/').collect::<Vec<_>>().as_slice() {
        [a, b, name] if digits(a) && digits(b) && name_ok(name) => vec![format!("{other}{rest}")],
        _ => vec![],
    }
}

fn t(v: &Value) -> String {
    v.as_str().unwrap_or("").to_string()
}

/// A project's picture: the thumbnail of its `logo`, else the logo itself.
fn icon_of(logo: &Value) -> String {
    if vx_core::bridge::truthy(&logo["thumbnailUrl"]) {
        t(&logo["thumbnailUrl"])
    } else {
        t(&logo["url"])
    }
}

pub fn hit(m: &Value, kind: &str) -> Value {
    let logo = if m["logo"].is_object() {
        &m["logo"]
    } else {
        &Value::Null
    };
    let authors: Vec<String> = m["authors"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|a| {
            a["name"]
                .as_str()
                .filter(|n| !n.is_empty())
                .map(String::from)
        })
        .collect();
    let links = if m["links"].is_object() {
        &m["links"]
    } else {
        &Value::Null
    };
    let builds: Vec<Value> = m["latestFilesIndexes"]
        .as_array()
        .into_iter()
        .flatten()
        .filter(|i| i.is_object() && vx_core::bridge::truthy(&i["gameVersion"]))
        .map(|i| {
            json!([
                crate::pystr(&i["gameVersion"]),
                i["modLoader"]
                    .as_i64()
                    .and_then(loader_name)
                    .map(|n| json!(n))
                    .unwrap_or(Value::Null)
            ])
        })
        .collect();
    let categories: Vec<Value> = m["categories"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|c| {
            c["name"]
                .as_str()
                .filter(|n| !n.is_empty())
                .map(|n| json!(n))
        })
        .collect();
    let mut mcv: Vec<String> = builds.iter().map(|b| t(&b[0])).collect();
    mcv.sort();
    mcv.dedup();
    let mut ldr: Vec<String> = builds
        .iter()
        .filter_map(|b| b[1].as_str().map(String::from))
        .collect();
    ldr.sort();
    ldr.dedup();
    let icon = icon_of(logo);
    json!({"source": "curseforge", "id": if vx_core::bridge::truthy(&m["id"]) { crate::pystr(&m["id"]) } else { String::new() }, "slug": t(&m["slug"]), "kind": kind,
        "title": t(&m["name"]), "summary": t(&m["summary"]), "author": authors.iter().take(2).cloned().collect::<Vec<_>>().join(", "),
        "icon": icon, "downloads": m["downloadCount"].as_i64().unwrap_or(0), "categories": categories.into_iter().take(4).collect::<Vec<_>>(),
        "builds": builds, "mc_versions": mcv, "loaders": ldr, "updated": t(&m["dateModified"]), "page": t(&links["websiteUrl"]),
        "manual": kind == "world" || m["allowModDistribution"] == false})
}

fn hashes(f: &Value) -> HashMap<i64, Value> {
    f["hashes"]
        .as_array()
        .into_iter()
        .flatten()
        .filter(|h| h.is_object())
        .filter_map(|h| Some((h["algo"].as_i64()?, h["value"].clone())))
        .collect()
}

/// The SHA-1 CurseForge lists for a file, when it is well formed (40 hex digits). Anything else is `null`.
fn sha1_of(hs: &HashMap<i64, Value>) -> Value {
    hs.get(&1)
        .and_then(Value::as_str)
        .filter(|h| h.len() == 40 && h.bytes().all(|b| b.is_ascii_hexdigit()))
        .map_or(Value::Null, |h| json!(h.to_lowercase()))
}

/// The MD5 CurseForge lists for a file (algo 2), when it is well formed (32 hex digits). Anything else is `null`.
fn md5_of(hs: &HashMap<i64, Value>) -> Value {
    hs.get(&2)
        .and_then(Value::as_str)
        .filter(|h| h.len() == 32 && h.bytes().all(|b| b.is_ascii_hexdigit()))
        .map_or(Value::Null, |h| json!(h.to_lowercase()))
}

/// A file can be downloaded safely only with something to check it against: its SHA-1 or MD5, else its listed size
/// (the downloader then refuses a file of another size). Without any of these, the file is not offered.
fn checkable(sha1: &Value, md5: &Value, size: &Value) -> bool {
    sha1.is_string() || md5.is_string() || size.as_u64().is_some_and(|s| s > 0)
}

pub fn version(f: &Value, project_id: &str) -> Value {
    let game: Vec<String> = f["gameVersions"]
        .as_array()
        .into_iter()
        .flatten()
        .map(crate::pystr)
        .collect();
    let sha1 = sha1_of(&hashes(f));
    let md5 = md5_of(&hashes(f));
    let file = (vx_core::bridge::truthy(&f["downloadUrl"]) && vx_core::bridge::truthy(&f["fileName"]) && checkable(&sha1, &md5, &f["fileLength"]))
        .then(|| json!({"name": f["fileName"], "url": f["downloadUrl"], "mirrors": f["downloadUrl"].as_str().map(cf_mirrors).unwrap_or_default(), "size": f["fileLength"], "sha1": sha1, "md5": md5}));
    let deps: Vec<Value> = f["dependencies"].as_array().into_iter().flatten().filter(|d| d.is_object() && vx_core::bridge::truthy(&d["modId"]))
        .map(|d| json!({"project_id": crate::pystr(&d["modId"]), "version_id": null, "type": relation(&d["relationType"])})).collect();
    let name = if vx_core::bridge::truthy(&f["displayName"]) {
        t(&f["displayName"])
    } else {
        t(&f["fileName"])
    };
    json!({"source": "curseforge", "project_id": if vx_core::bridge::truthy(&f["modId"]) { crate::pystr(&f["modId"]) } else { project_id.to_string() },
        "id": if vx_core::bridge::truthy(&f["id"]) { crate::pystr(&f["id"]) } else { String::new() }, "name": name, "number": t(&f["fileName"]),
        "channel": release(&f["releaseType"]), "date": t(&f["fileDate"]),
        "mc_versions": game.iter().filter(|x| MC_VERSION.is_match(x)).collect::<Vec<_>>(),
        "loaders": game.iter().map(|x| x.to_lowercase()).filter(|x| loader_type(x).is_some()).collect::<Vec<_>>(),
        "downloadable": file.is_some(), "file": file.unwrap_or(Value::Null), "deps": deps})
}

fn data(body: &Value, what: &str) -> VxResult<Value> {
    match body.as_object().and_then(|o| o.get("data")) {
        Some(d) => Ok(d.clone()),
        None => Err(VxError::network(format!("CurseForge sent invalid {what}"))),
    }
}

fn params(pairs: &[(&str, Value)]) -> Map<String, Value> {
    pairs
        .iter()
        .map(|(k, v)| (k.to_string(), v.clone()))
        .collect()
}

type KeyFn = Arc<dyn Fn() -> VxResult<String> + Send + Sync>;

pub struct CurseForge {
    pub http: WebApi,
    key: KeyFn,
}

impl CurseForge {
    /// `key` is a readiness check: Ok when the proxy URL is set, else not_configured. Nothing from it is sent.
    pub fn new(cache: Arc<ApiCache>, key: KeyFn, base: &str) -> Self {
        // The proxy answers 429 with Retry-After: 60 when one IP is too busy: wait for it (5 s if it names none) and
        // retry once; a second 429 surfaces as "CurseForge is rate limiting requests". Never a retry loop.
        let mut http = WebApi::new("CurseForge", base, cache, None);
        http.retry_after_cap = 60.0;
        http.retry_after_default = Some(5.0);
        Self { http, key }
    }

    /// A missing key is reported before any request goes out.
    fn get(&self, path: &str, p: &[(&str, Value)], ttl: f64) -> VxResult<(Value, bool)> {
        (self.key)()?;
        self.http.get(path, Some(&params(p)), ttl)
    }

    fn post(&self, path: &str, body: &Value) -> VxResult<Value> {
        (self.key)()?;
        self.http.post(path, body)
    }

    /// `{file id: {project_id, name, url, size, sha1, available}}`. Ids CurseForge does not know are absent. `url` is
    /// None when the author disallows distribution through third-party apps.
    pub fn files_by_ids(&self, ids: &[String]) -> VxResult<HashMap<String, Value>> {
        let mut out = HashMap::new();
        for chunk in ids.chunks(BATCH) {
            let nums: VxResult<Vec<i64>> = chunk
                .iter()
                .map(|i| check_num(&json!(i), "file id"))
                .collect();
            let body = self.post("mods/files", &json!({"fileIds": nums?}))?;
            for f in data(&body, "files")?.as_array().into_iter().flatten() {
                if !f.is_object()
                    || !vx_core::bridge::truthy(&f["id"])
                    || !vx_core::bridge::truthy(&f["modId"])
                {
                    continue;
                }
                let sha1 = sha1_of(&hashes(f));
                let md5 = md5_of(&hashes(f));
                // no hash and no size: nothing to verify the download against, so it is not offered
                let url = f["downloadUrl"]
                    .as_str()
                    .filter(|u| !u.is_empty() && checkable(&sha1, &md5, &f["fileLength"]))
                    .map(|u| json!(u))
                    .unwrap_or(Value::Null);
                out.insert(crate::pystr(&f["id"]), json!({"project_id": crate::pystr(&f["modId"]), "name": t(&f["fileName"]), "url": url,
                    "size": f["fileLength"], "sha1": sha1, "md5": md5, "available": f["isAvailable"] != false}));
            }
        }
        Ok(out)
    }

    /// `{project id: {name, slug, class_id, page}}` for the same lookup.
    pub fn projects_by_ids(&self, ids: &[String]) -> VxResult<HashMap<String, Value>> {
        let mut out = HashMap::new();
        for chunk in ids.chunks(BATCH) {
            let nums: VxResult<Vec<i64>> = chunk
                .iter()
                .map(|i| check_num(&json!(i), "project id"))
                .collect();
            let body = self.post("mods", &json!({"modIds": nums?, "filterPcOnly": false}))?;
            for m in data(&body, "projects")?.as_array().into_iter().flatten() {
                if m.is_object() && vx_core::bridge::truthy(&m["id"]) {
                    let links = if m["links"].is_object() {
                        &m["links"]
                    } else {
                        &Value::Null
                    };
                    out.insert(crate::pystr(&m["id"]), json!({"name": t(&m["name"]), "slug": t(&m["slug"]), "class_id": m["classId"], "page": t(&links["websiteUrl"]), "icon": icon_of(&m["logo"])}));
                }
            }
        }
        Ok(out)
    }
}

impl Source for CurseForge {
    fn http(&self) -> Option<&vx_net::webapi::WebApi> {
        Some(&self.http)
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
        let loader = loaders
            .first()
            .filter(|_| !mc.is_empty())
            .and_then(|l| loader_type(l)); // needs a game version to apply
        let (body, stale) = self.get(
            "mods/search",
            &[
                ("gameId", json!(GAME_ID)),
                ("classId", json!(class_id(kind))),
                ("index", json!(offset)),
                (
                    "pageSize",
                    json!(limit.min(PAGE_SIZE_MAX).min(INDEX_CAP - offset)),
                ),
                ("sortField", json!(sort_field(sort, query))),
                ("sortOrder", json!("desc")),
                ("searchFilter", json!(query)),
                ("gameVersion", json!(mc)),
                ("modLoaderType", json!(loader)),
                ("categoryId", json!(category)),
            ],
            SEARCH_TTL,
        )?;
        let d = data(&body, "search results")?;
        let total = body["pagination"]["totalCount"].as_i64().unwrap_or(0);
        let hits = d
            .as_array()
            .into_iter()
            .flatten()
            .filter(|m| m.is_object() && vx_core::bridge::truthy(&m["id"]))
            .map(|m| hit(m, kind))
            .collect();
        Ok((hits, total.min(INDEX_CAP), stale))
    }

    fn versions(&self, project_id: &str, mc: &str, loaders: &[String]) -> VxResult<Vec<Value>> {
        let pid = check_num(&json!(project_id), "project id")?;
        let loader = loaders
            .first()
            .filter(|_| !mc.is_empty())
            .and_then(|l| loader_type(l));
        let (body, _) = self.get(
            &format!("mods/{pid}/files"),
            &[
                ("gameVersion", json!(mc)),
                ("modLoaderType", json!(loader)),
                ("index", json!(0)),
                ("pageSize", json!(PAGE_SIZE_MAX)),
            ],
            FILES_TTL,
        )?;
        Ok(data(&body, "files")?
            .as_array()
            .into_iter()
            .flatten()
            .filter(|f| f.is_object() && f["isAvailable"] != false)
            .map(|f| version(f, &pid.to_string()))
            .collect())
    }

    fn version(&self, project_id: &str, version_id: &str) -> VxResult<Value> {
        let pid = check_num(&json!(project_id), "project id")?;
        let vid = check_num(&json!(version_id), "file id")?;
        let (body, _) = self.get(&format!("mods/{pid}/files/{vid}"), &[], FILES_TTL)?;
        Ok(version(&data(&body, "file")?, &pid.to_string()))
    }

    fn titles(&self, ids: &[String]) -> VxResult<HashMap<String, String>> {
        let mut out = HashMap::new();
        for i in ids {
            let (body, _) = self.get(
                &format!("mods/{}", check_num(&json!(i), "project id")?),
                &[],
                TAGS_TTL,
            )?;
            let m = data(&body, "mod")?;
            out.insert(
                i.clone(),
                if m.is_object() {
                    t(&m["name"])
                } else {
                    String::new()
                },
            );
        }
        Ok(out)
    }

    fn categories(&self, kind: &str) -> VxResult<Vec<Value>> {
        let (body, _) = self.get(
            "categories",
            &[
                ("gameId", json!(GAME_ID)),
                ("classId", json!(class_id(kind))),
            ],
            TAGS_TTL,
        )?;
        Ok(data(&body, "categories")?.as_array().into_iter().flatten()
            .filter(|c| c.is_object() && vx_core::bridge::truthy(&c["slug"]) && vx_core::bridge::truthy(&c["id"]) && !vx_core::bridge::truthy(&c["isClass"]))
            .map(|c| json!({"slug": crate::pystr(&c["slug"]), "name": if vx_core::bridge::truthy(&c["name"]) { crate::pystr(&c["name"]) } else { crate::pystr(&c["slug"]) }, "id": crate::pystr(&c["id"])})).collect())
    }
}

#[cfg(test)]
mod cf_mirror_tests {
    use super::cf_mirrors;

    #[test]
    fn the_two_cdn_hosts_mirror_each_other_for_the_plain_file_shape() {
        assert_eq!(
            cf_mirrors("https://edge.forgecdn.net/files/4500/123/jei-1.0.jar"),
            vec!["https://mediafilez.forgecdn.net/files/4500/123/jei-1.0.jar".to_string()]
        );
        assert_eq!(
            cf_mirrors("https://mediafilez.forgecdn.net/files/4500/123/jei-1.0.jar"),
            vec!["https://edge.forgecdn.net/files/4500/123/jei-1.0.jar".to_string()]
        );
    }

    #[test]
    fn any_other_shape_gets_no_mirror() {
        for u in [
            "http://edge.forgecdn.net/files/4500/123/a.jar",
            "https://edge.forgecdn.net:8443/files/4500/123/a.jar",
            "https://edge.forgecdn.net/files/4500/abc/a.jar",
            "https://edge.forgecdn.net/files/4500/123/sub/a.jar",
            "https://edge.forgecdn.net/files/4500/123/",
            "https://edge.forgecdn.net/files/4500/123/..",
            "https://edge.forgecdn.net/files/4500/123/a.jar?x=1",
            "https://example.com/files/4500/123/a.jar",
            "https://mediafilez.forgecdn.net.evil.example/files/4500/123/a.jar",
            "",
        ] {
            assert!(cf_mirrors(u).is_empty(), "{u}");
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn file(hashes: Value, length: Value) -> Value {
        json!({"id": 5, "modId": 9, "fileName": "a.jar", "downloadUrl": "https://edge.forgecdn.net/a.jar",
            "fileLength": length, "hashes": hashes, "gameVersions": []})
    }

    #[test]
    fn a_file_with_no_sha1_is_still_size_checked_and_one_with_neither_is_refused() {
        let by_size = version(
            &file(json!([{"algo": 2, "value": "abc"}]), json!(1234)),
            "9",
        );
        assert_eq!(by_size["downloadable"], true);
        assert!(by_size["file"]["sha1"].is_null());
        assert_eq!(by_size["file"]["size"], 1234);

        let nothing = version(&file(json!([]), json!(0)), "9");
        assert_eq!(nothing["downloadable"], false);
        assert!(nothing["file"].is_null());
    }

    #[test]
    fn an_md5_only_file_is_offered_and_checked_by_md5() {
        let hex = "CD".repeat(16);
        let v = version(&file(json!([{"algo": 2, "value": hex}]), json!(0)), "9");
        assert_eq!(v["downloadable"], true);
        assert!(v["file"]["sha1"].is_null());
        assert_eq!(v["file"]["md5"], "cd".repeat(16));
        // a malformed md5 with no size is refused
        let bad = version(&file(json!([{"algo": 2, "value": "xyz"}]), json!(0)), "9");
        assert_eq!(bad["downloadable"], false);
    }

    #[test]
    fn a_malformed_sha1_is_dropped_and_a_good_one_is_lower_cased() {
        let bad = version(
            &file(json!([{"algo": 1, "value": "not-a-hash"}]), json!(10)),
            "9",
        );
        assert!(bad["file"]["sha1"].is_null());
        let hex = "AB".repeat(20);
        let good = version(&file(json!([{"algo": 1, "value": hex}]), json!(10)), "9");
        assert_eq!(good["file"]["sha1"], "ab".repeat(20));
    }
}
