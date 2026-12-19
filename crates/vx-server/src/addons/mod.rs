//! Mods (Fabric) and plugins (Paper, Purpur) for a hosted server. Search, versions and file downloads reuse the
//! Modrinth client of vx-content; what is installed is listed in addons.json in the server folder. Install runs as a
//! task (see install.rs); search, versions, list, toggle and remove are direct calls.

pub mod bridge;
mod files;
mod install;
pub mod record;
pub mod spec;

use crate::lifecycle;
use crate::manifest::ServerManifest;
use crate::store::ServerStore;
use serde_json::{json, Map, Value};
use std::path::PathBuf;
use std::sync::Arc;
use vx_content::content::modrinth::{self, Modrinth};
use vx_content::content::source::Source;
use vx_content::content::types::check_ref;
use vx_core::bridge::require_str;
use vx_core::fsutil::os_error;
use vx_core::{VxError, VxResult};
use vx_net::downloader::Downloader;

pub use spec::{spec_for, AddonSpec};

/// Says whether a download link may be fetched (the Modrinth CDN in the app, anything the tests allow).
pub type HostCheck = Box<dyn Fn(&str) -> bool + Send + Sync>;
/// Says whether a server is running. The app uses the lifecycle's process table; tests set their own.
pub type RunningCheck = Box<dyn Fn(&str) -> bool + Send + Sync>;

/// The add-on service. Cheap to share: the bridge keeps one in an Arc.
pub struct Addons {
    pub store: ServerStore,
    pub downloader: Arc<Downloader>,
    pub modrinth: Modrinth,
    pub host_ok: HostCheck,
    pub running: RunningCheck,
}

/// One server as the add-on code sees it.
pub struct Target {
    pub manifest: ServerManifest,
    pub spec: AddonSpec,
    /// The server folder: where addons.json lives.
    pub dir: PathBuf,
    /// The folder the jars go in: mods or plugins.
    pub folder: PathBuf,
}

const SEARCH_LIMIT: i64 = 20;

fn loaders(spec: &AddonSpec) -> Vec<String> {
    spec.loaders.iter().map(|s| s.to_string()).collect()
}

impl Addons {
    pub fn new(
        store: ServerStore,
        downloader: Arc<Downloader>,
        modrinth: Modrinth,
        host_ok: HostCheck,
    ) -> Self {
        Self {
            store,
            downloader,
            modrinth,
            host_ok,
            running: Box::new(|id: &str| lifecycle::is_running(id)),
        }
    }

    /// The server, its kind's spec and folders. Vanilla servers are refused here.
    pub fn target(&self, id: &str) -> VxResult<Target> {
        let manifest = self.store.get(id)?;
        let spec = spec_for(manifest.kind)?;
        let dir = self.store.dir(id)?;
        let folder = dir.join(spec.folder);
        Ok(Target {
            manifest,
            spec,
            dir,
            folder,
        })
    }

    /// Install, remove and toggle change files the running server has open, so they wait for a stop.
    pub fn check_stopped(&self, id: &str) -> VxResult<()> {
        if (self.running)(id) {
            return Err(VxError::error(
                "Stop the server before changing its mods or plugins",
            ));
        }
        Ok(())
    }

    /// Modrinth's project record: title and server_side.
    pub fn project(&self, project_id: &str) -> VxResult<Value> {
        let path = format!("project/{}", check_ref(&json!(project_id), "project id")?);
        let (data, _) = self
            .modrinth
            .http
            .get(&path, None, modrinth::VERSIONS_TTL)?;
        if !data.is_object() {
            return Err(VxError::network("Modrinth sent an invalid project"));
        }
        Ok(data)
    }

