//! import_identify.py: the opt-in Modrinth step of an import: which of the copied mods are known there, so updates can
//! find them. Sends the sha1 of each mod file to api.modrinth.com and nothing else: no names, no paths, no account. A
//! failed lookup never fails the import; the mods then simply stay "added by hand".

use regex::Regex;
use serde_json::{json, Map, Value};
use std::collections::HashMap;
use std::sync::LazyLock;
use vx_content::content::modrinth::Modrinth;
use vx_content::content::source::Source as _;
use vx_content::content::store::{ContentStore, DISABLED};

pub const HOST: &str = "api.modrinth.com";
const TITLE_BATCH: usize = 100;
static MODRINTH_ID: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^[A-Za-z0-9]{1,32}$").unwrap());

#[derive(Debug, Default, PartialEq)]
pub struct Found {
    pub checked: usize,
    pub matched: usize,
    pub failed: bool,
}

fn plain_path(path: &str) -> &str {
    path.strip_suffix(DISABLED).unwrap_or(path)
}

fn stem(path: &str) -> String {
    let name = path.rsplit('/').next().unwrap_or(path);
    match name.rfind('.') {
        Some(i) if i > 0 => name[..i].to_string(),
        _ => name.to_string(),
    }
}

/// `hashes` is {path: sha1} of the copied mod jars.
pub fn identify(
    modrinth: &Modrinth,
    store: &ContentStore,
    instance: &Value,
    hashes: &[(String, String)],
) -> Found {
    let wanted: HashMap<&str, &str> = hashes
        .iter()
        .filter(|(_, sha)| sha.len() == 40)
        .map(|(p, sha)| (sha.as_str(), plain_path(p)))
        .collect();
    if wanted.is_empty() {
        return Found::default();
    }
    let run = || -> vx_core::VxResult<usize> {
        let mut shas: Vec<String> = wanted.keys().map(|s| s.to_string()).collect();
        shas.sort();
        let found = modrinth.files_by_hashes(&shas)?;
        let mut ids: Vec<String> = found
            .values()
            .filter_map(|f| {
                f["project_id"]
                    .as_str()
                    .filter(|s| !s.is_empty())
                    .map(String::from)
            })
            .collect();
        ids.sort();
        ids.dedup();
        let mut titles = HashMap::new();
        for chunk in ids.chunks(TITLE_BATCH) {
            titles.extend(modrinth.titles(chunk)?);
        }
        let mut entries = Map::new();
        for (sha, f) in &found {
            let Some(path) = wanted.get(sha.as_str()) else {
                continue;
            };
            let (pid, vid) = (
                vx_game::loaders::py_str(&f["project_id"]),
                vx_game::loaders::py_str(&f["version_id"]),
            );
            if !MODRINTH_ID.is_match(&pid) || !MODRINTH_ID.is_match(&vid) {
                continue; // untrusted: only hashes asked about
            }
            let title = titles
                .get(&pid)
                .filter(|t| !t.is_empty())
                .cloned()
                .unwrap_or_else(|| stem(path));
            entries.insert((*path).to_string(), json!({"source": "modrinth", "project_id": pid, "version_id": vid, "title": title, "kind": "mod",
                "version": "", "role": "main", "sha1": sha, "size": f["size"], "loader": instance["loader"].as_str().unwrap_or(""), "mc_version": instance["mc_version"]}));
        }
        if !entries.is_empty() {
            store.record(instance["id"].as_str().unwrap_or(""), &entries, &[])?;
        }
        Ok(entries.len())
    };
    match run() {
        Ok(matched) => Found {
            checked: wanted.len(),
            matched,
            failed: false,
        },
        Err(e) => {
            tracing::info!("The Modrinth lookup failed: {}", e.message);
            Found {
                checked: wanted.len(),
                matched: 0,
                failed: true,
            }
        }
    }
}
