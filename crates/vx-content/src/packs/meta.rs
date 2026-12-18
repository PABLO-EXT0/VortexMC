//! services/pack_meta.py: what a resource or shader pack says about itself, read without unpacking it, and the checks a
//! new pack must pass. Everything here is untrusted: text is flattened to plain text, sizes are capped, nothing
//! inside a pack is ever run or extracted.

use regex::Regex;
use serde_json::Value;
use std::path::Path;
use std::sync::LazyLock;
use vx_core::security::{check_zip, is_executable_name, open_jar, read_member, ZipLimits};
use vx_core::{VxError, VxResult};

pub const MAX_MCMETA: u64 = 256 * 1024;
pub const MAX_ICON: u64 = 512 * 1024;
pub const MAX_DESCRIPTION: usize = 300;
pub const MAX_DEPTH: u32 = 8;
pub const MANIFEST: &str = "pack.mcmeta";
pub const ICON: &str = "pack.png";
pub const SHADERS: &str = "shaders/";
pub const HORIZON_MANIFEST: &str = "horizon-shaders.toml";
pub const BIG: i64 = 1 << 31;
static CONTROL: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"[\x00-\x08\x0b-\x1f\x7f-\x9f\u{200e}\u{200f}\u{202a}-\u{202e}\u{2066}-\u{2069}]")
        .unwrap()
});
static FORMAT_CODE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?s)§.?").unwrap());

/// Plain text only: no § codes, no control or bidi characters.
pub fn clean_text(v: &Value, limit: usize) -> String {
    let Some(s) = v.as_str() else {
        return String::new();
    };
    let t = CONTROL
        .replace_all(&FORMAT_CODE.replace_all(s, ""), "")
        .to_string();
    t.split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .chars()
        .take(limit)
        .collect()
}

fn flatten(v: &Value, depth: u32) -> String {
    if depth > MAX_DEPTH {
        return String::new();
    }
    match v {
        Value::String(s) => s.clone(),
        Value::Number(n) => crate::pystr(&Value::Number(n.clone())),
        Value::Array(a) => a.iter().take(64).map(|x| flatten(x, depth + 1)).collect(),
        Value::Object(o) => {
            let head = if o.get("text").is_some_and(Value::is_string) {
                o["text"].clone()
            } else if vx_core::bridge::truthy(&v["fallback"]) {
                v["fallback"].clone()
            } else if vx_core::bridge::truthy(&v["translate"]) {
                v["translate"].clone()
            } else {
                Value::String(String::new())
            };
            flatten(&head, depth + 1)
                + &flatten(o.get("extra").unwrap_or(&Value::Array(vec![])), depth + 1)
        }
        _ => String::new(),
    }
}

fn number(v: &Value) -> Option<i64> {
    match v {
        Value::Number(n) => n.as_i64().filter(|i| (0..BIG).contains(i)).or_else(|| {
            n.as_f64()
                .filter(|f| *f >= 0.0 && *f < BIG as f64)
                .map(|f| f as i64)
        }),
        _ => None,
    }
}

fn format_pair(v: &Value, default_minor: i64) -> Option<(i64, i64)> {
    if let Some(a) = v.as_array().filter(|a| (1..=256).contains(&a.len())) {
        let parts: Vec<Option<i64>> = a.iter().take(2).map(number).collect();
        if parts[0].is_none() || (parts.len() > 1 && parts[1].is_none()) {
            return None;
        }
        return Some((
            parts[0].unwrap(),
            parts.get(1).copied().flatten().unwrap_or(default_minor),
        ));
    }
    number(v).map(|n| (n, default_minor))
}

fn range(v: &Value) -> Option<(i64, i64)> {
    let v = if v.is_object() {
        serde_json::json!([v["min_inclusive"], v["max_inclusive"]])
    } else {
        v.clone()
    };
    if let Some(a) = v.as_array().filter(|a| a.len() == 2) {
        return match (number(&a[0]), number(&a[1])) {
            (Some(l), Some(h)) if l <= h => Some((l, h)),
            _ => None,
        };
    }
    number(&v).map(|n| (n, n))
}