    /// Modrinth search for the server's kind and Minecraft version. Fabric hides projects that do not run on a server.
    pub fn search(&self, id: &str, query: &str, offset: i64) -> VxResult<Value> {
        let t = self.target(id)?;
        let facets_text = modrinth::build_facets(
            t.spec.project_type,
            &t.manifest.mc_version,
            &loaders(&t.spec),
            "",
        );
        let mut facets: Value = serde_json::from_str(&facets_text)
            .map_err(|_| VxError::error("Could not build the search"))?;
        if t.spec.require_server_side {
            if let Some(groups) = facets.as_array_mut() {
                groups.push(json!(["server_side!=unsupported"]));
            }
        }
        let mut params = Map::new();
        params.insert("query".into(), json!(query));
        params.insert("facets".into(), json!(facets.to_string()));
        params.insert("index".into(), json!("relevance"));
        params.insert("offset".into(), json!(offset));
        params.insert("limit".into(), json!(SEARCH_LIMIT));
        let (data, stale) =
            self.modrinth
                .http
                .get("search", Some(&params), modrinth::SEARCH_TTL)?;
        let Some(raw) = data["hits"].as_array() else {
            return Err(VxError::network("Modrinth sent invalid search results"));
        };
        let hits: Vec<Value> = raw
            .iter()
            .filter(|h| h.is_object() && h["project_id"].is_string())
            .map(|h| modrinth::hit(h, t.spec.project_type))
            .collect();
        Ok(json!({
            "hits": hits,
            "total": data["total_hits"].as_i64().unwrap_or(0),
            "offset": offset,
            "stale": stale,
        }))
    }

    /// The project's versions that fit the server's Minecraft version and loader, newest first as Modrinth sends them.
    pub fn versions(&self, id: &str, project_id: &str) -> VxResult<Vec<Value>> {
        let t = self.target(id)?;
        let pid = check_ref(&json!(project_id), "project id")?;
        self.modrinth
            .versions(&pid, &t.manifest.mc_version, &loaders(&t.spec))
    }

    /// The tracked and the manual add-ons of a server.
    pub fn list(&self, id: &str) -> VxResult<Vec<Value>> {
        let t = self.target(id)?;
        let records = record::load(&t.dir)?;
        Ok(files::list(&t.folder, &records))
    }

    /// Deletes the add-on's jar (enabled or disabled) and its record. Works for manual jars too.
    pub fn remove(&self, id: &str, file_name: &str) -> VxResult<()> {
        let t = self.target(id)?;
        self.check_stopped(id)?;
        let name = files::canonical(file_name)?;
        let enabled = t.folder.join(&name);
        let mut records = record::load(&t.dir)?;
        let tracked = records.iter().any(|r| r.file_name == name);
        if !enabled.is_file() && !files::off_path(&enabled).is_file() {
            // a tracked jar deleted by hand is shown as missing; its record must still be removable (BE-SRV-03)
            if tracked {
                records.retain(|r| r.file_name != name);
                return record::save(&t.dir, &records);
            }
            return Err(VxError::not_found("No add-on file has that name"));
        }
        files::remove_both(&enabled)?;
        records.retain(|r| r.file_name != name);
        record::save(&t.dir, &records)
    }

    /// Turns an add-on on or off by renaming it to or from ".disabled".
    pub fn toggle(&self, id: &str, file_name: &str, enabled: bool) -> VxResult<Value> {
        let t = self.target(id)?;
        self.check_stopped(id)?;
        let name = files::canonical(file_name)?;
        files::set_enabled(&t.folder, &name, enabled)?;
        Ok(json!({"file_name": name, "enabled": enabled}))
    }

    /// Creates the folder if needed. Used before a download lands in it.
    pub(crate) fn ensure_folder(&self, t: &Target) -> VxResult<()> {
        std::fs::create_dir_all(&t.folder).map_err(|e| {
            VxError::fs(format!(
                "Cannot create the add-on folder: {}",
                os_error(&e, &t.folder)
            ))
        })
    }
}

/// An optional text argument: null or "" is None.
pub fn optional(v: &Value, name: &str, max_len: usize) -> VxResult<Option<String>> {
    if v.is_null() || v.as_str() == Some("") {
        return Ok(None);
    }
    require_str(v, name, max_len, false).map(Some)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn optional_treats_null_and_empty_as_none() {
        assert_eq!(optional(&Value::Null, "version_id", 64).unwrap(), None);
        assert_eq!(optional(&json!(""), "version_id", 64).unwrap(), None);
        assert_eq!(
            optional(&json!("abc"), "version_id", 64)
                .unwrap()
                .as_deref(),
            Some("abc")
        );
        assert!(optional(&json!(3), "version_id", 64).is_err());
    }
}
