//! Theme files and background images (services/appearance.py). No UI or bridge knowledge.

use base64::Engine;
use serde_json::{json, Map, Value};
use sha2::{Digest, Sha256};
use std::collections::BTreeSet;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::LazyLock;
use vx_core::config::rules::{
    check_values, clean_name, Rules, MAX_RECORDS, PRESET_EXTRA, THEME_RULES,
};
use vx_core::{pyjson, VxError, VxResult};

pub const THEME_FORMAT: &str = "vortexmc-theme";
pub const THEME_VERSION: i64 = 2;
pub const THEME_SUFFIX: &str = ".vortextheme.json";
pub const PRESET_FORMAT: &str = "vortexmc-preset";
pub const PRESET_VERSION: i64 = 1;
pub const PRESET_SUFFIX: &str = ".vortexpreset.json";
pub const MAX_FILE_CHARS: usize = 256 * 1024;
pub const MAX_BACKGROUND_BYTES: usize = 10 * 1024 * 1024;
const FILE_KEYS: [&str; 3] = ["format", "version", "name"];
/// Stored next to backgrounds (home_media.py).
pub const HOME_FILES: [&str; 3] = ["skin_file", "cape_file", "flat_file"];

fn bad(m: impl Into<String>) -> VxError {
    VxError::validation(m)
}

pub fn build_theme(name: &str, ui: &Value) -> Value {
    let mut m = Map::new();
    m.insert("format".into(), json!(THEME_FORMAT));
    m.insert("version".into(), json!(THEME_VERSION));
    m.insert("name".into(), json!(name));
    for (k, _) in THEME_RULES {
        m.insert((*k).into(), ui[*k].clone());
    }
    Value::Object(m)
}

/// Write a new file (never overwrites an earlier export).
fn write_new(folder: &Path, name: &str, suffix: &str, data: &Value) -> VxResult<PathBuf> {
    let mut slug = String::new();
    for c in name.to_lowercase().chars() {
        if c.is_ascii_lowercase() || c.is_ascii_digit() {
            slug.push(c);
        } else if !slug.ends_with('-') {
            slug.push('-');
        }
    }
    let slug: String = slug.trim_matches('-').chars().take(40).collect();
    let slug = if slug.is_empty() {
        "custom".to_string()
    } else {
        slug
    };
    let body = pyjson::dumps_indent2(data);
    let fail = |e: std::io::Error| VxError::fs(format!("Could not save the file: {e}"));
    std::fs::create_dir_all(folder).map_err(fail)?;
    for n in 1..1000 {
        let path = folder.join(if n == 1 {
            format!("{slug}{suffix}")
        } else {
            format!("{slug}-{n}{suffix}")
        });
        match std::fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&path)
        {
            Ok(mut f) => {
                f.write_all(body.as_bytes()).map_err(fail)?;
                return Ok(path);
            }
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => continue,
            Err(e) => return Err(fail(e)),
        }
    }
    Err(VxError::fs(format!("Too many exported files named {slug}")))
}

pub fn export_theme(folder: &Path, name: &str, ui: &Value) -> VxResult<PathBuf> {
    write_new(folder, name, THEME_SUFFIX, &build_theme(name, ui))
}

pub fn export_preset(folder: &Path, record: &Value) -> VxResult<PathBuf> {
    // bg_image and theme_id are local to this machine
    let values: Map<String, Value> = record["values"]
        .as_object()
        .map(|m| {
            m.iter()
                .filter(|(k, _)| {
                    !matches!(k.as_str(), "bg_image" | "theme_id" | "wallpaper_custom")
                })
                .map(|(k, v)| (k.clone(), v.clone()))
                .collect()
        })
        .unwrap_or_default();
    let data = json!({"format": PRESET_FORMAT, "version": PRESET_VERSION, "name": record["name"], "values": values});
    write_new(
        folder,
        record["name"].as_str().unwrap_or(""),
        PRESET_SUFFIX,
        &data,
    )
}

