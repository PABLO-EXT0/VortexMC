//! Tokens, per account, in the system keychain and nowhere else on disk (services/tokenvault.py).
//!
//! Same item layout as Python, so either build reads the other's sign-ins: service `VortexMC`, a pointer item
//! `<account id>.n` holding `<generation>:<count>`, and the JSON split into `<id>.<generation>.<i>` items (written
//! first; the pointer last, so a cut write leaves the old generation whole). See `KeyringRing` for the per-OS notes.
//!
//! No keychain, or one that refuses a write: the tokens stay in memory only and are lost when the launcher closes.
//! They are never written to disk in plaintext. An old tokens.json is migrated into the vault by `adopt_file` and
//! then deleted, so no plaintext copy is left behind.

use serde_json::{Map, Value};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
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
/// Interop with the Python build, per OS:
/// - Windows: this crate (keyring 3.x, `windows-native`) names the Credential Manager target `<user>.<service>`
///   (keyring-3.6.3 src/windows.rs). Python's WinVaultKeyring writes `<user>@<service>` for compound names, so
///   items written by the Python build may not be found here. Not verified on Windows: until it is, a Windows user
///   migrating from Python may need to sign in again.
/// - macOS and Linux: not checked against the Python build here; see the module docs of the keyring crate.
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
    /// Per account id: "refused" | "full" for each sign-in whose keychain write failed and that is still memory-only.
    unsaved: Mutex<HashMap<String, &'static str>>,
    /// An old tokens.json that could not be deleted after migration. Kept only so that sign-outs still remove it.
    legacy_path: Mutex<Option<PathBuf>>,
    lock: Mutex<()>,
}

