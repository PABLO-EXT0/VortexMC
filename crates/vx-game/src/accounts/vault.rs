//! Tokens, per account, in the system keychain and nowhere else on disk (services/tokenvault.py).
//!
//! Same item layout as Python, so either build reads the other's sign-ins: service `VortexMC`, a pointer item
//! `<account id>.n` holding `<generation>:<count>`, and the JSON split into `<id>.<generation>.<i>` items (written
//! first; the pointer last, so a cut write leaves the old generation whole). Python's `keyring` and the `keyring`
//! crate both store Secret Service items with the `service` and `username` attributes and Credential Manager
//! targets as `username@service`... see `KeyringRing` for the per-OS note. No keychain, or one that refuses a write:
//! the tokens stay in memory until the launcher closes; an old tokens.json is kept until the keychain accepts its tokens.

use serde_json::{Map, Value};
use std::collections::HashMap;
use std::sync::Mutex;
use vx_core::security::register_secret;
use vx_core::VxError;

pub const SERVICE: &str = "VortexMC";
pub const CHUNK: usize = if cfg!(windows) { 1000 } else { 1_000_000 };
pub const TOKEN_FIELDS: &[&str] = &["refresh_token", "token"];

/// A keychain as Python's `keyring` module exposes it.
pub trait Ring: Send + Sync {
    fn get_password(&self, service: &str, user: &str) -> Result<Option<String>, String>;
    fn set_password(&self, service: &str, user: &str, value: &str) -> Result<(), String>;
    fn delete_password(&self, service: &str, user: &str) -> Result<(), String>;
}

/// The OS keychain through the `keyring` crate.
///
/// Interop with the Python build: on Windows both use the Credential Manager target `<user>@<service>` (Python's
/// WinVaultKeyring uses target `<user>@<service>` too); on macOS both use a generic password with service and
/// account; on Linux both use Secret Service items with `service` and `username` attributes (the crate adds a
/// `target` attribute when writing, and searches by service + username, so Python's items are found).
pub struct KeyringRing;

fn entry(service: &str, user: &str) -> Result<keyring::Entry, String> {
    keyring::Entry::new(service, user).map_err(|e| e.to_string())
}

impl Ring for KeyringRing {
    fn get_password(&self, service: &str, user: &str) -> Result<Option<String>, String> {
        match entry(service, user)?.get_password() {
            Ok(v) => Ok(Some(v)),
            Err(keyring::Error::NoEntry) => Ok(None),
            Err(e) => Err(e.to_string()),
        }
    }
    fn set_password(&self, service: &str, user: &str, value: &str) -> Result<(), String> {
        entry(service, user)?
            .set_password(value)
            .map_err(|e| e.to_string())
    }
    fn delete_password(&self, service: &str, user: &str) -> Result<(), String> {
        entry(service, user)?
            .delete_credential()
            .map_err(|e| e.to_string())
    }
}

/// An in-process keychain for tests (Python's tests use a fake ring the same way).
#[derive(Default)]
pub struct MemoryRing(
    pub Mutex<HashMap<(String, String), String>>,
    pub Mutex<bool>,
);

impl MemoryRing {
    /// Make every call fail, like a locked keychain.
    pub fn lock(&self, locked: bool) {
        *self.1.lock().unwrap() = locked;
    }
}

impl Ring for MemoryRing {
    fn get_password(&self, s: &str, u: &str) -> Result<Option<String>, String> {
        if *self.1.lock().unwrap() {
            return Err("locked".into());
        }
        Ok(self.0.lock().unwrap().get(&(s.into(), u.into())).cloned())
    }
    fn set_password(&self, s: &str, u: &str, v: &str) -> Result<(), String> {
        if *self.1.lock().unwrap() {
            return Err("locked".into());
        }
        self.0
            .lock()
            .unwrap()
            .insert((s.into(), u.into()), v.into());
        Ok(())
    }
    fn delete_password(&self, s: &str, u: &str) -> Result<(), String> {
        if *self.1.lock().unwrap() {
            return Err("locked".into());
        }
        self.0
            .lock()
            .unwrap()
            .remove(&(s.into(), u.into()))
            .map(|_| ())
            .ok_or_else(|| "not found".into())
    }
}

