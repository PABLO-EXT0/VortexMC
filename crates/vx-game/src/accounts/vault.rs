//! Tokens, per account, in the system keychain and nowhere else on disk (services/tokenvault.py).
//!
//! Same item layout as Python, so either build reads the other's sign-ins: service `VortexMC`, a pointer item
//! `<account id>.n` holding `<generation>:<count>`, and the JSON split into `<id>.<generation>.<i>` items (written
//! first; the pointer last, so a cut write leaves the old generation whole). See `KeyringRing` for the per-OS notes.
//!
//! No keychain, or one that refuses a write: the tokens stay in memory until the launcher closes. An old tokens.json
//! keeps only the sign-ins that are not in the keychain, and it is rewritten whenever one of them changes or is
//! removed, so a signed-out account never comes back and the others survive.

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

/// The tokens.json kept for the sign-ins the keychain did not take. Holds only those entries.
struct LegacyFile {
    path: PathBuf,
    entries: Map<String, Value>,
}

pub struct TokenVault {
    ring: Option<Box<dyn Ring>>,
    chunk: usize,
    memory: Mutex<HashMap<String, Map<String, Value>>>,
    /// Per account id: "refused" | "full" for each sign-in whose keychain write failed and that is still memory-only.
    unsaved: Mutex<HashMap<String, &'static str>>,
    legacy: Mutex<Option<LegacyFile>>,
    lock: Mutex<()>,
}

