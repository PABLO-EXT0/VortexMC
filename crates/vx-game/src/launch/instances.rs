//! The part of services/instances.py the launcher needs: reading an instance, its game folder, and recording play
//! time. Creating, editing and listing instances is phase 5 and extends this type.

use serde_json::{json, Value};
use std::path::PathBuf;
use std::sync::Mutex;
use vx_core::fsutil::{read_json_backup, write_json};
use vx_core::{VxError, VxResult};

pub struct Instances {
    pub root: PathBuf,
    lock: Mutex<()>,
}

impl Instances {
    pub fn new(root: impl Into<PathBuf>) -> Self {
        Self {
            root: root.into(),
            lock: Mutex::new(()),
        }
    }

    fn dir(&self, id: &str) -> VxResult<PathBuf> {
        let ok = !id.is_empty()
            && id.len() <= 64
            && id
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-');
        if !ok {
            return Err(VxError::not_found("That instance no longer exists"));
        }
        Ok(self.root.join(id))
    }

    pub fn game_dir(&self, id: &str) -> VxResult<PathBuf> {
        Ok(self.dir(id)?.join("minecraft"))
    }

    pub fn get(&self, id: &str) -> VxResult<Value> {
        match read_json_backup(&self.dir(id)?.join("instance.json")) {
            Some(d) if d.is_object() && d["id"] == id => Ok(d),
            _ => Err(VxError::not_found("That instance no longer exists")),
        }
    }

    pub fn folder(&self, id: &str) -> VxResult<PathBuf> {
        self.get(id)?;
        let p = self.game_dir(id)?;
        std::fs::create_dir_all(&p)?;
        Ok(p)
    }

    /// Play statistics, written like Python (last_played, playtime_s, sessions, longest_session_s). Never fails.
    pub fn record_play(&self, id: &str, seconds: f64) {
        let _g = self.lock.lock().unwrap();
        let result = (|| -> VxResult<()> {
            let mut d = self.get(id)?;
            let n = |v: &Value| v.as_f64().unwrap_or(0.0) as i64;
            d["last_played"] = json!(vx_core::now());
            d["playtime_s"] = json!(n(&d["playtime_s"]) + seconds as i64);
            d["sessions"] = json!(n(&d["sessions"]) + 1);
            d["longest_session_s"] = json!(n(&d["longest_session_s"]).max(seconds as i64));
            write_json(&self.dir(id)?.join("instance.json"), &d, true)
        })();
        if let Err(e) = result {
            tracing::warn!("Could not record playtime: {}", e.message);
        }
    }
}
