//! The servers folder: one folder per server, holding server.json, server.properties, eula.txt and server.jar.
//! Everything that changes a server's files on disk after it is created goes through this type.

use crate::eula;
use crate::lifecycle;
use crate::manifest::{self, ServerManifest};
use crate::props;
use crate::validate;
use serde_json::{json, Map, Value};
use std::path::{Path, PathBuf};
use vx_content::trash::Trash;
use vx_core::fsutil::{read_json, write_bytes, write_json};
use vx_core::{VxError, VxResult};

pub const PROPERTIES: &str = "server.properties";
pub const JAR: &str = "server.jar";

/// A change to a hosted server. None means "leave it alone".
#[derive(Debug, Default, Clone, PartialEq)]
pub struct Settings {
    pub port: Option<u16>,
    pub ram_mb: Option<u32>,
    pub offline: Option<bool>,
    pub motd: Option<String>,
    pub max_players: Option<u32>,
}

const KNOWN: [&str; 5] = ["port", "ram_mb", "offline", "motd", "max_players"];

impl Settings {
    /// Reads the JSON the bridge sends. Unknown keys are refused, so a typo cannot pass silently.
    pub fn from_map(m: &Map<String, Value>) -> VxResult<Self> {
        if let Some(k) = m.keys().find(|k| !KNOWN.contains(&k.as_str())) {
            return Err(VxError::validation(format!("Unknown server setting: {k}")));
        }
        let int = |key: &str| -> VxResult<Option<i64>> {
            match m.get(key) {
                None | Some(Value::Null) => Ok(None),
                Some(v) => v
                    .as_i64()
                    .map(Some)
                    .ok_or_else(|| VxError::validation(format!("{key} must be a whole number"))),
            }
        };
        let motd = match m.get("motd") {
            None | Some(Value::Null) => None,
            Some(Value::String(s)) => Some(validate::motd(s)?),
            Some(_) => return Err(VxError::validation("motd must be text")),
        };
        Ok(Self {
            port: int("port")?.map(validate::port).transpose()?,
            ram_mb: int("ram_mb")?.map(validate::ram_mb).transpose()?,
            offline: match m.get("offline") {
                None | Some(Value::Null) => None,
                Some(v) => Some(
                    v.as_bool()
                        .ok_or_else(|| VxError::validation("offline must be true or false"))?,
                ),
            },
            motd,
            max_players: int("max_players")?.map(validate::max_players).transpose()?,
        })
    }
}

#[derive(Debug, Clone)]
pub struct ServerStore {
    root: PathBuf,
}

impl ServerStore {
    pub fn new(root: impl Into<PathBuf>) -> Self {
        Self { root: root.into() }
    }

    pub fn root(&self) -> &Path {
        &self.root
    }

    /// The folder of a server, after its id has been checked.
    pub fn dir(&self, id: &str) -> VxResult<PathBuf> {
        Ok(self.root.join(validate::id(id)?))
    }

    /// Every server whose manifest reads, by name. A folder with a damaged manifest is skipped (and logged).
    pub fn list(&self) -> Vec<ServerManifest> {
        let Ok(entries) = std::fs::read_dir(&self.root) else {
            return vec![];
        };
        let mut out: Vec<ServerManifest> = entries
            .flatten()
            .filter(|e| e.path().is_dir())
            .filter_map(|e| {
                let id = e.file_name().to_string_lossy().into_owned();
                validate::id(&id).ok()?;
                let v = read_json(&e.path().join(manifest::FILE));
                match v.map(|v| ServerManifest::from_json(&id, &v)) {
                    Some(Ok(m)) => Some(m),
                    _ => {
                        tracing::warn!(
                            "Skipping server folder {id}: its server.json is missing or damaged"
                        );
                        None
                    }
                }
            })
            .collect();
        out.sort_by_key(|m| m.name.to_lowercase());
        out
    }

    pub fn get(&self, id: &str) -> VxResult<ServerManifest> {
        let dir = self.dir(id)?;
        let v = read_json(&dir.join(manifest::FILE))
            .ok_or_else(|| VxError::not_found("That server does not exist"))?;
        ServerManifest::from_json(id, &v)
    }

    /// A new folder id for a server name. A name already in use is refused (no silent numbering).
    pub fn next_id(&self, name: &str) -> VxResult<String> {
        let id = validate::slug(name);
        if id.is_empty() {
            return Err(VxError::validation(
                "That server name needs a letter or a digit",
            ));
        }
        validate::id(&id)?;
        if self.root.join(&id).exists() {
            return Err(VxError::validation(format!(
                "A server called {name} already exists"
            )));
        }
        Ok(id)
    }

