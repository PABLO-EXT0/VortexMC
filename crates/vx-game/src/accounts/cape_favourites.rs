//! Favourite capes: the hearts on the Skin page's cape cards. One JSON list of catalog cape ids in the launcher data
//! folder, read and written the same way as the saved skins index. Only ids from the built-in cape catalog are kept.

use super::skin_catalog::CAPES;
use serde_json::{json, Value};
use std::path::PathBuf;
use std::sync::Mutex;
use vx_core::fsutil::{read_json, write_json};
use vx_core::{VxError, VxResult};

pub const MAX_FAVOURITES: usize = 64;

pub struct CapeFavourites {
    pub path: PathBuf,
    lock: Mutex<()>,
}

fn is_catalog_cape(id: &str) -> bool {
    CAPES.iter().any(|(cape, _, _)| *cape == id)
}

impl CapeFavourites {
    pub fn new(path: impl Into<PathBuf>) -> Self {
        Self {
            path: path.into(),
            lock: Mutex::new(()),
        }
    }

    /// The stored ids that are still in the catalog, in the order they were added. A missing or damaged file reads as none.
    fn ids(&self) -> Vec<String> {
        match read_json(&self.path) {
            Some(Value::Array(rows)) => rows
                .iter()
                .filter_map(Value::as_str)
                .filter(|id| is_catalog_cape(id))
                .map(str::to_owned)
                .collect(),
            _ => vec![],
        }
    }

    pub fn list(&self) -> Value {
        let _g = self.lock.lock().unwrap();
        json!(self.ids())
    }

    /// Adds or removes one cape id and returns the full list. Adding an id twice keeps one entry.
    pub fn set(&self, cape_id: &str, favourite: bool) -> VxResult<Value> {
        if !is_catalog_cape(cape_id) {
            return Err(VxError::validation("That cape is not in the catalog"));
        }
        let _g = self.lock.lock().unwrap();
        let mut ids = self.ids();
        if favourite {
            if !ids.iter().any(|id| id == cape_id) {
                if ids.len() >= MAX_FAVOURITES {
                    return Err(VxError::validation(format!(
                        "You can keep {MAX_FAVOURITES} favourite capes; remove one first"
                    )));
                }
                ids.push(cape_id.to_owned());
            }
        } else {
            ids.retain(|id| id != cape_id);
        }
        write_json(&self.path, &json!(ids), false)?;
        Ok(json!(ids))
    }
}