/// The three generations of format fields. A game reads only the ones its version knows.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Declared {
    pub pack_format: Option<i64>,
    pub supported: Option<(i64, i64)>,
    pub low: Option<(i64, i64)>,
    pub high: Option<(i64, i64)>,
}

impl Declared {
    /// (lowest, highest) formats the pack claims, for a game reading format `major`.
    pub fn span(
        &self,
        major: i64,
        first_minor: i64,
        first_range: i64,
    ) -> Option<((i64, i64), (i64, i64))> {
        if major >= first_minor {
            if let (Some(l), Some(h)) = (self.low, self.high) {
                return Some((l, h));
            }
        }
        if major >= first_range {
            if let Some(s) = self.supported {
                return Some(((s.0, 0), (s.1, BIG)));
            }
        }
        self.pack_format.map(|p| ((p, 0), (p, BIG)))
    }

    pub fn text(&self) -> String {
        if let (Some(l), Some(h)) = (self.low, self.high) {
            return if l.0 == h.0 {
                l.0.to_string()
            } else {
                format!("{}-{}", l.0, h.0)
            };
        }
        if let Some(s) = self.supported {
            if s.0 != s.1 {
                return format!("{}-{}", s.0, s.1);
            }
        }
        self.pack_format.map(|p| p.to_string()).unwrap_or_default()
    }
}

/// (description, declared formats). Fails when it is not a pack manifest.
pub fn read_mcmeta(raw: &[u8]) -> VxResult<(String, Declared)> {
    let raw = raw.strip_prefix(b"\xef\xbb\xbf").unwrap_or(raw);
    let data: Value = serde_json::from_str(&String::from_utf8_lossy(raw))
        .map_err(|_| VxError::validation("pack.mcmeta is not valid JSON"))?;
    let pack = data["pack"]
        .as_object()
        .map(|_| &data["pack"])
        .ok_or_else(|| VxError::validation("pack.mcmeta has no pack section"))?;
    let d = Declared {
        pack_format: number(&pack["pack_format"]),
        supported: range(&pack["supported_formats"]),
        low: format_pair(&pack["min_format"], 0),
        high: format_pair(&pack["max_format"], BIG),
    };
    if d.pack_format.is_none() && d.supported.is_none() && (d.low.is_none() || d.high.is_none()) {
        return Err(VxError::validation(
            "pack.mcmeta does not say which game versions it is for",
        ));
    }
    let desc = clean_text(
        &Value::String(flatten(
            pack.get("description")
                .unwrap_or(&Value::String(String::new())),
            0,
        )),
        MAX_DESCRIPTION,
    );
    Ok((desc, d))
}

#[derive(Default, Clone)]
pub struct Facts {
    pub description: String,
    pub declared: Option<Declared>,
    pub has_icon: bool,
    pub has_shaders: bool,
    pub problem: String,
}

fn shader_root(names: &std::collections::HashSet<String>) -> bool {
    names.iter().any(|n| n.starts_with(SHADERS))
}
fn shader_nested(names: &std::collections::HashSet<String>) -> bool {
    names.iter().any(|n| n.split('/').nth(1) == Some("shaders"))
}

fn open(path: &Path) -> VxResult<vx_core::security::Zip> {
    open_jar(path)
        .map_err(|_| VxError::validation("That file is not a readable zip, or it is over 1 GiB"))
}

/// A zip pack's facts. A bad file is listed with why, never hidden.
pub fn read_zip(path: &Path) -> Facts {
    let mut f = Facts::default();
    let mut run = || -> VxResult<()> {
        let mut z = open(path)?;
        let names: std::collections::HashSet<String> = z
            .archive
            .file_names()
            .filter_map(Result::ok)
            .map(String::from)
            .collect();
        f.has_icon = names.contains(ICON);
        f.has_shaders = shader_root(&names) || shader_nested(&names);
        if names.contains(MANIFEST) {
            match read_member(&mut z, MANIFEST, MAX_MCMETA).and_then(|r| read_mcmeta(&r)) {
                Ok((d, dec)) => {
                    f.description = d;
                    f.declared = Some(dec)
                }
                Err(e) => f.problem = e.message,
            }
        } else if !f.has_shaders {
            f.problem = "No pack.mcmeta at the top of the zip".into();
        }
        Ok(())
    };
    if let Err(e) = run() {
        f.problem = if e.message.is_empty() {
            "This zip could not be read".into()
        } else {
            e.message
        }
    }
    f
}

