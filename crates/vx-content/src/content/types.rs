//! services/content_types.py: shared rules for Modrinth/CurseForge content: kinds, loader preferences, version choice,
//! safe file names. Normalized shapes are plain JSON values so they go straight to the UI:
//!   hit      {source, id, slug, kind, title, summary, author, icon, downloads, categories, mc_versions, loaders, builds?,
//!             updated, page, manual?}
//!   version  {source, project_id, id, name, number, channel, date, mc_versions, loaders, downloadable,
//!             file: {name, url, size, sha1} | null, deps: [{project_id, version_id, type}]}

use regex::Regex;
use serde_json::Value;
use std::sync::LazyLock;
use vx_core::{VxError, VxResult};

pub const KINDS: [&str; 6] = [
    "mod",
    "modpack",
    "resourcepack",
    "shader",
    "datapack",
    "world",
];
pub const SOURCES: [&str; 2] = ["modrinth", "curseforge"];
pub const SORTS: [&str; 4] = ["relevance", "downloads", "updated", "newest"];
pub const LOADER_KINDS: [&str; 2] = ["mod", "modpack"];
pub const FILE_EXTENSIONS: [&str; 2] = ["jar", "zip"];
pub const DOWNLOAD_HOSTS: [&str; 3] = ["modrinth.com", "forgecdn.net", "curseforge.com"];
pub const PAGE_HOSTS: [&str; 2] = ["modrinth.com", "curseforge.com"];

pub static SLUG: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^[a-z0-9][a-z0-9_-]{0,63}$").unwrap());
static REF: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^[A-Za-z0-9_-]{1,64}$").unwrap());
static BAD_NAME_CHARS: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r#"[<>:"/\\|?*\x00-\x1f]"#).unwrap());

/// Python's `repr()` of a str (single quotes unless the text holds one and no double quote).
pub fn py_repr(s: &str) -> String {
    let q = if s.contains('\'') && !s.contains('"') {
        '"'
    } else {
        '\''
    };
    let mut out = String::from(q);
    for c in s.chars() {
        match c {
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if c == q => {
                out.push('\\');
                out.push(c)
            }
            c if (c as u32) < 0x20 || c as u32 == 0x7f => {
                out.push_str(&format!("\\x{:02x}", c as u32))
            }
            c => out.push(c),
        }
    }
    out.push(q);
    out
}

/// Loader preferences: Quilt runs Fabric mods too, so a Quilt instance prefers Quilt builds and accepts Fabric ones.
pub fn loader_pref(loader: &str) -> Vec<&'static str> {
    match loader {
        "fabric" => vec!["fabric"],
        "quilt" => vec!["quilt", "fabric"],
        "forge" => vec!["forge"],
        "neoforge" => vec!["neoforge"],
        _ => vec![],
    }
}

pub fn target_dir(kind: &str) -> Option<&'static str> {
    match kind {
        "mod" => Some("mods"),
        "resourcepack" => Some("resourcepacks"),
        "shader" => Some("shaderpacks"),
        _ => None,
    }
}

/// Which content a Horizon instance takes from Modrinth or CurseForge: the packs its folders list, no mods or loaders.
pub fn horizon_takes(kind: &str) -> bool {
    matches!(kind, "resourcepack" | "shader")
}

fn channel_rank(c: &str) -> usize {
    match c {
        "release" => 0,
        "beta" => 1,
        "alpha" => 2,
        _ => 3,
    }
}

pub fn check_kind(v: &Value) -> VxResult<String> {
    match v.as_str() {
        Some(s) if KINDS.contains(&s) => Ok(s.to_string()),
        _ => Err(VxError::validation(format!(
            "Unknown content type: {}",
            crate::pystr(v)
        ))),
    }
}

/// A project/version id or slug from a site: letters, digits, dash, underscore only.
pub fn check_ref(v: &Value, what: &str) -> VxResult<String> {
    match v.as_str() {
        Some(s) if REF.is_match(s) => Ok(s.to_string()),
        _ => Err(VxError::validation(format!("Bad {what}"))),
    }
}

/// CurseForge ids are whole numbers.
pub fn check_num(v: &Value, what: &str) -> VxResult<i64> {
    match v.as_str() {
        Some(s) if !s.is_empty() && s.chars().all(|c| c.is_ascii_digit()) && s.len() <= 12 => {
            Ok(s.parse().unwrap())
        }
        _ => Err(VxError::validation(format!("Bad {what}"))),
    }
}

/// Loader names to accept for this kind (empty: the kind does not depend on a loader).
pub fn loaders_for(kind: &str, loader: &str) -> Vec<String> {
    if LOADER_KINDS.contains(&kind) && !loader.is_empty() {
        loader_pref(loader).into_iter().map(String::from).collect()
    } else {
        vec![]
    }
}

