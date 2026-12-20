//! modpack_resolve.py: turn a parsed pack into what would be downloaded (items shaped like install-plan items), plus
//! what is left out and why. Modrinth packs carry direct links; CurseForge packs only name ids, looked up through the
//! API. A file that cannot be fetched safely is listed in `skipped` instead of being guessed at. Nothing is downloaded.

use super::formats::{cf_download_host_ok, game_path, mr_download_host_ok};
use crate::content::curseforge::{cf_mirrors, pack_folder};
use crate::content::types::{page_host_ok, safe_filename};
use regex::Regex;
use serde_json::{json, Value};
use std::collections::{BTreeSet, HashMap};
use std::sync::LazyLock;
use vx_core::{VxError, VxResult};

static CDN_FILE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(
        r"^https://cdn\.modrinth\.com/data/([A-Za-z0-9_-]{1,64})/versions/([A-Za-z0-9_-]{1,64})/",
    )
    .unwrap()
});

/// The lookups a pack needs from the sites (the real clients implement it; tests may too).
pub trait Lookups: Send + Sync {
    fn titles(&self, ids: &[String]) -> VxResult<HashMap<String, String>>;
    fn files_by_ids(&self, ids: &[String]) -> VxResult<HashMap<String, Value>>;
    fn projects_by_ids(&self, ids: &[String]) -> VxResult<HashMap<String, Value>>;
    /// Modrinth files by sha1 (pack export)
    fn files_by_hashes(&self, sha1s: &[String]) -> VxResult<HashMap<String, Value>>;
}

/// (format, url) -> may a file be fetched from there
pub type HostOk = dyn Fn(&str, &str) -> bool + Send + Sync;

pub fn default_host_ok(fmt: &str, url: &str) -> bool {
    if fmt == "mrpack" {
        mr_download_host_ok(url)
    } else {
        cf_download_host_ok(url)
    }
}

/// (source, project id, version id) read from a Modrinth CDN link, else ("modpack", "", "").
pub fn attribution(url: &str) -> (String, String, String) {
    match CDN_FILE.captures(url) {
        Some(m) => ("modrinth".into(), m[1].into(), m[2].into()),
        None => ("modpack".into(), String::new(), String::new()),
    }
}

pub fn kind_of(path: &str) -> &'static str {
    match path.split('/').next().unwrap_or("") {
        "mods" => "mod",
        "resourcepacks" => "resourcepack",
        "shaderpacks" => "shader",
        _ => "other",
    }
}

fn skip(title: &str, code: &str, reason: &str, page: &str, icon: &str) -> Value {
    json!({"title": title, "code": code, "reason": reason, "page": if page_host_ok(&json!(page)) { page } else { "" }, "icon": icon})
}

/// Backup links for a file: the given ones without the primary link and without repeats.
fn unique_mirrors(primary: &str, mirrors: Vec<String>) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for m in mirrors {
        if m != primary && !out.contains(&m) {
            out.push(m);
        }
    }
    out
}

#[allow(clippy::too_many_arguments)]
fn item(
    source: &str,
    project_id: &str,
    version_id: &str,
    title: &str,
    path: &str,
    url: &str,
    mirrors: &[String],
    size: &Value,
    sha1: &Value,
    md5: &Value,
    sha512: &Value,
    optional: bool,
) -> Value {
    let name = path.rsplit('/').next().unwrap_or(path);
    let sha512 = if sha512.as_str().is_some_and(|s| !s.is_empty()) {
        sha512.clone()
    } else {
        Value::Null
    };
    json!({"role": "modpack", "source": source, "project_id": project_id, "title": title, "version_id": version_id, "version": "", "channel": "release",
        "name": title, "kind": kind_of(path), "path": path, "action": "install", "replaces": null, "optional": optional,
        "file": {"name": name, "url": url, "mirrors": mirrors, "size": size, "sha1": sha1, "md5": md5, "sha512": sha512}})
}

fn stem(path: &str) -> String {
    let name = path.rsplit('/').next().unwrap_or(path);
    match name.rfind('.') {
        Some(i) if i > 0 => name[..i].to_string(),
        _ => name.to_string(),
    }
}

type Resolved = (Vec<Value>, Vec<Value>, u64);

