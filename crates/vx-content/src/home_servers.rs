//! services/home_servers.py: the servers a player adds on Home (name + address), kept in home_servers.json.

use crate::server_ping::{parse_address, ping_many};
use crate::servers::{address, clean_name};
use serde_json::{json, Value};
use std::path::PathBuf;
use std::sync::Mutex;
use vx_core::pyjson::{dumps, Style};
use vx_core::{VxError, VxResult};

pub const MAX_SERVERS: usize = 12;

pub struct HomeServers {
    path: PathBuf,
    lock: Mutex<()>,
}

impl HomeServers {
    pub fn new(path: impl Into<PathBuf>) -> Self {
        Self {
            path: path.into(),
            lock: Mutex::new(()),
        }
    }

    pub fn list(&self) -> Vec<Value> {
        self.load().unwrap_or_else(|e| {
            tracing::warn!("home_servers.json could not be read: {}", e.message);
            vec![]
        })
    }

    /// The saved servers. A file that is not a JSON list is moved aside (never overwritten) and reported as an error.
    fn load(&self) -> VxResult<Vec<Value>> {
        if !self.path.is_file() {
            return Ok(vec![]);
        }
        let parsed = std::fs::read_to_string(&self.path)
            .ok()
            .and_then(|t| serde_json::from_str::<Value>(&t).ok())
            .filter(|v| v.is_array());
        let Some(rows) = parsed else {
            let to = self.set_aside()?;
            return Err(VxError::validation(format!(
                "home_servers.json could not be read, so it was moved to {}. Your saved servers are still in that file.",
                to.display()
            )));
        };
        let mut out = vec![];
        for r in rows.as_array().into_iter().flatten() {
            let (Some(id), true, true) = (
                r["id"].as_str(),
                r["name"].is_string(),
                r["address"].is_string(),
            ) else {
                continue;
            };
            if let (Ok(name), Ok(addr)) = (clean_name(&r["name"]), address(&r["address"])) {
                out.push(json!({"id": id.chars().take(16).collect::<String>(), "name": name, "address": addr}));
            }
        }
        out.truncate(MAX_SERVERS);
        Ok(out)
    }

    /// Renames the unreadable file to `home_servers.json.bad-<ms>` so a later save cannot overwrite it.
    fn set_aside(&self) -> VxResult<PathBuf> {
        let ms = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_millis())
            .unwrap_or(0);
        let name = format!(
            "{}.bad-{ms}",
            self.path.file_name().unwrap_or_default().to_string_lossy()
        );
        let to = self.path.with_file_name(name);
        std::fs::rename(&self.path, &to).map_err(|e| {
            VxError::fs(format!(
                "Could not move the unreadable server list aside: {e}"
            ))
        })?;
        Ok(to)
    }

    fn save(&self, rows: Vec<Value>) -> VxResult<Vec<Value>> {
        let tmp = self.path.with_extension("tmp");
        std::fs::write(&tmp, dumps(&Value::Array(rows.clone()), Style::Default))
            .and_then(|_| std::fs::rename(&tmp, &self.path))
            .map_err(|e| VxError::fs(format!("Could not save the server list: {e}")))?;
        Ok(rows)
    }

    pub fn add(&self, name: &Value, addr: &Value) -> VxResult<Vec<Value>> {
        let _g = self.lock.lock().unwrap();
        let mut rows = self.load()?;
        if rows.len() >= MAX_SERVERS {
            return Err(VxError::validation(format!(
                "Home keeps up to {MAX_SERVERS} servers. Remove one first."
            )));
        }
        let new = json!({"id": &uuid::Uuid::new_v4().simple().to_string()[..8], "name": clean_name(name)?, "address": address(addr)?});
        parse_address(&new["address"])?;
        rows.push(new);
        self.save(rows)
    }

    pub fn remove(&self, id: &str) -> VxResult<Vec<Value>> {
        let _g = self.lock.lock().unwrap();
        let rows = self.load()?;
        if !rows.iter().any(|r| r["id"] == id) {
            return Err(VxError::validation("That server is no longer in the list"));
        }
        self.save(rows.into_iter().filter(|r| r["id"] != id).collect())
    }

    pub fn get(&self, id: &str) -> VxResult<Value> {
        self.list()
            .into_iter()
            .find(|r| r["id"] == id)
            .ok_or_else(|| VxError::validation("That server is no longer in the list"))
    }

    pub fn ping(&self) -> Value {
        let rows = self.list();
        let addrs: Vec<String> = rows
            .iter()
            .map(|r| r["address"].as_str().unwrap().to_string())
            .collect();
        let mut out = serde_json::Map::new();
        for (r, res) in rows.iter().zip(ping_many(&addrs)) {
            out.insert(r["id"].as_str().unwrap().to_string(), res);
        }
        Value::Object(out)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn corrupt_file_is_moved_aside_and_not_overwritten() {
        let d = tempfile::tempdir().unwrap();
        let path = d.path().join("home_servers.json");
        std::fs::write(&path, "[{\"id\": \"a\", \"name\": \"x\",}]").unwrap();
        let hs = HomeServers::new(&path);
        let err = hs.add(&json!("New"), &json!("example.org")).unwrap_err();
        assert!(err.message.contains("moved to"), "{}", err.message);
        assert!(!path.exists());
        let bad: Vec<_> = std::fs::read_dir(d.path())
            .unwrap()
            .flatten()
            .map(|e| e.file_name().to_string_lossy().to_string())
            .filter(|n| n.starts_with("home_servers.json.bad-"))
            .collect();
        assert_eq!(bad.len(), 1);
        // the next add starts a fresh list; the damaged file is still there
        assert_eq!(
            hs.add(&json!("New"), &json!("example.org")).unwrap().len(),
            1
        );
    }
}