fn str_list(v: &Value) -> Vec<&str> {
    v.as_array()
        .into_iter()
        .flatten()
        .filter_map(Value::as_str)
        .collect()
}

/// Does a search hit have a build for (mc, loaders)? None when nothing was asked.
pub fn hit_compatible(hit: &Value, mc: &str, loaders: &[String]) -> Option<bool> {
    if mc.is_empty() && loaders.is_empty() {
        return None;
    }
    if let Some(builds) = hit.get("builds").and_then(Value::as_array) {
        // CurseForge says exactly which (version, loader) pairs exist
        return Some(builds.iter().any(|b| {
            (mc.is_empty() || b[0] == mc)
                && (loaders.is_empty() || loaders.iter().any(|l| b[1] == l.as_str()))
        }));
    }
    if !mc.is_empty() && !str_list(&hit["mc_versions"]).contains(&mc) {
        return Some(false);
    }
    let have = str_list(&hit["loaders"]);
    Some(loaders.is_empty() || loaders.iter().any(|x| have.contains(&x.as_str())))
}

pub fn version_compatible(version: &Value, mc: &str, loaders: &[String]) -> bool {
    if !mc.is_empty() && !str_list(&version["mc_versions"]).contains(&mc) {
        return false;
    }
    let have = str_list(&version["loaders"]);
    loaders.is_empty() || loaders.iter().any(|x| have.contains(&x.as_str()))
}

/// Newest release that fits; betas and alphas only when nothing better exists. Downloadable builds win over ones a
/// launcher cannot fetch, and a preferred loader (Quilt before Fabric) wins over a fallback one.
pub fn pick_best(versions: &[Value], mc: &str, loaders: &[String]) -> Option<Value> {
    let mut fits: Vec<&Value> = versions
        .iter()
        .filter(|v| version_compatible(v, mc, loaders))
        .collect();
    let loader_rank = |v: &Value| -> usize {
        str_list(&v["loaders"])
            .iter()
            .filter_map(|x| loaders.iter().position(|l| l == x))
            .min()
            .unwrap_or(loaders.len())
    };
    // stable: newest first within equal ranks
    fits.sort_by(|a, b| {
        b["date"]
            .as_str()
            .unwrap_or("")
            .cmp(a["date"].as_str().unwrap_or(""))
    });
    fits.sort_by_key(|v| {
        (
            !vx_core::bridge::truthy(&v["downloadable"]),
            channel_rank(v["channel"].as_str().unwrap_or("")),
            loader_rank(v),
        )
    });
    fits.first().map(|v| (*v).clone())
}

fn reserved(stem: &str) -> bool {
    let s = stem.split('.').next().unwrap_or("").to_lowercase();
    matches!(s.as_str(), "con" | "prn" | "aux" | "nul")
        || ((s.starts_with("com") || s.starts_with("lpt"))
            && s.len() == 4
            && matches!(s.as_bytes()[3], b'1'..=b'9'))
}

/// A file name from a site, checked before it becomes a path inside an instance.
pub fn safe_filename(name: &Value) -> VxResult<String> {
    let unsafe_name = || {
        VxError::validation(format!(
            "The site sent an unsafe file name: {}",
            py_repr(&crate::pystr(name).chars().take(60).collect::<String>())
        ))
    };
    let Some(n) = name.as_str() else {
        return Err(unsafe_name());
    };
    if n.is_empty()
        || n.chars().count() > 200
        || n != n.trim()
        || n.starts_with('.')
        || n.ends_with('.')
        || BAD_NAME_CHARS.is_match(n)
    {
        return Err(unsafe_name());
    }
    let (stem, ext) = match n.rfind('.') {
        Some(i) => (&n[..i], &n[i + 1..]),
        None => ("", n),
    };
    if !FILE_EXTENSIONS.contains(&ext.to_lowercase().as_str()) || stem.is_empty() {
        return Err(VxError::validation(format!("Unexpected file type: {n}")));
    }
    if reserved(stem) {
        return Err(VxError::validation(format!("Unusable file name: {n}")));
    }
    Ok(n.to_string())
}

fn host_in(url: &Value, hosts: &[&str]) -> bool {
    url.as_str()
        .is_some_and(|u| vx_core::security::host_in(u, hosts))
}

/// Files only come from the sites' own CDNs, whatever an API answer says.
pub fn download_host_ok(url: &Value) -> bool {
    host_in(url, &DOWNLOAD_HOSTS)
}

pub fn page_host_ok(url: &Value) -> bool {
    host_in(url, &PAGE_HOSTS)
}
