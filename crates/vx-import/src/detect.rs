//! import_detect.py: what a folder of mods says about itself, when the folder's launcher did not write it down.
//! Three clues, strongest first: a launcher's log or profile (read by the caller), the mod jars (each says which loaders it
//! was built for and which Minecraft versions it accepts), and loader folders such as `.fabric`. Nothing here is trusted
//! blindly: the answer only fills the review's pickers, and the loader version is checked before anything installs.

use crate::formats::Mapped;
use crate::tree::{is_mod_jar, SrcFile};
use serde_json::{json, Map, Value};
use std::path::Path;
use vx_core::security::safe_join;

pub const MAX_JARS: usize = 80;
/// a tie goes to the earlier one: Quilt mods also load on Fabric, not the reverse
pub const ORDER: [&str; 4] = ["fabric", "quilt", "neoforge", "forge"];
const MAX_RELEASES: usize = 120;

pub type Reader<'a> = &'a dyn Fn(&Path) -> Value;

/// The `variants` of up to `limit` mod jars, newest first. A jar that cannot be read is skipped.
pub fn read_jars(root: &Path, files: &[SrcFile], reader: Reader, limit: usize) -> Vec<Value> {
    let mut jars: Vec<&SrcFile> = files.iter().filter(|f| is_mod_jar(&f.path)).collect();
    jars.sort_by_key(|f| std::cmp::Reverse(f.mtime)); // stable, like Python's sorted(key=-mtime)
    let mut out = vec![];
    for f in jars.into_iter().take(limit) {
        let Ok(p) = safe_join(root, &f.path) else {
            continue;
        };
        let info = reader(&p);
        if info["variants"].as_object().is_some_and(|v| !v.is_empty()) {
            out.push(info["variants"].clone());
        }
    }
    out
}

pub fn loader_from_mods(mods: &[Value]) -> (String, Map<String, Value>) {
    let counts: Vec<(&str, usize)> = ORDER
        .iter()
        .map(|k| (*k, mods.iter().filter(|v| v.get(*k).is_some()).count()))
        .filter(|(_, n)| *n > 0)
        .collect();
    if counts.is_empty() {
        return (String::new(), Map::new());
    }
    let best = ORDER
        .iter()
        .max_by_key(|k| {
            (
                counts
                    .iter()
                    .find(|(c, _)| c == *k)
                    .map(|c| c.1)
                    .unwrap_or(0),
                -(ORDER.iter().position(|o| o == *k).unwrap() as i64),
            )
        })
        .unwrap();
    (
        best.to_string(),
        counts
            .iter()
            .map(|(k, n)| (k.to_string(), json!(n)))
            .collect(),
    )
}

pub fn folder_hint(root: &Path) -> &'static str {
    for (name, loader) in [(".fabric", "fabric"), (".quilt", "quilt")] {
        if root.join(name).is_dir() {
            return loader;
        }
    }
    ""
}

/// The one release that the most mods accept, with none refusing it. "" when several tie or nothing is clear.
pub fn minecraft_from_mods(mods: &[Value], loader: &str, releases: &[String]) -> String {
    let ranges: Vec<&Value> = mods
        .iter()
        .filter_map(|v| v.get(loader))
        .flat_map(|m| m["needs"].as_array().into_iter().flatten())
        .filter(|n| n["id"] == "minecraft")
        .map(|n| &n["range"])
        .collect();
    if ranges.is_empty() {
        return String::new();
    }
    let (mut best, mut scored): (Vec<&String>, i64) = (vec![], -1);
    for version in releases.iter().take(MAX_RELEASES) {
        let verdicts: Vec<Option<bool>> = ranges
            .iter()
            .map(|s| vx_health::ranges::matches(loader, s, &json!(version)))
            .collect();
        if verdicts.contains(&Some(false)) {
            continue;
        }
        let score = verdicts.iter().filter(|v| **v == Some(true)).count() as i64;
        if score > scored {
            best = vec![version];
            scored = score;
        } else if score == scored {
            best.push(version);
        }
    }
    if scored > 0 && best.len() == 1 {
        best[0].clone()
    } else {
        String::new()
    }
}

pub struct Detected {
    pub loader: String,
    pub loader_from: &'static str,
    pub mc_version: String,
    pub mc_from: &'static str,
    pub counts: Map<String, Value>,
    pub mods_read: usize,
}

/// `from` is stated | mods | folder | "". Stated values stay.
pub fn detect(
    root: &Path,
    files: &[SrcFile],
    mapped: &Mapped,
    releases: &[String],
    reader: Reader,
) -> Detected {
    let mods = read_jars(root, files, reader, MAX_JARS);
    let (mut loader, mut source, mut counts) = (
        mapped.loader.clone(),
        if mapped.loader.is_empty() {
            ""
        } else {
            "stated"
        },
        Map::new(),
    );
    if loader.is_empty() {
        (loader, counts) = loader_from_mods(&mods);
        source = if loader.is_empty() { "" } else { "mods" };
        if loader.is_empty() {
            let hint = folder_hint(root);
            if !hint.is_empty() {
                loader = hint.into();
                source = "folder";
            }
        }
    }
    let (mut mc, mut mc_from) = (
        mapped.mc_version.clone(),
        if mapped.mc_version.is_empty() {
            ""
        } else {
            "stated"
        },
    );
    if mc.is_empty() && !loader.is_empty() && !releases.is_empty() {
        mc = minecraft_from_mods(&mods, &loader, releases);
        mc_from = if mc.is_empty() { "" } else { "mods" };
    }
    Detected {
        loader,
        loader_from: source,
        mc_version: mc,
        mc_from,
        counts,
        mods_read: mods.len(),
    }
}
