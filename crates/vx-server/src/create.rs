//! Creating a server: resolve the jar, download and hash-check it, pick the Java, write the files, then the manifest.
//! Any failure removes the folder, so a half-made server never shows up in the list.

use crate::eula;
use crate::java;
use crate::kind::ServerKind;
use crate::manifest::ServerManifest;
use crate::props;
use crate::sources::{self, vanilla};
use crate::store::{ServerStore, JAR, PROPERTIES};
use crate::validate;
use serde_json::Value;
use std::path::Path;
use vx_core::fsutil::write_bytes;
use vx_core::tasks::Task;
use vx_core::{VxError, VxResult};
use vx_game::launch::java::JavaManager;
use vx_net::downloader::{Downloader, Item, RunOpts};

#[derive(Debug, Clone, PartialEq)]
pub struct CreateRequest {
    pub name: String,
    pub kind: ServerKind,
    pub mc_version: String,
    /// A pinned Paper build, Purpur build or Fabric loader; None takes the latest stable one.
    pub build: Option<String>,
    pub port: u16,
    pub ram_mb: u32,
    pub offline: bool,
    /// Writes eula.txt with eula=true. Without it the first start asks the person.
    pub accept_eula: bool,
}

/// server.properties for a new server: the port, and online-mode off for an offline server.
pub fn creation_updates(port: u16, offline: bool) -> Vec<(&'static str, String)> {
    vec![
        ("server-port", port.to_string()),
        ("online-mode", (!offline).to_string()),
    ]
}

/// Checks the request, reserves the new server folder and returns its id. Run before the task starts, so bad
/// input fails at once. The folder is created here, atomically, so the task owns it and removes only its own.
pub fn prepare(store: &ServerStore, req: &CreateRequest) -> VxResult<String> {
    validate::name(&req.name)?;
    validate::mc_version(&req.mc_version)?;
    if let Some(b) = &req.build {
        sources::token("build", b)?;
    }
    let id = store.next_id(&req.name)?;
    store.reserve_dir(&id, &req.name)?;
    Ok(id)
}

/// Runs the create task, in the folder `prepare` reserved. Returns the manifest as JSON.
pub fn run(
    store: &ServerStore,
    downloader: &Downloader,
    java: &JavaManager,
    req: &CreateRequest,
    id: &str,
    task: &Task,
) -> VxResult<Value> {
    let dir = store.dir(id)?;
    match build(store, downloader, java, req, id, &dir, task) {
        Ok(m) => Ok(m.to_json()),
        Err(e) => {
            let _ = std::fs::remove_dir_all(&dir);
            Err(e)
        }
    }
}

fn build(
    store: &ServerStore,
    downloader: &Downloader,
    java: &JavaManager,
    req: &CreateRequest,
    id: &str,
    dir: &Path,
    task: &Task,
) -> VxResult<ServerManifest> {
    task.update(
        Some(0.02),
        Some("Looking up the server jar"),
        Some("resolve"),
    );
    task.check_cancelled()?;
    // Vanilla needs this JSON for its jar. The others only use it for the Java major, so a failure there is not fatal.
    let meta = match vanilla::fetch_version_json(&req.mc_version) {
        Ok(m) => m,
        Err(e) if req.kind == ServerKind::Vanilla => return Err(e),
        Err(e) => {
            tracing::warn!(
                "No version JSON for {}, using the Java table: {e}",
                req.mc_version
            );
            Value::Null
        }
    };
    let r = sources::resolve(req.kind, &req.mc_version, req.build.as_deref(), &meta)?;
    task.check_cancelled()?;

    task.update(
        Some(0.1),
        Some(&format!("Downloading {}", req.kind.label())),
        Some("download"),
    );
    let jar = dir.join(JAR);
    let item = Item {
        url: r.url.clone(),
        dest: jar.clone(),
        size: r.size,
        sha1: r.sha1.clone(),
        sha256: r.sha256.clone(),
        sha512: None,
        md5: None,
        mirrors: Vec::new(),
    };
    downloader.run(
        &[item],
        Some(task),
        RunOpts {
            label: "Downloading server",
            span: (0.1, 0.6),
            thorough: true,
            owner: "",
        },
    )?;
    if let Some(want) = &r.md5 {
        let bytes = std::fs::read(&jar)
            .map_err(|e| VxError::fs(format!("Cannot read the server jar: {e}")))?;
        if md5_hex(&bytes) != want.to_ascii_lowercase() {
            let _ = std::fs::remove_file(&jar);
            return Err(VxError::network(format!(
                "The {} jar did not match its checksum",
                req.kind.label()
            )));
        }
    }
    task.check_cancelled()?;

    task.update(Some(0.6), Some("Checking Java"), Some("java"));
    let java_major = java::ensure(java, &req.mc_version, &meta, task)?;

    task.update(Some(0.95), Some("Writing the server files"), Some("files"));
    write_bytes(
        &dir.join(PROPERTIES),
        props::merge("", &creation_updates(req.port, req.offline)).as_bytes(),
    )?;
    if req.accept_eula {
        write_bytes(&dir.join(eula::FILE), eula::text(true).as_bytes())?;
    }
    let m = ServerManifest {
        id: id.to_string(),
        name: req.name.trim().to_string(),
        kind: req.kind,
        mc_version: req.mc_version.clone(),
        build: r.build,
        port: req.port,
        ram_mb: req.ram_mb,
        offline: req.offline,
        created: vx_core::now(),
        java_major,
    };
    store.save(&m)?;
    task.update(Some(1.0), Some("Server ready"), Some("done"));
    Ok(m)
}

/// MD5 as lower-case hex (Purpur publishes this one).
pub fn md5_hex(bytes: &[u8]) -> String {
    use md5::{Digest, Md5};
    hex::encode(Md5::digest(bytes))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn md5_matches_the_known_digest() {
        assert_eq!(md5_hex(b""), "d41d8cd98f00b204e9800998ecf8427e");
        assert_eq!(md5_hex(b"abc"), "900150983cd24fb0d6963f7d28e17f72");
    }

    #[test]
    fn a_new_server_starts_with_its_port_and_online_mode() {
        assert_eq!(
            props::merge("", &creation_updates(25565, true)),
            "server-port=25565\nonline-mode=false\n"
        );
        assert_eq!(
            props::merge("", &creation_updates(25570, false)),
            "server-port=25570\nonline-mode=true\n"
        );
    }
}