fn read(text: &str, fmt: &str, newest: i64, label: &str) -> VxResult<Map<String, Value>> {
    if text.chars().count() > MAX_FILE_CHARS {
        return Err(bad("That file is too large (256 KB maximum)"));
    }
    let raw: Value = serde_json::from_str(text).map_err(|_| bad("That file is not valid JSON"))?;
    let Some(obj) = raw
        .as_object()
        .filter(|o| o.get("format") == Some(&json!(fmt)))
    else {
        return Err(bad(format!("That file is not a VortexMC {label}")));
    };
    match obj.get("version").and_then(|v| {
        if v.is_i64() || v.is_u64() {
            v.as_i64().or(Some(i64::MAX))
        } else {
            None
        }
    }) {
        Some(v) if v >= 1 => {
            if v > newest {
                return Err(bad(format!(
                    "This {label} was made by a newer VortexMC. Update to use it."
                )));
            }
        }
        _ => return Err(bad(format!("The {label} has no valid version"))),
    }
    Ok(obj.clone())
}

fn file_name(raw: &Value, fallback: &str) -> String {
    raw.get("name")
        .and_then(|n| clean_name(n).ok())
        .unwrap_or_else(|| fallback.to_string())
}

/// Validate theme JSON and return a ui config patch. Values only: extra keys are refused.
pub fn parse_theme(text: &str) -> VxResult<Map<String, Value>> {
    let raw = read(text, THEME_FORMAT, THEME_VERSION, "theme")?;
    for key in ["theme", "accent"] {
        if !raw.contains_key(key) {
            return Err(bad(format!("The theme is missing “{key}”")));
        }
    }
    let fields: Vec<(&String, &Value)> = raw
        .iter()
        .filter(|(k, _)| !FILE_KEYS.contains(&k.as_str()))
        .collect();
    let rule = |k: &str| THEME_RULES.iter().find(|(n, _)| *n == k).map(|(_, r)| *r);
    let mut unknown: Vec<&str> = fields
        .iter()
        .filter(|(k, _)| rule(k).is_none())
        .map(|(k, _)| k.as_str())
        .collect();
    unknown.sort();
    if !unknown.is_empty() {
        let j = unknown.join(", ");
        return Err(bad(format!(
            "Theme file: unknown values: {}",
            j.chars().take(200).collect::<String>()
        )));
    }
    let mut patch = Map::new();
    for (k, v) in fields {
        let v = rule(k)
            .unwrap()
            .apply(v)
            .map_err(|e| bad(format!("Theme value “{k}” {e}")))?;
        patch.insert(k.clone(), v);
    }
    patch.entry("colors").or_insert_with(|| json!({})); // a theme without colors must not inherit the current ones
    Ok(patch)
}

pub fn theme_name(text: &str) -> String {
    let raw: Value = serde_json::from_str(text).unwrap_or(Value::Null);
    file_name(&raw, "Imported theme")
}

static IMPORT_RULES: LazyLock<Rules> = LazyLock::new(|| {
    let mut v: Vec<_> = THEME_RULES.to_vec();
    v.extend(
        PRESET_EXTRA
            .iter()
            .filter(|(k, _)| !matches!(*k, "bg_image" | "theme_id" | "wallpaper_custom"))
            .copied(),
    );
    Box::leak(v.into_boxed_slice())
});

/// Validate preset JSON and return a record without an id. bg_image and theme_id are local, so a file cannot set them.
pub fn parse_preset(text: &str) -> VxResult<Value> {
    let raw = read(text, PRESET_FORMAT, PRESET_VERSION, "preset")?;
    let mut extra: Vec<&str> = raw
        .keys()
        .map(String::as_str)
        .filter(|k| !FILE_KEYS.contains(k) && *k != "values")
        .collect();
    extra.sort();
    if !extra.is_empty() {
        let j = extra.join(", ");
        return Err(bad(format!(
            "Preset file: unknown values: {}",
            j.chars().take(200).collect::<String>()
        )));
    }
    let values = check_values(raw.get("values").unwrap_or(&Value::Null), *IMPORT_RULES)
        .map_err(|e| bad(format!("Preset file: {e}")))?;
    Ok(json!({"name": file_name(&Value::Object(raw), "Imported preset"), "values": values}))
}

/// `json.dumps(v, sort_keys=True)`.
fn sorted(v: &Value) -> Value {
    match v {
        Value::Object(m) => {
            let mut keys: Vec<&String> = m.keys().collect();
            keys.sort();
            Value::Object(
                keys.into_iter()
                    .map(|k| (k.clone(), sorted(&m[k])))
                    .collect(),
            )
        }
        Value::Array(a) => Value::Array(a.iter().map(sorted).collect()),
        other => other.clone(),
    }
}

