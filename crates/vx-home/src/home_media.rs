//! Files behind the Home hero (home_media.py): the custom skin, cape and flat picture, plus the stats tiles. What
//! arrives is checked again from its bytes, stripped of metadata and stored under a generated name in the media folder.
//! Nothing here decodes pixels. Remote URLs are never accepted: only bytes.

use base64::Engine;
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::path::Path;
use vx_core::imagecheck::{parse_head, strip_metadata, HEAD};
use vx_core::{VxError, VxResult};

pub const MAX_SKIN_BYTES: usize = 1024 * 1024;
pub const MAX_FLAT_SIDE: u32 = 2048;
pub const FILE_KINDS: [(&str, &str); 3] = [
    ("skin", "skin_file"),
    ("cape", "cape_file"),
    ("flat", "flat_file"),
];

pub fn file_key(kind: &str) -> Option<&'static str> {
    FILE_KINDS.iter().find(|(k, _)| *k == kind).map(|(_, v)| *v)
}

fn bad(m: impl Into<String>) -> VxError {
    VxError::validation(m)
}

fn decode(encoded: &Value, limit: usize, label: &str) -> VxResult<Vec<u8>> {
    let Some(text) = encoded.as_str().filter(|s| !s.is_empty()) else {
        return Err(bad(format!("No {label} data received")));
    };
    if text.len() > (limit / 3 + 1) * 4 {
        return Err(bad(format!("That {label} is too large")));
    }
    base64::engine::general_purpose::STANDARD
        .decode(text)
        .map_err(|_| bad(format!("The {label} data is damaged")))
}

fn store(folder: &Path, data: &[u8]) -> VxResult<String> {
    let clean = strip_metadata(data).ok_or_else(|| bad("That image file is damaged"))?;
    let name = format!("{}.png", &hex::encode(Sha256::digest(&clean))[..16]);
    let tmp = folder.join(format!(
        "{name}.{}.tmp",
        hex::encode(rand::random::<[u8; 4]>())
    ));
    let put = || -> std::io::Result<()> {
        std::fs::create_dir_all(folder)?;
        std::fs::write(&tmp, &clean)?;
        vx_core::fsutil::replace_file(&tmp, &folder.join(&name))
    };
    put().map_err(|e| {
        let _ = std::fs::remove_file(&tmp);
        VxError::fs(format!("Could not save the image: {e}"))
    })?;
    Ok(name)
}

/// kind: skin (64x64 or 64x32), cape (64x32) or flat (any PNG cutout up to 2048 px).
pub fn save_skin_file(folder: &Path, kind: &str, encoded: &Value) -> VxResult<String> {
    if file_key(kind).is_none() {
        return Err(bad("Unknown skin file kind"));
    }
    let data = decode(encoded, MAX_SKIN_BYTES, "picture")?;
    if data.len() > MAX_SKIN_BYTES {
        return Err(bad("That picture is too large (1 MB maximum)"));
    }
    let (w, h) = match parse_head(&data[..data.len().min(HEAD)]) {
        Some(("png", w, h)) => (w, h),
        _ => return Err(bad("That picture is not a PNG image")),
    };
    if kind == "skin" && !matches!((w, h), (64, 64) | (64, 32)) {
        return Err(bad(format!(
            "A skin must be 64x64 or 64x32 pixels; this one is {w}x{h}"
        )));
    }
    if kind == "cape" && (w, h) != (64, 32) {
        return Err(bad(format!(
            "A cape must be 64x32 pixels; this one is {w}x{h}"
        )));
    }
    if kind == "flat" && w.max(h) > MAX_FLAT_SIDE {
        return Err(bad(format!(
            "A flat picture can be up to {MAX_FLAT_SIDE} pixels on its longest side"
        )));
    }
    store(folder, &data)
}

/// Totals over every instance. `mods_of` counts an instance's installed content; a failure there counts as none.
pub fn home_stats(instances: &[Value], mods_of: &dyn Fn(&Value) -> Option<i64>) -> Value {
    let int = |i: &Value, k: &str| {
        i[k].as_i64()
            .or_else(|| i[k].as_f64().map(|f| f as i64))
            .unwrap_or(0)
    };
    json!({"playtime_s": instances.iter().map(|i| int(i, "playtime_s")).sum::<i64>(),
        "instances": instances.len(),
        "launches": instances.iter().map(|i| int(i, "sessions")).sum::<i64>(),
        "mods": instances.iter().map(|i| mods_of(i).unwrap_or(0)).sum::<i64>()})
}