pub fn read_folder(path: &Path) -> Facts {
    let mut f = Facts {
        has_icon: path.join(ICON).is_file(),
        has_shaders: path.join("shaders").is_dir(),
        ..Default::default()
    };
    let manifest = path.join(MANIFEST);
    let link = std::fs::symlink_metadata(&manifest).is_ok_and(|m| m.file_type().is_symlink());
    if manifest.is_file() && !link {
        let r = (|| -> VxResult<(String, Declared)> {
            if std::fs::metadata(&manifest)?.len() > MAX_MCMETA {
                return Err(VxError::validation("pack.mcmeta is too large"));
            }
            read_mcmeta(
                &std::fs::read(&manifest)
                    .map_err(|_| VxError::validation("This folder could not be read"))?,
            )
        })();
        match r {
            Ok((d, dec)) => {
                f.description = d;
                f.declared = Some(dec)
            }
            Err(e) => f.problem = e.message,
        }
    } else if !f.has_shaders {
        f.problem = "No pack.mcmeta in this folder".into();
    }
    f
}

/// The pack's pack.png bytes, unchecked and capped.
pub fn read_icon(path: &Path) -> Option<Vec<u8>> {
    if path.is_dir() {
        let icon = path.join(ICON);
        let link = std::fs::symlink_metadata(&icon).is_ok_and(|m| m.file_type().is_symlink());
        return (icon.is_file() && !link && std::fs::metadata(&icon).ok()?.len() <= MAX_ICON)
            .then(|| std::fs::read(&icon).ok())
            .flatten();
    }
    let mut z = open(path).ok()?;
    let size = z.archive.by_name(ICON).ok()?.size();
    if size > MAX_ICON {
        return None;
    }
    read_member(&mut z, ICON, MAX_ICON).ok()
}

/// A new resource or shader pack, before it is copied anywhere. `kind` is resourcepack or shader. A program inside
/// refuses the whole file: packs are only data.
pub fn check_pack_zip(path: &Path, kind: &str) -> VxResult<Facts> {
    let mut z = open(path)?;
    check_zip(&mut z, &ZipLimits::default())?;
    let names: std::collections::HashSet<String> = z
        .archive
        .file_names()
        .filter_map(Result::ok)
        .map(String::from)
        .collect();
    let mut sorted: Vec<&String> = names.iter().collect();
    sorted.sort();
    if let Some(risky) = sorted
        .iter()
        .find(|n| is_executable_name(n) || n.to_lowercase().ends_with(".jar"))
    {
        let leaf = risky.rsplit('/').next().unwrap_or("");
        return Err(VxError::validation(format!(
            "This pack holds a program ({leaf}), so it was not installed. Packs are only data."
        )));
    }
    if kind == "resourcepack" {
        if !names.contains(MANIFEST) {
            let nested = names.iter().any(|n| {
                let p: Vec<&str> = n.split('/').collect();
                p.len() == 2 && p[1] == MANIFEST
            });
            return Err(VxError::validation(if nested {
                "pack.mcmeta is one folder too deep: the zip must have it at the top"
            } else {
                "This is not a resource pack: it has no pack.mcmeta"
            }));
        }
    } else if !(shader_root(&names) || shader_nested(&names)) {
        return Err(VxError::validation(
            "This is not a shader pack: it has no shaders folder",
        ));
    }
    let facts = read_zip(path);
    if !facts.problem.is_empty() {
        return Err(VxError::validation(facts.problem));
    }
    Ok(facts)
}