/// Append with an id made from the content, so importing the same file twice keeps one copy.
pub fn add_record(records: &Value, record: &Value, kind: &str) -> VxResult<(Value, String)> {
    let digest = hex::encode(Sha256::digest(
        pyjson::dumps(&sorted(record), pyjson::Style::Default).as_bytes(),
    ));
    let rid = format!("u-{}", &digest[..12]);
    let list = records.as_array().cloned().unwrap_or_default();
    if list.iter().any(|r| r["id"] == json!(rid)) {
        return Ok((Value::Array(list), rid));
    }
    if list.len() >= MAX_RECORDS {
        return Err(bad(format!(
            "You already have {MAX_RECORDS} saved {kind}s. Delete one first."
        )));
    }
    let mut item = Map::new();
    item.insert("id".into(), json!(rid));
    item.extend(record.as_object().cloned().unwrap_or_default());
    let mut out = list;
    out.push(Value::Object(item));
    Ok((Value::Array(out), rid))
}

/// Pictures a saved preset or theme still points at survive a change of the current background.
pub fn backgrounds_in_use(ui: &Value) -> BTreeSet<String> {
    let keys = ["bg_image", HOME_FILES[0], HOME_FILES[1], HOME_FILES[2]];
    let mut names: BTreeSet<String> = keys
        .iter()
        .filter_map(|k| ui[*k].as_str())
        .map(String::from)
        .collect();
    for r in ui["presets"].as_array().into_iter().flatten() {
        names.extend(
            keys.iter()
                .filter_map(|k| r["values"][*k].as_str())
                .map(String::from),
        );
    }
    names.remove("");
    names
}

/// Identify by content, never by the file name. SVG is excluded on purpose (it can script).
pub fn image_extension(d: &[u8]) -> Option<&'static str> {
    if d.starts_with(b"\x89PNG\r\n\x1a\n") {
        Some("png")
    } else if d.starts_with(b"\xff\xd8\xff") {
        Some("jpg")
    } else if d.starts_with(b"GIF87a") || d.starts_with(b"GIF89a") {
        Some("gif")
    } else if d.len() >= 12 && &d[..4] == b"RIFF" && &d[8..12] == b"WEBP" {
        Some("webp")
    } else {
        None
    }
}

/// Decode, verify and store an image. Returns its generated file name.
pub fn save_background(folder: &Path, encoded: &Value) -> VxResult<String> {
    let Some(text) = encoded.as_str().filter(|s| !s.is_empty()) else {
        return Err(bad("No image data received"));
    };
    if text.len() > (MAX_BACKGROUND_BYTES / 3 + 1) * 4 {
        return Err(bad("That image is too large (10 MB maximum)"));
    }
    let data = base64::engine::general_purpose::STANDARD
        .decode(text)
        .map_err(|_| bad("The image data is damaged"))?;
    let ext = image_extension(&data).ok_or_else(|| bad("Use a PNG, JPEG, WebP or GIF image"))?;
    let name = format!("{}.{ext}", &hex::encode(Sha256::digest(&data))[..16]);
    let tmp = folder.join(format!("{name}.tmp"));
    let store = || -> std::io::Result<()> {
        std::fs::create_dir_all(folder)?;
        std::fs::write(&tmp, &data)?;
        vx_core::fsutil::replace_file(&tmp, &folder.join(&name))
    };
    store().map_err(|e| {
        let _ = std::fs::remove_file(&tmp);
        VxError::fs(format!("Could not save the image: {e}"))
    })?;
    Ok(name)
}

/// Best effort: a locked old file only wastes a little disk.
pub fn remove_backgrounds(folder: &Path, keep: &BTreeSet<String>) {
    let Ok(rd) = std::fs::read_dir(folder) else {
        return;
    };
    for e in rd.flatten() {
        let name = e.file_name().to_string_lossy().to_string();
        if e.path().is_file() && !keep.contains(&name) {
            if let Err(err) = std::fs::remove_file(e.path()) {
                tracing::warn!("Could not remove {name}: {err}");
            }
        }
    }
}
