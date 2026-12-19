//! The account list on disk (services/accounts.py). Holds no secrets.

use md5::{Digest, Md5};
use regex::Regex;
use serde_json::{json, Map, Value};
use std::path::PathBuf;
use std::sync::{LazyLock, Mutex};
use vx_core::fsutil::{read_json_backup, write_json};
use vx_core::{VxError, VxResult};

static NAME: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^[A-Za-z0-9_]{3,16}\z").unwrap());

/// The id the game itself derives for an offline player (`UUID.nameUUIDFromBytes("OfflinePlayer:" + name)`).
pub fn offline_uuid(name: &str) -> String {
    let mut d: [u8; 16] = Md5::digest(format!("OfflinePlayer:{name}").as_bytes()).into();
    d[6] = (d[6] & 0x0f) | 0x30; // version 3
    d[8] = (d[8] & 0x3f) | 0x80; // RFC 4122 variant
    hex::encode(d)
}

fn new_id() -> String {
    uuid::Uuid::new_v4().simple().to_string()[..12].to_string()
}

pub struct Accounts {
    pub path: PathBuf,
    lock: Mutex<()>,
}

impl Accounts {
    pub fn new(path: impl Into<PathBuf>) -> Self {
        Self {
            path: path.into(),
            lock: Mutex::new(()),
        }
    }

    fn load(&self) -> Map<String, Value> {
        match read_json_backup(&self.path) {
            Some(Value::Object(m)) if m.get("accounts").is_some_and(Value::is_array) => m,
            _ => json!({"accounts": [], "active": null})
                .as_object()
                .unwrap()
                .clone(),
        }
    }

    fn save(&self, data: &Map<String, Value>) -> VxResult<()> {
        write_json(&self.path, &Value::Object(data.clone()), true)
    }

    fn rows(data: &mut Map<String, Value>) -> &mut Vec<Value> {
        data.get_mut("accounts")
            .and_then(Value::as_array_mut)
            .unwrap()
    }

    pub fn list(&self) -> Value {
        let _g = self.lock.lock().unwrap();
        Value::Object(self.load())
    }

    pub fn add_offline(&self, name: &str) -> VxResult<Value> {
        if !NAME.is_match(name) {
            return Err(VxError::validation(
                "Player names are 3 to 16 letters, digits or underscores",
            ));
        }
        let _g = self.lock.lock().unwrap();
        let mut data = self.load();
        let exists = data["accounts"].as_array().unwrap().iter().any(|a| {
            a["name"]
                .as_str()
                .is_some_and(|n| n.to_lowercase() == name.to_lowercase())
                && a["type"] == "offline"
        });
        if exists {
            return Err(VxError::validation(format!("{name} already exists")));
        }
        let account =
            json!({"id": new_id(), "type": "offline", "name": name, "uuid": offline_uuid(name)});
        let id = account["id"].clone();
        Self::rows(&mut data).push(account);
        if !vx_core::bridge::truthy(data.get("active").unwrap_or(&Value::Null)) {
            data.insert("active".into(), id);
        }
        self.save(&data)?;
        Ok(Value::Object(data))
    }

    pub fn remove(&self, account_id: &str) -> VxResult<Value> {
        let _g = self.lock.lock().unwrap();
        let mut data = self.load();
        let before = data["accounts"].as_array().unwrap().len();
        Self::rows(&mut data).retain(|a| a["id"] != account_id);
        if data["accounts"].as_array().unwrap().len() == before {
            return Err(VxError::not_found("That account no longer exists"));
        }
        if data.get("active").and_then(Value::as_str) == Some(account_id) {
            let next = data["accounts"]
                .as_array()
                .unwrap()
                .first()
                .map(|a| a["id"].clone())
                .unwrap_or(Value::Null);
            data.insert("active".into(), next);
        }
        self.save(&data)?;
        Ok(Value::Object(data))
    }

    pub fn set_active(&self, account_id: &str) -> VxResult<Value> {
        let _g = self.lock.lock().unwrap();
        let mut data = self.load();
        if !data["accounts"]
            .as_array()
            .unwrap()
            .iter()
            .any(|a| a["id"] == account_id)
        {
            return Err(VxError::not_found("That account no longer exists"));
        }
        data.insert("active".into(), json!(account_id));
        self.save(&data)?;
        Ok(Value::Object(data))
    }

    /// Add a signed-in profile (microsoft, elyby), or update the one with the same type and uuid.
    pub fn save_signed_in(
        &self,
        kind: &str,
        fields: &Map<String, Value>,
        activate: bool,
    ) -> VxResult<Value> {
        let _g = self.lock.lock().unwrap();
        let mut data = self.load();
        let rows = Self::rows(&mut data);
        let pos = rows
            .iter()
            .position(|a| a["type"] == kind && a["uuid"] == fields["uuid"]);
        let i = match pos {
            Some(i) => i,
            None => {
                rows.push(json!({"id": new_id(), "type": kind}));
                rows.len() - 1
            }
        };
        for (k, v) in fields {
            rows[i][k.as_str()] = v.clone();
        }
        let account = rows[i].clone();
        if activate {
            data.insert("active".into(), account["id"].clone());
        }
        self.save(&data)?;
        Ok(account)
    }

    pub fn update(&self, account_id: &str, fields: &Map<String, Value>) -> VxResult<()> {
        let _g = self.lock.lock().unwrap();
        let mut data = self.load();
        if let Some(a) = Self::rows(&mut data)
            .iter_mut()
            .find(|a| a["id"] == account_id)
        {
            for (k, v) in fields {
                a[k.as_str()] = v.clone();
            }
            self.save(&data)?;
        }
        Ok(())
    }

    pub fn get(&self, account_id: &str) -> VxResult<Value> {
        self.list()["accounts"]
            .as_array()
            .unwrap()
            .iter()
            .find(|a| a["id"] == account_id)
            .cloned()
            .ok_or_else(|| VxError::not_found("That account no longer exists"))
    }

    /// The selected account. If `active` is null or names a removed account, the first account is chosen and saved as
    /// the new active one, so Play does not claim there are no profiles.
    pub fn active(&self) -> Option<Value> {
        let _g = self.lock.lock().unwrap();
        let mut data = self.load();
        let rows = data["accounts"].as_array()?.clone();
        if let Some(a) = rows.iter().find(|a| a["id"] == data["active"]) {
            return Some(a.clone());
        }
        let first = rows.first()?.clone();
        data.insert("active".into(), first["id"].clone());
        if let Err(e) = self.save(&data) {
            tracing::warn!("Could not save the active account: {}", e.message);
        }
        Some(first)
    }
}

/// `{k: v}` from pairs, for `update` calls.
pub fn fields(pairs: &[(&str, Value)]) -> Map<String, Value> {
    pairs
        .iter()
        .map(|(k, v)| (k.to_string(), v.clone()))
        .collect()
}