fn modrinth(pack: &Value, look: &dyn Lookups, host_ok: &HostOk) -> VxResult<Resolved> {
    let (mut items, mut skipped, mut server_only) = (vec![], vec![], 0u64);
    for f in pack["files"].as_array().into_iter().flatten() {
        if f["client"] == "unsupported" {
            server_only += 1;
            continue;
        }
        let path = f["path"].as_str().unwrap_or("");
        let st = stem(path);
        let trusted: Vec<&str> = f["urls"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(Value::as_str)
            .filter(|u| host_ok("mrpack", u))
            .collect();
        let Some(&url) = trusted.first() else {
            skipped.push(skip(
                &st,
                "bad_host",
                "Its download link is not on a trusted site.",
                "",
                "",
            ));
            continue;
        };
        let (source, pid, vid) = attribution(url);
        let mirrors = unique_mirrors(url, trusted[1..].iter().map(|u| u.to_string()).collect());
        items.push(item(
            &source,
            &pid,
            &vid,
            &st,
            path,
            url,
            &mirrors,
            &f["size"],
            &f["sha1"],
            &f["md5"],
            &f["sha512"],
            f["client"] == "optional",
        ));
    }
    let ids: Vec<String> = items
        .iter()
        .filter_map(|i| i["project_id"].as_str().filter(|s| !s.is_empty()))
        .map(String::from)
        .collect::<BTreeSet<_>>()
        .into_iter()
        .collect();
    // nicer names are a convenience: never let a lookup failure stop a pack
    let names: VxResult<HashMap<String, String>> = (|| {
        let mut all = HashMap::new();
        for chunk in ids.chunks(100) {
            all.extend(look.titles(chunk)?);
        }
        Ok(all)
    })();
    if let Ok(names) = names {
        for i in &mut items {
            if let Some(n) = i["project_id"]
                .as_str()
                .and_then(|p| names.get(p))
                .filter(|n| !n.is_empty())
            {
                i["title"] = json!(n);
            }
        }
    }
    Ok((items, skipped, server_only))
}

fn curseforge(pack: &Value, look: &dyn Lookups, host_ok: &HostOk) -> VxResult<Resolved> {
    let file_ids: Vec<String> = pack["cf_files"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|f| f["file_id"].as_str().map(String::from))
        .collect();
    let files = look.files_by_ids(&file_ids)?;
    let pids: Vec<String> = files
        .values()
        .filter_map(|f| f["project_id"].as_str().map(String::from))
        .collect::<BTreeSet<_>>()
        .into_iter()
        .collect();
    let projects = look.projects_by_ids(&pids)?;
    // Files whose author keeps them off third-party apps may still be on Modrinth, as the same jar: one batched lookup
    // by sha1. A failed lookup just leaves them skipped as before.
    let blocked: BTreeSet<String> = files
        .values()
        .filter(|g| g["available"] == true && !g["url"].as_str().is_some_and(|u| !u.is_empty()))
        .filter_map(|g| {
            g["sha1"]
                .as_str()
                .filter(|h| !h.is_empty())
                .map(String::from)
        })
        .collect();
    let mirrors = if blocked.is_empty() {
        HashMap::new()
    } else {
        let sha1s: Vec<String> = blocked.into_iter().collect();
        look.files_by_hashes(&sha1s).unwrap_or_default()
    };
    let (mut items, mut skipped) = (vec![], vec![]);
    for want in pack["cf_files"].as_array().into_iter().flatten() {
        let fid = want["file_id"].as_str().unwrap_or("");
        let got = files.get(fid);
        let proj = got
            .and_then(|g| g["project_id"].as_str())
            .and_then(|p| projects.get(p))
            .cloned()
            .unwrap_or_else(|| json!({}));
        let title = proj["name"]
            .as_str()
            .filter(|n| !n.is_empty())
            .map(String::from)
            .unwrap_or_else(|| format!("CurseForge file {fid}"));
        let page = proj["page"]
            .as_str()
            .filter(|p| !p.is_empty())
            .map(|p| format!("{}/files/{fid}", p.trim_end_matches('/')))
            .unwrap_or_default();
        let icon = proj["icon"].as_str().unwrap_or("");
        let Some(got) = got.filter(|g| g["available"] == true) else {
            skipped.push(skip(
                &title,
                "missing",
                "This file was removed from CurseForge.",
                &page,
                icon,
            ));
            continue;
        };
        let Some(folder) = pack_folder(&proj["class_id"]) else {
            skipped.push(skip(
                &title,
                "unsupported",
                "This kind of content is not installed from packs yet.",
                &page,
                icon,
            ));
            continue;
        };
        // CurseForge's own link, else the same file on Modrinth (its link, name and size; the sha1 is the same)
        let (source, project, version, name, url, size, sha512, fmt) =
            if let Some(u) = got["url"].as_str().filter(|u| !u.is_empty()) {
                (
                    "curseforge",
                    got["project_id"].as_str().unwrap_or("").to_string(),
                    fid.to_string(),
                    got["name"].clone(),
                    u.to_string(),
                    got["size"].clone(),
                    Value::Null,
                    "curseforge",
                )
            } else if let Some(m) = got["sha1"].as_str().and_then(|h| mirrors.get(h)) {
                (
                    "modrinth",
                    crate::pystr(&m["project_id"]),
                    crate::pystr(&m["version_id"]),
                    m["name"].clone(),
                    crate::pystr(&m["url"]),
                    m["size"].clone(),
                    m["sha512"].clone(),
                    "mrpack",
                )
            } else {
                skipped.push(skip(
                    &title,
                    "manual_download",
                    "Its author only allows downloads from the CurseForge website.",
                    &page,
                    icon,
                ));
                continue;
            };
        let path = match safe_filename(&name).and_then(|n| game_path(&format!("{folder}/{n}"))) {
            Ok(p) => p,
            Err(e) => {
                skipped.push(skip(&title, "bad_file", &e.message, "", icon));
                continue;
            }
        };
        if !host_ok(fmt, &url) {
            skipped.push(skip(
                &title,
                "bad_host",
                "Its download link is not on a trusted site.",
                "",
                icon,
            ));
            continue;
        }
        let backups: Vec<String> = cf_mirrors(&url)
            .into_iter()
            .filter(|m| host_ok("curseforge", m))
            .collect();
        items.push(item(
            source,
            &project,
            &version,
            &title,
            &path,
            &url,
            &backups,
            &size,
            &got["sha1"],
            &got["md5"],
            &sha512,
            want["required"] == false,
        ));
    }
    Ok((items, skipped, 0))
}

/// `{items, skipped, server_only, hosts, bytes}`. May fail with NotConfigured/Network for CurseForge packs.
pub fn resolve(pack: &Value, look: &dyn Lookups, host_ok: &HostOk) -> VxResult<Value> {
    let fmt = pack["format"].as_str().unwrap_or("");
    let (items, skipped, server_only) = if fmt == "mrpack" {
        modrinth(pack, look, host_ok)?
    } else {
        curseforge(pack, look, host_ok)?
    };
    let mut seen = std::collections::HashSet::new();
    for i in &items {
        let p = i["path"].as_str().unwrap_or("");
        if !seen.insert(p.to_lowercase()) {
            return Err(VxError::validation(format!(
                "The pack installs two different files to {p}"
            )));
        }
    }
    let mut hosts: BTreeSet<String> = items
        .iter()
        .map(|i| host_of(i["file"]["url"].as_str().unwrap_or("")))
        .collect();
    if fmt == "curseforge" {
        hosts.insert("api.curseforge.com".into());
    }
    let bytes: i64 = items
        .iter()
        .map(|i| i["file"]["size"].as_i64().unwrap_or(0))
        .sum();
    Ok(
        json!({"items": items, "skipped": skipped, "server_only": server_only, "hosts": hosts.into_iter().collect::<Vec<_>>(), "bytes": bytes}),
    )
}

fn host_of(url: &str) -> String {
    url.split_once("://")
        .map(|(_, r)| r)
        .unwrap_or("")
        .split(['/', '?', '#'])
        .next()
        .unwrap_or("")
        .rsplit('@')
        .next()
        .unwrap_or("")
        .split(':')
        .next()
        .unwrap_or("")
        .to_lowercase()
}