/// The system keychain if one works here, else None. `VORTEXMC_TOKEN_STORE=memory` skips it.
pub fn system_keyring() -> Option<Box<dyn Ring>> {
    if std::env::var("VORTEXMC_TOKEN_STORE").as_deref() == Ok("memory") {
        return None;
    }
    match KeyringRing.get_password(SERVICE, "__vx_probe__") {
        Ok(_) => Some(Box::new(KeyringRing)),
        Err(e) => {
            tracing::info!("No system keychain: {}", e.split(':').next().unwrap_or(""));
            None
        }
    }
}

fn vault_error(message: &str) -> VxError {
    VxError::new("keychain", message)
}

fn hide(secrets: &Map<String, Value>) {
    for f in TOKEN_FIELDS {
        if let Some(s) = secrets.get(*f).and_then(Value::as_str) {
            register_secret(s);
        }
    }
}

pub struct TokenVault {
    ring: Option<Box<dyn Ring>>,
    chunk: usize,
    memory: Mutex<HashMap<String, Map<String, Value>>>,
    /// "" | "refused" | "full": the last write that stayed in memory
    pub unsaved: Mutex<String>,
    lock: Mutex<()>,
}

impl TokenVault {
    pub fn new(ring: Option<Box<dyn Ring>>, chunk: usize) -> Self {
        Self {
            ring,
            chunk,
            memory: Mutex::default(),
            unsaved: Mutex::default(),
            lock: Mutex::new(()),
        }
    }

    pub fn system() -> Self {
        Self::new(system_keyring(), CHUNK)
    }

