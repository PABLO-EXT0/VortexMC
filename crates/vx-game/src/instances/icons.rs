//! instance_icons.py: a built-in key, or one picture the player uploaded, kept as icon.png in the instance folder.

use base64::Engine;
use serde_json::Value;
use std::path::Path;
use vx_core::imagecheck::{parse_head, strip_metadata, JPEG_HEAD};
use vx_core::{VxError, VxResult};

pub const CUSTOM: &str = "custom";
pub const FILE: &str = "icon.png";
pub const MAX_BYTES: usize = 128 * 1024;
pub const MAX_SIDE: u32 = 256;
pub const GLYPHS: &[&str] = &[
    "box", "shirt", "cloth", "scroll", "flame", "hammer", "circle", "triangle", "star", "hexagon",
    "diamond", "heart", "cat", "ghost", "zap", "gem",
];
pub const BLOCKS: &[&str] = &[
    "workbench",
    "enchanter",
    "chest",
    "furnace",
    "grass",
    "dirt",
    "stone",
    "ore",
    "crate",
    "bookshelf",
    "lantern",
    "anvil",
];

/// The key to store: "" (default), a built-in key or "custom". Anything else is refused.
pub fn check_key(key: &Value) -> VxResult<String> {
    match key {
        Value::Null => Ok(String::new()),
        Value::String(s) if s.is_empty() => Ok(String::new()),
        Value::String(s)
            if GLYPHS.contains(&s.as_str()) || BLOCKS.contains(&s.as_str()) || s == CUSTOM =>
        {
            Ok(s.clone())
        }
        _ => Err(VxError::validation("Choose one of the listed icons")),
    }
}

/// Store a PNG (base64, no data: prefix) as the instance's own icon.
pub fn save(folder: &Path, encoded: &Value) -> VxResult<()> {
    let too_large = || VxError::validation("That icon is too large (128 KB at most)");
    let s = match encoded.as_str() {
        Some(s) if !s.is_empty() && s.len() <= (MAX_BYTES / 3 + 1) * 4 => s,
        _ => return Err(too_large()),
    };
    let data = base64::engine::general_purpose::STANDARD
        .decode(s)
        .map_err(|_| VxError::validation("The icon data is damaged"))?;
    let found = parse_head(&data[..data.len().min(JPEG_HEAD)]);
    match found {
        Some(("png", w, h)) if data.len() <= MAX_BYTES => {
            if w.max(h) > MAX_SIDE {
                return Err(VxError::validation(format!(
                    "An icon can be up to {MAX_SIDE} pixels on a side"
                )));
            }
        }
        _ => return Err(VxError::validation("An icon must be a small PNG picture")),
    }
    let clean =
        strip_metadata(&data).ok_or_else(|| VxError::validation("That icon file is damaged"))?;
    let tmp = folder.join(format!("{FILE}.{:08x}.tmp", rand::random::<u32>()));
    let r = std::fs::write(&tmp, &clean).and_then(|_| std::fs::rename(&tmp, folder.join(FILE)));
    if let Err(e) = r {
        let _ = std::fs::remove_file(&tmp);
        return Err(VxError::fs(format!("Could not save the icon: {e}")));
    }
    Ok(())
}

/// The stored picture as a data: URL, or "" when there is none.
pub fn data_url(folder: &Path) -> String {
    match std::fs::read(folder.join(FILE)) {
        Ok(b) => format!(
            "data:image/png;base64,{}",
            base64::engine::general_purpose::STANDARD.encode(b)
        ),
        Err(_) => String::new(),
    }
}

pub fn remove(folder: &Path) {
    let _ = std::fs::remove_file(folder.join(FILE));
}