impl TokenVault {
    pub fn new(ring: Option<Box<dyn Ring>>, chunk: usize) -> Self {
        Self {
            ring,
            chunk,
            memory: Mutex::default(),
            unsaved: Mutex::default(),
            legacy_path: Mutex::default(),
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

    /// "" when every sign-in is in the keychain (or there is none); "full" or "refused" while any one is memory-only.
    pub fn unsaved(&self) -> String {
        let m = self.unsaved.lock().unwrap();
        if m.values().any(|r| *r == "full") {
            "full"
        } else if m.is_empty() {
            ""
        } else {
            "refused"
        }
        .into()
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
        let saved = match &self.ring {
            Some(ring) => {
                let text = vx_core::pyjson::dumps(
                    &Value::Object(secrets.clone()),
                    vx_core::pyjson::Style::Default,
                );
                match self.ring_put(ring.as_ref(), id, &text) {
                    Ok(()) => true,
                    Err(e) => {
                        let full = cfg!(windows) && e.contains("1312")
                            || e.to_lowercase().contains("not enough memory");
                        self.unsaved
                            .lock()
                            .unwrap()
                            .insert(id.into(), if full { "full" } else { "refused" });
                        tracing::warn!("Keychain write failed, keeping the sign-in in memory");
                        false
                    }
                }
            }
            None => false,
        };
        if saved {
            self.unsaved.lock().unwrap().remove(id);
            self.memory.lock().unwrap().remove(id);
        } else {
            self.memory
                .lock()
                .unwrap()
                .insert(id.into(), secrets.clone());
        }
        // Never write a token into a tokens.json; drop this id from one that could not be deleted earlier.
        if self.drop_from_legacy(id).is_err() {
            tracing::warn!("Could not update tokens.json");
        }
        saved
    }

    /// Gone from memory, the keychain and tokens.json, or an error: a sign-out that failed must not look done.
    pub fn delete(&self, id: &str) -> Result<(), VxError> {
        let _g = self.lock.lock().unwrap();
        self.memory.lock().unwrap().remove(id);
        self.unsaved.lock().unwrap().remove(id);
        let gone = match &self.ring {
            None => true,
            Some(ring) => (|| -> Result<bool, String> {
                let Some((g, n)) = Self::pointer(ring.as_ref(), id)? else {
                    return Ok(true);
                };
                Self::forget(ring.as_ref(), id, &g, n);
                ring.delete_password(SERVICE, &format!("{id}.n"))?;
                Ok(ring.get_password(SERVICE, &format!("{id}.n"))?.is_none())
            })()
            .unwrap_or(false),
        };
        if !gone {
            return Err(vault_error(
                "The system keychain refused to remove this sign-in. Unlock it and try again.",
            ));
        }
        self.drop_from_legacy(id).map_err(|_| {
            vault_error("Could not update tokens.json. Remove the file and try again.")
        })
    }

    /// Remove `id` from the leftover tokens.json, if there is one (the file is removed once it is empty).
    fn drop_from_legacy(&self, id: &str) -> Result<(), std::io::Error> {
        let mut path = self.legacy_path.lock().unwrap();
        let Some(p) = path.as_ref() else {
            return Ok(());
        };
        let result = remove_id_from_file(p, id);
        // Keep scrubbing until the file is really gone: a leftover file can still hold other ids.
        let file_gone = !p.exists();
        if result.is_ok() && file_gone {
            *path = None;
        }
        result
    }

    /// Move a tokens.json left by a build from before M20 into the vault, then delete it. Each sign-in goes to the
    /// keychain when it takes it, else to memory only (lost when the launcher closes). An unreadable file is deleted too.
    pub fn adopt_file(&self, path: &Path) -> usize {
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
        let count = found.len();
        let mut memory_only = 0;
        for (id, secrets) in found {
            if !self.put(&id, &secrets) {
                memory_only += 1;
            }
        }
        match std::fs::remove_file(path) {
            Ok(()) => {}
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
            Err(_) => {
                tracing::warn!(
                    "Could not delete the old tokens.json; it will be cleaned on sign-out"
                );
                *self.legacy_path.lock().unwrap() = Some(path.to_path_buf());
            }
        }
        if memory_only > 0 {
            tracing::warn!("{memory_only} sign-in(s) kept in memory only and will be lost when the launcher closes");
        }
        count
    }
}

/// Remove `id` from a tokens.json; the file is removed when nothing is left in it. A missing file is not an error.
fn remove_id_from_file(path: &Path, id: &str) -> Result<(), std::io::Error> {
    if !path.exists() {
        return Ok(());
    }
    let mut entries = match vx_core::fsutil::read_json(path) {
        Some(Value::Object(m)) => m,
        _ => Map::new(),
    };
    entries.remove(id);
    if entries.is_empty() {
        return match std::fs::remove_file(path) {
            Err(e) if e.kind() != std::io::ErrorKind::NotFound => Err(e),
            _ => Ok(()),
        };
    }
    let text = vx_core::pyjson::dumps_indent2(&Value::Object(entries));
    vx_core::fsutil::write_private(path, text.as_bytes())
        .map_err(|e| std::io::Error::other(e.to_string()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    use std::sync::Arc;

    /// A MemoryRing the test keeps a handle to, so it can lock the keychain while the vault owns it.
    struct Shared(Arc<MemoryRing>);

    impl Ring for Shared {
        fn get_password(&self, s: &str, u: &str) -> Result<Option<String>, String> {
            self.0.get_password(s, u)
        }
        fn set_password(&self, s: &str, u: &str, v: &str) -> Result<(), String> {
            self.0.set_password(s, u, v)
        }
        fn delete_password(&self, s: &str, u: &str) -> Result<(), String> {
            self.0.delete_password(s, u)
        }
    }

    /// Refuses every write whose user name starts with `refuse`, like a keychain that takes some items only.
    struct Picky {
        inner: MemoryRing,
        refuse: &'static str,
    }

    impl Ring for Picky {
        fn get_password(&self, s: &str, u: &str) -> Result<Option<String>, String> {
            self.inner.get_password(s, u)
        }
        fn set_password(&self, s: &str, u: &str, v: &str) -> Result<(), String> {
            if u.starts_with(self.refuse) {
                return Err("refused".into());
            }
            self.inner.set_password(s, u, v)
        }
        fn delete_password(&self, s: &str, u: &str) -> Result<(), String> {
            self.inner.delete_password(s, u)
        }
    }

    fn secrets(token: &str) -> Map<String, Value> {
        json!({"refresh_token": format!("refresh-{token}"), "token": token})
            .as_object()
            .unwrap()
            .clone()
    }

    fn write_tokens(path: &Path, entries: &[(&str, &str)]) {
        let mut m = Map::new();
        for (id, token) in entries {
            m.insert(id.to_string(), Value::Object(secrets(token)));
        }
        std::fs::write(path, Value::Object(m).to_string()).unwrap();
    }

    #[test]
    fn signed_out_account_does_not_come_back_without_keychain() {
        let t = tempfile::tempdir().unwrap();
        let path = t.path().join("tokens.json");
        write_tokens(&path, &[("a", "t-a"), ("b", "t-b")]);
        let v = TokenVault::new(None, 10);
        assert_eq!(v.adopt_file(&path), 2);
        assert!(!path.exists(), "the migrated file is deleted");
        assert_eq!(v.get("a").unwrap().unwrap(), secrets("t-a"));
        v.delete("a").unwrap();
        assert!(v.get("a").unwrap().is_none());
        assert!(!path.exists(), "a sign-out writes no file");
        assert_eq!(v.get("b").unwrap().unwrap(), secrets("t-b"));
    }

    #[test]
    fn no_keychain_never_writes_tokens_to_disk() {
        let t = tempfile::tempdir().unwrap();
        let path = t.path().join("tokens.json");
        write_tokens(&path, &[("b", "t-b")]);
        let v = TokenVault::new(None, 10);
        assert_eq!(v.adopt_file(&path), 1);
        assert!(!path.exists(), "adopt_file deletes the file");
        assert!(!v.put("b", &secrets("t-b2")), "no keychain: memory only");
        assert!(
            !path.exists(),
            "a refreshed token does not recreate tokens.json"
        );
        assert_eq!(v.get("b").unwrap().unwrap(), secrets("t-b2"));
        // a restart finds no file, so memory-only sign-ins are gone (the policy)
        assert_eq!(TokenVault::new(None, 10).adopt_file(&path), 0);
    }

    #[test]
    fn unreadable_tokens_json_is_still_deleted() {
        let t = tempfile::tempdir().unwrap();
        let path = t.path().join("tokens.json");
        std::fs::write(&path, "not json {").unwrap();
        let v = TokenVault::new(None, 10);
        assert_eq!(v.adopt_file(&path), 0);
        assert!(!path.exists());
    }

    #[test]
    fn keychain_takes_what_it_accepts_and_memory_keeps_the_rest() {
        let t = tempfile::tempdir().unwrap();
        let path = t.path().join("tokens.json");
        write_tokens(&path, &[("acct-a", "t-a"), ("acct-b", "t-b")]);
        let ring = Picky {
            inner: MemoryRing::default(),
            refuse: "acct-a",
        };
        let v = TokenVault::new(Some(Box::new(ring)), 10);
        assert_eq!(v.adopt_file(&path), 2);
        assert!(!path.exists(), "no plaintext left on disk");
        assert_eq!(v.unsaved(), "refused");
        assert_eq!(v.get("acct-a").unwrap().unwrap(), secrets("t-a"));
        assert_eq!(v.get("acct-b").unwrap().unwrap(), secrets("t-b"));
        v.delete("acct-b").unwrap();
        assert_eq!(v.unsaved(), "refused");
        v.delete("acct-a").unwrap();
        assert!(!path.exists());
        assert_eq!(v.unsaved(), "");
    }

    #[test]
    fn refused_sign_out_keeps_the_account_until_the_keychain_unlocks() {
        let t = tempfile::tempdir().unwrap();
        let path = t.path().join("tokens.json");
        write_tokens(&path, &[("a", "t-a"), ("b", "t-b")]);
        let ring = Arc::new(MemoryRing::default());
        ring.lock(true);
        let v = TokenVault::new(Some(Box::new(Shared(ring.clone()))), 10);
        assert_eq!(v.adopt_file(&path), 2);
        assert!(!path.exists());
        assert_eq!(v.delete("a").unwrap_err().code, "keychain");
        ring.lock(false);
        v.delete("a").unwrap();
        assert!(v.get("a").unwrap().is_none());
        assert!(!path.exists());
    }

    #[test]
    fn unsaved_clears_only_when_no_account_is_memory_only() {
        let ring = Arc::new(MemoryRing::default());
        let v = TokenVault::new(Some(Box::new(Shared(ring.clone()))), 10);
        ring.lock(true);
        assert!(!v.put("a", &secrets("t-a")));
        assert_eq!(v.unsaved(), "refused");
        ring.lock(false);
        assert!(v.put("b", &secrets("t-b")), "b reaches the keychain");
        assert_eq!(v.unsaved(), "refused", "a is still memory-only");
        assert!(v.put("a", &secrets("t-a2")));
        assert_eq!(v.unsaved(), "");
    }
}