    pub fn kind(&self) -> &'static str {
        if self.ring.is_some() {
            "keychain"
        } else {
            "memory"
        }
    }

    pub fn unsaved(&self) -> String {
        self.unsaved.lock().unwrap().clone()
    }

    fn pointer(ring: &dyn Ring, id: &str) -> Result<Option<(String, usize)>, String> {
        let Some(raw) = ring
            .get_password(SERVICE, &format!("{id}.n"))?
            .filter(|r| !r.is_empty())
        else {
            return Ok(None);
        };
        let (generation, count) = raw
            .rsplit_once(':')
            .map(|(g, c)| (g.to_string(), c))
            .unwrap_or((String::new(), raw.as_str()));
        Ok(Some((
            generation,
            count.parse().map_err(|_| "bad pointer".to_string())?,
        )))
    }

    fn key(id: &str, generation: &str, i: usize) -> String {
        if generation.is_empty() {
            format!("{id}.{i}")
        } else {
            format!("{id}.{generation}.{i}")
        }
    }

    fn ring_get(ring: &dyn Ring, id: &str) -> Result<Option<Map<String, Value>>, String> {
        let Some((g, n)) = Self::pointer(ring, id)? else {
            return Ok(None);
        };
        let mut text = String::new();
        for i in 0..n {
            text += &ring
                .get_password(SERVICE, &Self::key(id, &g, i))?
                .ok_or("missing piece")?;
        }
        match serde_json::from_str::<Value>(&text).map_err(|e| e.to_string())? {
            Value::Object(m) => Ok(Some(m)),
            _ => Err("not an object".into()),
        }
    }

    fn ring_put(&self, ring: &dyn Ring, id: &str, text: &str) -> Result<(), String> {
        let old = Self::pointer(ring, id)?;
        let generation = hex::encode(rand::random::<[u8; 3]>());
        let chars: Vec<char> = text.chars().collect();
        let parts: Vec<String> = chars
            .chunks(self.chunk.max(1))
            .map(|c| c.iter().collect())
            .collect();
        for (i, p) in parts.iter().enumerate() {
            ring.set_password(SERVICE, &Self::key(id, &generation, i), p)?;
        }
        ring.set_password(
            SERVICE,
            &format!("{id}.n"),
            &format!("{generation}:{}", parts.len()),
        )?;
        if let Some((g, n)) = old {
            Self::forget(ring, id, &g, n);
        }
        Ok(())
    }

    fn forget(ring: &dyn Ring, id: &str, g: &str, n: usize) {
        for i in 0..n {
            let _ = ring.delete_password(SERVICE, &Self::key(id, g, i));
        }
    }

    /// The secrets, or None when there are none. A keychain that cannot be read is an error, never "signed out".
    pub fn get(&self, id: &str) -> Result<Option<Map<String, Value>>, VxError> {
        let _g = self.lock.lock().unwrap();
        if let Some(m) = self.memory.lock().unwrap().get(id) {
            return Ok(Some(m.clone()));
        }
        let Some(ring) = &self.ring else {
            return Ok(None);
        };
        match Self::ring_get(ring.as_ref(), id) {
            Ok(found) => {
                if let Some(f) = &found {
                    hide(f);
                }
                Ok(found)
            }
            Err(_) => {
                tracing::warn!("Keychain read failed");
                Err(vault_error(
                    "The system keychain could not be read. Unlock it and try again.",
                ))
            }
        }
    }

    /// true when the keychain took it; false: it lives in memory until the launcher closes.
    pub fn put(&self, id: &str, secrets: &Map<String, Value>) -> bool {
        let _g = self.lock.lock().unwrap();
        hide(secrets);
        *self.unsaved.lock().unwrap() = String::new();
        if let Some(ring) = &self.ring {
            let text = vx_core::pyjson::dumps(
                &Value::Object(secrets.clone()),
                vx_core::pyjson::Style::Default,
            );
            match self.ring_put(ring.as_ref(), id, &text) {
                Ok(()) => {
                    self.memory.lock().unwrap().remove(id);
                    return true;
                }
                Err(e) => {
                    let full = cfg!(windows) && e.contains("1312")
                        || e.to_lowercase().contains("not enough memory");
                    *self.unsaved.lock().unwrap() = if full { "full" } else { "refused" }.into();
                    tracing::warn!("Keychain write failed, keeping the sign-in in memory");
                }
            }
        }
        self.memory
            .lock()
            .unwrap()
            .insert(id.into(), secrets.clone());
        false
    }

    /// Gone from memory and the keychain, or an error: a sign-out that failed must not look done.
    pub fn delete(&self, id: &str) -> Result<(), VxError> {
        let _g = self.lock.lock().unwrap();
        self.memory.lock().unwrap().remove(id);
        let Some(ring) = &self.ring else {
            return Ok(());
        };
        let gone = (|| -> Result<bool, String> {
            let Some((g, n)) = Self::pointer(ring.as_ref(), id)? else {
                return Ok(true);
            };
            Self::forget(ring.as_ref(), id, &g, n);
            ring.delete_password(SERVICE, &format!("{id}.n"))?;
            Ok(ring.get_password(SERVICE, &format!("{id}.n"))?.is_none())
        })()
        .unwrap_or(false);
        if gone {
            Ok(())
        } else {
            Err(vault_error(
                "The system keychain refused to remove this sign-in. Unlock it and try again.",
            ))
        }
    }

    /// Move a tokens.json left by a build from before M20 into the vault, then remove the file.
    pub fn adopt_file(&self, path: &std::path::Path) -> usize {
        if !path.is_file() {
            return 0;
        }
        let found: Vec<(String, Map<String, Value>)> = match vx_core::fsutil::read_json(path) {
            Some(Value::Object(m)) => m
                .into_iter()
                .filter_map(|(k, v)| v.as_object().cloned().map(|o| (k, o)))
                .collect(),
            _ => vec![],
        };
        let all_saved = found.iter().fold(true, |ok, (id, s)| self.put(id, s) && ok);
        if all_saved {
            let _ = std::fs::remove_file(path);
        } else {
            tracing::warn!("Keychain refused some sign-ins, keeping the old tokens file");
        }
        found.len()
    }
}
