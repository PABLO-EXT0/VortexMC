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
        let rows: Value = if self.path.is_file() {
            match std::fs::read_to_string(&self.path)
                .ok()
                .and_then(|t| serde_json::from_str(&t).ok())
            {
                Some(v) => v,
                None => {
                    tracing::warn!(
                        "home_servers.json could not be read; starting with an empty list"
                    );
                    return vec![];
                }
            }
        } else {
            json!([])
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
        out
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
        let mut rows = self.list();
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
        let rows = self.list();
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