impl TokenVault {
    pub fn new(ring: Option<Box<dyn Ring>>, chunk: usize) -> Self {
        Self {
            ring,
            chunk,
            memory: Mutex::default(),
            unsaved: Mutex::default(),
            legacy: Mutex::default(),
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
        // An old tokens.json entry follows this sign-in: dropped once the keychain has it, refreshed otherwise.
        let mut legacy = self.legacy.lock().unwrap();
        if let Some(f) = legacy.as_mut() {
            if f.entries.contains_key(id) {
                if saved {
                    f.entries.remove(id);
                } else {
                    f.entries.insert(id.into(), Value::Object(secrets.clone()));
                }
                if write_legacy(&mut legacy).is_err() {
                    tracing::warn!("Could not update tokens.json");
                }
            }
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
        let mut legacy = self.legacy.lock().unwrap();
        if let Some(f) = legacy.as_mut() {
            f.entries.remove(id);
        }
        write_legacy(&mut legacy).map_err(|_| {
            vault_error("Could not update tokens.json. Remove the file and try again.")
        })
    }

    /// Move a tokens.json left by a build from before M20 into the vault. Sign-ins the keychain takes leave the file;
    /// the rest stay in it (and in memory) until they are signed out or the keychain takes them.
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
        let mut pending = Map::new();
        for (id, secrets) in found {
            if !self.put(&id, &secrets) {
                pending.insert(id, Value::Object(secrets));
            }
        }
        let mut legacy = self.legacy.lock().unwrap();
        *legacy = Some(LegacyFile {
            path: path.to_path_buf(),
            entries: pending,
        });
        if write_legacy(&mut legacy).is_err() {
            tracing::warn!("Could not update tokens.json");
        } else if legacy.is_some() {
            tracing::warn!("Keychain refused some sign-ins, keeping them in tokens.json");
        }
        count
    }
}

/// Rewrite the legacy file to hold exactly its entries; no entries: remove it. On error the file is left as it was
/// and `legacy` keeps its entries, so the next change tries again.
fn write_legacy(legacy: &mut Option<LegacyFile>) -> Result<(), std::io::Error> {
    let Some(f) = legacy.as_ref() else {
        return Ok(());
    };
    if f.entries.is_empty() {
        match std::fs::remove_file(&f.path) {
            Ok(()) => {}
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
            Err(e) => return Err(e),
        }
        *legacy = None;
        return Ok(());
    }
    let text = vx_core::pyjson::dumps_indent2(&Value::Object(f.entries.clone()));
    vx_core::fsutil::write_private(&f.path, text.as_bytes())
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

    /// The account ids in tokens.json, sorted; None when the file is gone.
    fn file_ids(path: &Path) -> Option<Vec<String>> {
        let v = vx_core::fsutil::read_json(path)?;
        let mut ids: Vec<String> = v.as_object()?.keys().cloned().collect();
        ids.sort();
        Some(ids)
    }

    #[test]
    fn signed_out_account_does_not_come_back_without_keychain() {
        let t = tempfile::tempdir().unwrap();
        let path = t.path().join("tokens.json");
        write_tokens(&path, &[("a", "t-a"), ("b", "t-b")]);
        let v = TokenVault::new(None, 10);
        assert_eq!(v.adopt_file(&path), 2);
        assert_eq!(file_ids(&path), Some(vec!["a".into(), "b".into()]));
        v.delete("a").unwrap();
        assert_eq!(
            file_ids(&path),
            Some(vec!["b".into()]),
            "a is gone from the file"
        );
        // a restart re-adopts only what is left
        let again = TokenVault::new(None, 10);
        assert_eq!(again.adopt_file(&path), 1);
        assert!(again.get("a").unwrap().is_none());
        assert_eq!(again.get("b").unwrap().unwrap(), secrets("t-b"));
    }

    #[test]
    fn removing_the_last_account_deletes_tokens_json() {
        let t = tempfile::tempdir().unwrap();
        let path = t.path().join("tokens.json");
        write_tokens(&path, &[("a", "t-a")]);
        let v = TokenVault::new(None, 10);
        assert_eq!(v.adopt_file(&path), 1);
        assert!(path.exists(), "kept while it holds a sign-in");
        v.delete("a").unwrap();
        assert!(!path.exists(), "deleted once empty");
        assert_eq!(TokenVault::new(None, 10).adopt_file(&path), 0);
    }

    #[test]
    fn remaining_accounts_keep_their_tokens_across_restarts() {
        let t = tempfile::tempdir().unwrap();
        let path = t.path().join("tokens.json");
        write_tokens(&path, &[("a", "t-a"), ("b", "t-b")]);
        assert_eq!(TokenVault::new(None, 10).adopt_file(&path), 2);
        assert_eq!(
            file_ids(&path),
            Some(vec!["a".into(), "b".into()]),
            "nothing removed"
        );
        // a refreshed token for b replaces the stale one in the file
        let v = TokenVault::new(None, 10);
        v.adopt_file(&path);
        assert!(!v.put("b", &secrets("t-b2")));
        let restarted = TokenVault::new(None, 10);
        assert_eq!(restarted.adopt_file(&path), 2);
        assert_eq!(restarted.get("b").unwrap().unwrap(), secrets("t-b2"));
        assert_eq!(restarted.get("a").unwrap().unwrap(), secrets("t-a"));
    }

    #[test]
    fn keychain_takes_what_it_accepts_and_the_file_keeps_the_rest() {
        let t = tempfile::tempdir().unwrap();
        let path = t.path().join("tokens.json");
        write_tokens(&path, &[("acct-a", "t-a"), ("acct-b", "t-b")]);
        let ring = Picky {
            inner: MemoryRing::default(),
            refuse: "acct-a",
        };
        let v = TokenVault::new(Some(Box::new(ring)), 10);
        assert_eq!(v.adopt_file(&path), 2);
        assert_eq!(
            file_ids(&path),
            Some(vec!["acct-a".into()]),
            "only the refused one is left on disk"
        );
        assert_eq!(v.unsaved(), "refused");
        assert_eq!(v.get("acct-a").unwrap().unwrap(), secrets("t-a"));
        // signing out the saved account leaves the file and the warning alone
        v.delete("acct-b").unwrap();
        assert_eq!(file_ids(&path), Some(vec!["acct-a".into()]));
        assert_eq!(v.unsaved(), "refused");
        // signing out the memory-only account removes the file
        v.delete("acct-a").unwrap();
        assert!(!path.exists());
        assert_eq!(v.unsaved(), "");
    }

    #[test]
    fn refused_sign_out_keeps_the_account_in_tokens_json() {
        let t = tempfile::tempdir().unwrap();
        let path = t.path().join("tokens.json");
        write_tokens(&path, &[("a", "t-a"), ("b", "t-b")]);
        let ring = Arc::new(MemoryRing::default());
        ring.lock(true);
        let v = TokenVault::new(Some(Box::new(Shared(ring.clone()))), 10);
        assert_eq!(v.adopt_file(&path), 2);
        assert_eq!(file_ids(&path), Some(vec!["a".into(), "b".into()]));
        assert_eq!(v.delete("a").unwrap_err().code, "keychain");
        assert_eq!(
            file_ids(&path),
            Some(vec!["a".into(), "b".into()]),
            "a sign-out that failed changes nothing"
        );
        ring.lock(false);
        v.delete("a").unwrap();
        assert_eq!(file_ids(&path), Some(vec!["b".into()]));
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