    /// Creates the server's folder now, atomically (`create_dir`, not `create_dir_all`): a folder that
    /// already exists is refused. So two creates of one name cannot share a folder, and the create task
    /// that later removes its folder on failure only removes its own.
    pub fn reserve_dir(&self, id: &str, name: &str) -> VxResult<()> {
        std::fs::create_dir_all(&self.root).map_err(|e| {
            VxError::fs(format!(
                "Cannot create the servers folder: {}",
                vx_core::fsutil::os_error(&e, &self.root)
            ))
        })?;
        let dir = self.dir(id)?;
        match std::fs::create_dir(&dir) {
            Ok(()) => Ok(()),
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => Err(VxError::validation(
                format!("A server called {name} already exists"),
            )),
            Err(e) => Err(VxError::fs(format!(
                "Cannot create the server folder: {}",
                vx_core::fsutil::os_error(&e, &dir)
            ))),
        }
    }

    pub fn save(&self, m: &ServerManifest) -> VxResult<()> {
        write_json(&self.dir(&m.id)?.join(manifest::FILE), &m.to_json(), false)
    }

    /// Whether the server's eula.txt already accepts the EULA (UI-HSS-20).
    pub fn eula_accepted(&self, id: &str) -> bool {
        self.dir(id)
            .ok()
            .and_then(|d| std::fs::read_to_string(d.join(eula::FILE)).ok())
            .is_some_and(|text| eula::is_accepted(&text))
    }

    /// Writes eula.txt with eula=true, for a person who has accepted the Minecraft EULA in the launcher.
    pub fn accept_eula(&self, id: &str) -> VxResult<()> {
        self.get(id)?;
        let path = self.dir(id)?.join(eula::FILE);
        write_bytes(&path, eula::text(true).as_bytes())
    }

    /// Deletes a server. A running server is refused. By default the folder moves to the trash (the trash
    /// view JSON comes back); `permanent` removes it for good and returns `true`.
    pub fn delete(&self, id: &str, permanent: bool, trash: &Trash) -> VxResult<Value> {
        let dir = self.dir(id)?;
        let m = self.get(id)?;
        if lifecycle::is_running(id) {
            return Err(VxError::error("Stop the server before deleting it"));
        }
        if !permanent {
            return trash.put("server", &dir, &m.name, "", None);
        }
        std::fs::remove_dir_all(&dir).map_err(|e| {
            VxError::fs(format!(
                "Could not remove the server folder: {}",
                vx_core::fsutil::os_error(&e, &dir)
            ))
        })?;
        Ok(json!(true))
    }

    /// Applies `s` to the manifest and to server.properties, keeping every other line of the properties file.
    /// A running server is refused: its properties are read at start.
    pub fn update(&self, id: &str, s: &Settings) -> VxResult<ServerManifest> {
        let mut m = self.get(id)?;
        if lifecycle::is_running(id) {
            return Err(VxError::error(
                "Stop the server before changing its settings",
            ));
        }
        let dir = self.dir(id)?;
        if let Some(p) = s.port {
            m.port = p;
        }
        if let Some(r) = s.ram_mb {
            m.ram_mb = r;
        }
        if let Some(o) = s.offline {
            m.offline = o;
        }
        let mut updates: Vec<(&str, String)> = Vec::new();
        if let Some(p) = s.port {
            updates.push(("server-port", p.to_string()));
        }
        if let Some(o) = s.offline {
            updates.push(("online-mode", (!o).to_string()));
        }
        if let Some(motd) = &s.motd {
            updates.push(("motd", props::escape(motd)));
        }
        if let Some(n) = s.max_players {
            updates.push(("max-players", n.to_string()));
        }
        if !updates.is_empty() {
            let path = dir.join(PROPERTIES);
            let existing = std::fs::read_to_string(&path).unwrap_or_default();
            write_bytes(&path, props::merge(&existing, &updates).as_bytes())?;
        }
        self.save(&m)?;
        Ok(m)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::kind::ServerKind;

    fn sample(id: &str) -> ServerManifest {
        ServerManifest {
            id: id.into(),
            name: "Sample".into(),
            kind: ServerKind::Vanilla,
            mc_version: "1.21.4".into(),
            build: String::new(),
            port: 25565,
            ram_mb: 2048,
            offline: true,
            created: 1.0,
            java_major: 21,
        }
    }

    #[test]
    fn accept_eula_writes_eula_true() {
        let d = tempfile::tempdir().unwrap();
        let store = ServerStore::new(d.path());
        store.save(&sample("sample")).unwrap();
        store.accept_eula("sample").unwrap();
        let text = std::fs::read_to_string(d.path().join("sample").join(eula::FILE)).unwrap();
        assert!(eula::is_accepted(&text));
    }

    #[test]
    fn accept_eula_refuses_an_unknown_server() {
        let d = tempfile::tempdir().unwrap();
        let store = ServerStore::new(d.path());
        assert_eq!(store.accept_eula("missing").unwrap_err().code, "not_found");
        assert!(store.accept_eula("../escape").is_err());
        assert!(!d.path().join("missing").exists());
    }
}
