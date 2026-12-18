//! Horizon's registry (horizon-rust/horizon-mods): reading index.json and installing from it (horizon_registry.py).
//!
//! The index is untrusted data from an allowed host: every field is validated on use, a download must have the exact
//! URL shape the docs allow, and a file is placed only after its size, SHA-256, signature (required when the project
//! has a key) and its own manifest all match the entry.

use crate::bundle::{bad, extract_override, members, read_file, Info, ID, PACK};
use crate::minisign::{check, read_key};
use crate::store::ModStore;
use crate::Span;
use regex::Regex;
use serde_json::{json, Value};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, LazyLock, Mutex};
use std::time::{Duration, Instant};
use vx_core::fsutil::write_bytes;
use vx_core::{VxError, VxResult};
use vx_net::downloader::{Downloader, Item};

pub const INDEX_URL: &str = "https://horizon-rust.github.io/horizon-mods/index.json";
pub const PROJECT_URL: &str = "https://github.com/horizon-rust/horizon-mods";
pub const TTL: Duration = Duration::from_secs(600);
pub const MAX_INDEX: usize = 16 * 1024 * 1024;
pub const MAX_DOWNLOAD: u64 = 64 * 1024 * 1024;
pub const KIND_EXT: &[(&str, &str)] = &[
    ("mod", ".hmod"),
    ("native-mod", ".hnmod"),
    ("modpack", ".hpack"),
    ("shader", ".hshader"),
    ("shaderpack", ".zip"),
    ("resourcepack", ".zip"),
    ("datapack", ".zip"),
];
const ASSET: &str = r"[A-Za-z0-9._+-]+";
static URLS: LazyLock<[Regex; 2]> = LazyLock::new(|| {
    [
        Regex::new(&format!(
            r"^https://github\.com/horizon-rust/horizon-mods/releases/download/{ASSET}/{ASSET}$"
        ))
        .unwrap(),
        Regex::new(&format!(
            r"^https://github\.com/{ASSET}/{ASSET}/releases/download/{ASSET}/{ASSET}$"
        ))
        .unwrap(),
    ]
});
static FILE_NAME: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^[A-Za-z0-9][A-Za-z0-9._+-]{0,127}$").unwrap());
static SHA256: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^[0-9a-f]{64}$").unwrap());
static NATIVE_API: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^native-1/([0-9a-f]{40})/([0-9a-f]{40})$").unwrap());

pub fn ext_of(kind: &Value) -> Option<&'static str> {
    let k = kind.as_str()?;
    KIND_EXT.iter().find(|(n, _)| *n == k).map(|(_, e)| *e)
}

/// Whether `name` has an allowed archive extension for `kind` (modern `native-mod`s use `.hmod` as well as `.hnmod`).
pub fn ext_matches(kind: &Value, name: &str) -> bool {
    match kind.as_str() {
        Some("native-mod") => name.ends_with(".hnmod") || name.ends_with(".hmod"),
        Some("shader") => name.ends_with(".hshader") || name.ends_with(".zip"),
        _ => ext_of(kind).is_some_and(|e| name.ends_with(e)),
    }
}

pub fn permission(kind: &str) -> &'static str {
    match kind {
        "native-mod" => {
            "Compiled into the game. It runs with your account's full access to this computer."
        }
        "mod" => "May add blocks, items, mob effects and entity types to your worlds.",
        "modpack" => "Installs the registry mods it lists into this instance.",
        "shader" | "shaderpack" => {
            "Changes how the game draws. Shader packs run on your graphics card."
        }
        "datapack" => "Adds recipes, loot tables, advancements and world rules.",
        _ => "Changes textures and sounds. Resource packs hold only data.",
    }
}

/// `value[:limit]` for text, "" for anything else.
pub fn text(value: &Value, limit: usize) -> String {
    value
        .as_str()
        .map(|s| crate::cut(s, limit))
        .unwrap_or_default()
}

type UrlHook = Box<dyn Fn(&str, &Path) -> String + Send + Sync>;
type FetchHook = Box<dyn Fn(&Value, &Value) -> VxResult<PathBuf> + Send + Sync>;

/// How long a failed refresh is remembered, so offline callers do not each wait out the timeouts again.
pub const FAILURE_TTL: Duration = Duration::from_secs(60);

struct Cached {
    index: Option<Value>,
    read_at: Option<Instant>,
    /// the last failed download and when it failed
    failed: Option<(Instant, VxError)>,
}

type IndexFetch = Box<dyn Fn() -> VxResult<Vec<u8>> + Send + Sync>;

pub struct Registry {
    pub cache: PathBuf,
    pub work: PathBuf,
    pub dl: Arc<Downloader>,
    pub url: Mutex<String>,
    state: Mutex<Cached>,
    /// tests hand the index over directly (Python replaces `index` on the instance)
    #[doc(hidden)]
    pub index_override: Mutex<Option<Value>>,
    /// tests serve downloads from local files; every check after it is the real one
    #[doc(hidden)]
    pub fetch_hook: Mutex<Option<FetchHook>>,
    /// tests serve the checked URL from a fake server (Python wraps `dl.run`): (url, destination) -> the URL fetched
    #[doc(hidden)]
    pub url_hook: Mutex<Option<UrlHook>>,
    /// tests replace the index download (no network): the bytes fetched, or the failure
    #[doc(hidden)]
    pub index_fetch: Mutex<Option<IndexFetch>>,
}

/// Registry data prepared once for an installed-mod view. Values are cloned once per
/// project, then all per-row lookups use borrowed map entries.
pub struct RegistryView {
    projects: HashMap<String, Value>,
    files: HashMap<(String, String), (String, Value)>,
    revoked: HashMap<(String, String), String>,
}

// Display-only: launch/build paths use the uncached Registry::signature_status.
type SignatureCache = Mutex<HashMap<(PathBuf, u64, u128, String, String), &'static str>>;
static SIGNATURE_CACHE: LazyLock<SignatureCache> = LazyLock::new(|| Mutex::new(HashMap::new()));

impl RegistryView {
    pub fn new(registry: &Registry) -> Self {
        let index = registry
            .index(false)
            .unwrap_or_else(|_| json!({"projects": [], "revoked": []}));
        let mut projects = HashMap::new();
        let mut files = HashMap::new();
        for project in index["projects"].as_array().into_iter().flatten() {
            let Some(id) = project["id"].as_str().filter(|id| ID.is_match(id)) else {
                continue;
            };
            projects.insert(id.to_owned(), project.clone());
            for version in Registry::versions(project) {
                if let Some(sha) = version["file"]["sha256"].as_str() {
                    files.insert((id.to_owned(), sha.to_owned()), (id.to_owned(), version));
                }
            }
        }
        let mut revoked = HashMap::new();
        for entry in index["revoked"]
            .as_array()
            .into_iter()
            .flatten()
            .filter(|v| v.is_object())
        {
            let Some(id) = entry["id"].as_str() else {
                continue;
            };
            let reason = if vx_core::bridge::truthy(&entry["reason"]) {
                crate::pystr(&entry["reason"])
            } else {
                "It was taken down.".into()
            };
            if vx_core::bridge::truthy(&entry["sha256"]) {
                let Some(sha) = entry["sha256"].as_str() else {
                    continue;
                };
                revoked.insert((id.to_owned(), sha.to_owned()), crate::cut(&reason, 300));
            } else {
                revoked.insert((id.to_owned(), String::new()), crate::cut(&reason, 300));
            }
        }
        Self {
            projects,
            files,
            revoked,
        }
    }

    pub fn project(&self, id: &str) -> Option<&Value> {
        self.projects.get(id)
    }
    pub fn file(&self, id: &str, sha: &str) -> Option<(&Value, &Value)> {
        let (project_id, version) = self.files.get(&(id.to_owned(), sha.to_owned()))?;
        Some((self.projects.get(project_id)?, version))
    }
    pub fn revoked(&self, id: &str, sha: &str) -> Option<&str> {
        self.revoked
            .get(&(id.to_owned(), sha.to_owned()))
            .or_else(|| self.revoked.get(&(id.to_owned(), String::new())))
            .map(String::as_str)
    }
    pub fn signature_status(&self, mod_id: &str, sha256: &str, path: &Path) -> &'static str {
        let Some((project, version)) = self.file(mod_id, sha256) else {
            return "unsigned";
        };
        if vx_core::bridge::truthy(&project["key"]) {
            let Ok(metadata) = std::fs::metadata(path) else {
                return "unsigned";
            };
            let modified = metadata
                .modified()
                .ok()
                .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
                .map_or(0, |d| d.as_nanos());
            let cache_key = (
                std::fs::canonicalize(path).unwrap_or_else(|_| path.to_path_buf()),
                metadata.len(),
                modified,
                project["key"].to_string(),
                version["file"]["signature"].to_string(),
            );
            if let Some(result) = SIGNATURE_CACHE
                .lock()
                .unwrap_or_else(|e| e.into_inner())
                .get(&cache_key)
            {
                return result;
            }
            let ok = read_key(&project["key"]).and_then(|k| {
                std::fs::read(path)
                    .map_err(|e| crate::fs_err(&e, path))
                    .and_then(|d| check(&d, &version["file"]["signature"], &k))
            });
            let result = if ok.is_ok() { "minisign" } else { "unsigned" };
            let mut cache = SIGNATURE_CACHE.lock().unwrap_or_else(|e| e.into_inner());
            if cache.len() >= 512 {
                cache.clear();
            }
            cache.insert(cache_key, result);
            result
        } else {
            "registry"
        }
    }
}

fn parse(raw: &[u8]) -> VxResult<Value> {
    let unreadable = || VxError::network("Horizon's registry sent a file VortexMC cannot read");
    let data: Value = serde_json::from_slice(raw).map_err(|_| unreadable())?;
    if !data.is_object() || !data["projects"].is_array() {
        return Err(unreadable());
    }
    match data["schema"].as_i64() {
        Some(s) if s <= 1 && !data["schema"].is_boolean() => Ok(data),
        _ => Err(VxError::error(
            "Horizon's registry uses a newer format. Update VortexMC.",
        )),
    }
}

impl Registry {
    pub fn new(folder: &Path, dl: Arc<Downloader>) -> Self {
        Self {
            cache: folder.join("index.json"),
            work: folder.join("downloads"),
            dl,
            url: Mutex::new(INDEX_URL.into()),
            state: Mutex::new(Cached {
                index: None,
                read_at: None,
                failed: None,
            }),
            index_override: Mutex::new(None),
            fetch_hook: Mutex::new(None),
            url_hook: Mutex::new(None),
            index_fetch: Mutex::new(None),
        }
    }

    /// The network part: no lock is held while this runs.
    fn download(&self) -> VxResult<(Value, Vec<u8>)> {
        let raw = match self.index_fetch.lock().unwrap().as_ref() {
            Some(f) => f()?,
            None => {
                let url = self.url.lock().unwrap().clone();
                vx_net::net::fetch_bytes(&url, 2, MAX_INDEX)?
            }
        };
        let data = parse(&raw)?;
        Ok((data, raw))
    }

    /// At most every ten minutes from the network; the last copy when offline or when `refresh` is off.
    /// A failed refresh is remembered for `FAILURE_TTL`: within that minute no new download is tried.
    pub fn index(&self, refresh: bool) -> VxResult<Value> {
        if let Some(v) = self.index_override.lock().unwrap().clone() {
            return Ok(v);
        }
        // Decide under the lock, then fetch with the lock released.
        let mut attempted = false;
        let fetched: Option<VxResult<(Value, Vec<u8>)>> = if refresh {
            let st = self.state.lock().unwrap();
            let now = Instant::now();
            if let Some(i) = &st.index {
                if st.read_at.is_some_and(|t| now.duration_since(t) < TTL) {
                    return Ok(i.clone());
                }
            }
            match &st.failed {
                Some((t, e)) if now.duration_since(*t) < FAILURE_TTL => Some(Err(e.clone())),
                _ => {
                    attempted = true;
                    None
                }
            }
        } else {
            None
        };
        let fetched = match fetched {
            Some(cached) => Some(cached),
            None if attempted => Some(self.download()),
            None => None,
        };
        match fetched {
            Some(Ok((data, raw))) => {
                {
                    let mut st = self.state.lock().unwrap();
                    st.index = Some(data.clone());
                    st.read_at = Some(Instant::now());
                    st.failed = None;
                }
                write_bytes(&self.cache, &raw)?;
                return Ok(data);
            }
            Some(Err(e)) if e.is_network() || e.code == "fs" => {
                if attempted {
                    self.state.lock().unwrap().failed = Some((Instant::now(), e.clone()));
                }
                let has_index = self.state.lock().unwrap().index.is_some();
                if !has_index && !self.cache.is_file() {
                    return Err(e);
                }
                tracing::info!("Using the saved registry index: {}", e.message);
            }
            Some(Err(e)) => {
                if attempted {
                    self.state.lock().unwrap().failed = Some((Instant::now(), e.clone()));
                }
                return Err(e);
            }
            None => {}
        }
        // Still no copy in memory: read the saved file (outside the lock, like the download).
        if self.state.lock().unwrap().index.is_none() && self.cache.is_file() {
            match std::fs::read(&self.cache)
                .map_err(|e| crate::fs_err(&e, &self.cache))
                .and_then(|r| parse(&r))
            {
                Ok(d) => {
                    let mut st = self.state.lock().unwrap();
                    if st.index.is_none() {
                        st.index = Some(d);
                        st.read_at = if refresh { Some(Instant::now()) } else { None };
                    }
                }
                Err(e) => tracing::warn!("The saved registry index is damaged: {}", e.message),
            }
        }
        let st = self.state.lock().unwrap();
        Ok(st
            .index
            .clone()
            .unwrap_or_else(|| json!({"schema": 1, "projects": [], "revoked": []})))
    }

    pub fn projects(&self, refresh: bool) -> VxResult<Vec<Value>> {
        Ok(self.index(refresh)?["projects"]
            .as_array()
            .into_iter()
            .flatten()
            .filter(|p| p["id"].as_str().is_some_and(|i| ID.is_match(i)))
            .cloned()
            .collect())
    }

    pub fn project(&self, project_id: &str) -> VxResult<Value> {
        self.projects(true)?
            .into_iter()
            .find(|p| p["id"] == project_id)
            .ok_or_else(|| VxError::not_found("Horizon's registry does not list that project"))
    }

    pub fn revoked(&self, mod_id: &str, sha256: &str, refresh: bool) -> Option<String> {
        let index = self.index(refresh).ok()?;
        for r in index["revoked"]
            .as_array()
            .into_iter()
            .flatten()
            .filter(|r| r.is_object())
        {
            let sha = &r["sha256"];
            if r["id"] == mod_id && (!vx_core::bridge::truthy(sha) || *sha == sha256) {
                let reason = if vx_core::bridge::truthy(&r["reason"]) {
                    crate::pystr(&r["reason"])
                } else {
                    "It was taken down.".into()
                };
                return Some(crate::cut(&reason, 300));
            }
        }
        None
    }

    pub fn versions(project: &Value) -> Vec<Value> {
        project["versions"]
            .as_array()
            .into_iter()
            .flatten()
            .filter(|v| v["file"].is_object())
            .cloned()
            .collect()
    }

    /// The registry entry of exactly these bytes, from the saved index (no network).
    pub fn find_file(&self, mod_id: &str, sha256: &str) -> Option<(Value, Value)> {
        for p in self.projects(false).ok()? {
            if p["id"] == mod_id {
                for v in Self::versions(&p) {
                    if v["file"]["sha256"] == sha256 {
                        return Some((p, v));
                    }
                }
            }
        }
        None
    }

    /// minisign | registry | unsigned, from the file and the index, never from a note in the instance.
    pub fn signature_status(&self, mod_id: &str, sha256: &str, path: &Path) -> &'static str {
        let Some((project, version)) = self.find_file(mod_id, sha256) else {
            return "unsigned";
        };
        if vx_core::bridge::truthy(&project["key"]) {
            let ok = read_key(&project["key"]).and_then(|k| {
                std::fs::read(path)
                    .map_err(|e| crate::fs_err(&e, path))
                    .and_then(|d| check(&d, &version["file"]["signature"], &k))
            });
            return if ok.is_ok() { "minisign" } else { "unsigned" };
        }
        "registry"
    }

    pub fn search(&self, query: &str, kind: &str, game: &str) -> VxResult<Vec<Value>> {
        let words: Vec<String> = query
            .to_lowercase()
            .split_whitespace()
            .map(String::from)
            .collect();
        let mut hits = Vec::new();
        for p in self.projects(true)? {
            if ext_of(&p["kind"]).is_none() || (!kind.is_empty() && p["kind"] != kind) {
                continue;
            }
            let mut t = ["id", "name", "summary"]
                .iter()
                .map(|k| {
                    if vx_core::bridge::truthy(&p[*k]) {
                        crate::pystr(&p[*k])
                    } else {
                        String::new()
                    }
                })
                .collect::<Vec<_>>()
                .join(" ")
                .to_lowercase();
            t.push(' ');
            t.push_str(
                &p["authors"]
                    .as_array()
                    .map(|a| a.iter().map(crate::pystr).collect::<Vec<_>>().join(" "))
                    .unwrap_or_default(),
            );
            let Some(version) = self.newest(&p, game) else {
                continue;
            };
            if !words.iter().all(|w| t.contains(w.as_str())) {
                continue;
            }
            hits.push(self.hit(&p, &version));
        }
        hits.sort_by(|a, b| {
            (
                -a["downloads"].as_i64().unwrap_or(0),
                crate::pystr(&a["title"]).to_lowercase(),
            )
                .cmp(&(
                    -b["downloads"].as_i64().unwrap_or(0),
                    crate::pystr(&b["title"]).to_lowercase(),
                ))
        });
        hits.truncate(60);
        Ok(hits)
    }

    pub fn newest(&self, project: &Value, game: &str) -> Option<Value> {
        let id = crate::pystr(&project["id"]);
        Self::versions(project).into_iter().find(|v| {
            (game.is_empty() || v.get("game").is_none_or(Value::is_null) || v["game"] == game)
                && self
                    .revoked(&id, &crate::pystr(&v["file"]["sha256"]), false)
                    .is_none()
        })
    }

    pub fn hit(&self, p: &Value, v: &Value) -> Value {
        let authors: Vec<String> = p["authors"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|a| a.as_str().map(String::from))
            .collect();
        let api = NATIVE_API
            .captures(&if vx_core::bridge::truthy(&v["api"]) {
                crate::pystr(&v["api"])
            } else {
                String::new()
            })
            .map(|c| crate::cut(&c[1], 7))
            .unwrap_or_default();
        let source = text(&p["source"], 300);
        let downloads = match &p["downloads"] {
            Value::Number(n) if n.is_i64() || n.is_u64() => p["downloads"].clone(),
            Value::Bool(b) => json!(*b as i64),
            _ => json!(0),
        };
        let kind = crate::pystr(&p["kind"]);
        let title = match text(&p["name"], 120) {
            t if t.is_empty() => crate::pystr(&p["id"]),
            t => t,
        };
        json!({
            "id": p["id"], "kind": p["kind"], "source": "horizon", "title": title, "summary": text(&p["summary"], 200),
            "author": crate::cut(&authors.join(", "), 80), "version": text(&v["version"], 64), "license": text(&p["license"], 60),
            "downloads": downloads, "signed": vx_core::bridge::truthy(&p["key"]), "permission": permission(&kind), "commit": api,
            "official": authors == ["Horizon"] && source.starts_with("https://github.com/horizon-rust/"),
            "page": if source.starts_with("https://") { source.clone() } else { PROJECT_URL.to_string() },
        })
    }

    // --- installing ---
    pub fn fetch(
        &self,
        project: &Value,
        version: &Value,
        task: &Span,
        span: (f64, f64),
    ) -> VxResult<PathBuf> {
        if let Some(h) = self.fetch_hook.lock().unwrap().as_ref() {
            return h(project, version);
        }
        let info = &version["file"];
        let (name, url, sha256) = (
            info["name"].as_str(),
            info["url"].as_str(),
            info["sha256"].as_str(),
        );
        let size = info["size"].as_u64().filter(|_| !info["size"].is_boolean());
        let Some(name) = name.filter(|n| FILE_NAME.is_match(n) && ext_matches(&project["kind"], n))
        else {
            return Err(VxError::validation(
                "The registry lists a file with an unsafe name, so it was not downloaded",
            ));
        };
        let Some(url) = url
            .filter(|u| URLS.iter().any(|r| r.is_match(u)) && u.rsplit('/').next() == Some(name))
        else {
            return Err(VxError::validation(
                "The registry lists a download address VortexMC does not accept",
            ));
        };
        let (Some(sha256), Some(size)) = (
            sha256.filter(|s| SHA256.is_match(s)),
            size.filter(|s| *s > 0 && *s <= MAX_DOWNLOAD),
        ) else {
            return Err(VxError::validation(
                "The registry lists no valid checksum or size for this file",
            ));
        };
        if let Some(reason) = self.revoked(&crate::pystr(&project["id"]), sha256, false) {
            return Err(VxError::validation(format!(
                "This file was taken down: {reason}"
            )));
        }
        let path = self.work.join(&sha256[..16]).join(name);
        let label = match text(&project["name"], 80) {
            l if l.is_empty() => name.to_string(),
            l => l,
        };
        let fetched = match self.url_hook.lock().unwrap().as_ref() {
            Some(f) => f(url, &path),
            None => url.to_string(),
        };
        let item = Item {
            size: Some(size),
            sha256: Some(sha256.into()),
            ..Item::new(fetched, &path)
        };
        self.dl.run(
            &[item],
            Some(task.task),
            task.run_opts(&label, span.0, span.1, true),
        )?;
        Ok(path)
    }

    /// Size, SHA-256 and, when the project has a key, its signature.
    pub fn verify_download(&self, path: &Path, project: &Value, version: &Value) -> VxResult<()> {
        let spec = &version["file"];
        let size = std::fs::metadata(path)
            .map_err(|e| crate::fs_err(&e, path))?
            .len();
        let sha =
            vx_core::security::hash_file(path, "sha256").map_err(|e| crate::fs_err(&e, path))?;
        if spec["size"].as_u64() != Some(size) || spec["sha256"] != sha.as_str() {
            return Err(crate::minisign::bad(
                "The download does not match the registry's checksum",
            ));
        }
        if vx_core::bridge::truthy(&project["key"]) {
            let data = std::fs::read(path).map_err(|e| crate::fs_err(&e, path))?;
            check(&data, &spec["signature"], &read_key(&project["key"])?)?;
        }
        Ok(())
    }

    /// check_file's list from mod-index.md, on the bytes that are about to be installed.
    pub fn verify(&self, path: &Path, project: &Value, version: &Value) -> VxResult<Info> {
        self.verify_download(path, project, version)?;
        let info = read_file(path)?;
        if project["id"] != info.id.as_str() || version["version"] != info.version.as_str() {
            return Err(bad(
                "The file says it is a different mod than the registry lists",
            ));
        }
        let expected_kind = match project["kind"].as_str() {
            Some("native-mod") => Some("native"),
            Some("mod") => Some("content"),
            Some("modpack") => Some("pack"),
            Some("shader") if path.extension().is_some_and(|e| e == "hshader") => Some("shader"),
            _ => None,
        };
        if expected_kind.is_some_and(|kind| info.kind != kind) {
            return Err(bad(
                "The file is a different kind of mod than the registry lists",
            ));
        }
        if let Some(n) = &info.native {
            let game_ok = version.get("game").is_none_or(Value::is_null)
                || version["game"] == n.game.as_str();
            if version["api"] != format!("native-1/{}/{}", n.horizon, n.mixins).as_str() || !game_ok
            {
                return Err(bad("The file pins other commits than the registry lists"));
            }
        } else if vx_core::bridge::truthy(&version["api"]) && info.kind == "content" {
            let mine = &info.manifest["api"];
            if !mine.is_null() && *mine != version["api"] {
                return Err(bad("The file's API differs from what the registry lists"));
            }
        }
        Ok(info)
    }

    pub fn install(
        &self,
        store: &ModStore,
        project_id: &str,
        task: &Span,
        game: &str,
    ) -> VxResult<Info> {
        let project = self.project(project_id)?;
        let version = self.newest(&project, game);
        let Some(version) = version.filter(|_| ext_of(&project["kind"]).is_some()) else {
            return Err(VxError::error(
                "This project has no version VortexMC can install",
            ));
        };
        let path = self.fetch(&project, &version, task, (0.0, 0.8))?;
        let info = self.verify(&path, &project, &version)?;
        if info.kind == "pack" {
            self.install_pack(store, &path, &info, task)?;
        }
        store.add(
            &path,
            &json!({"source": "registry", "project": project_id, "version": info.version}),
            "",
        )
    }

    /// A pack's mods each come from the index, checked like any registry file; a taken-down mod stops all of it.
    /// Overrides are copied on the first install only, so the player's changes survive updates.
    pub fn install_pack(
        &self,
        store: &ModStore,
        path: &Path,
        info: &Info,
        task: &Span,
    ) -> VxResult<()> {
        let wanted = info.manifest["mods"]
            .as_array()
            .cloned()
            .unwrap_or_default();
        let mut chosen = Vec::new();
        for m in &wanted {
            // all checked before anything is installed
            let (id, ver, sha) = (
                crate::pystr(&m["id"]),
                crate::pystr(&m["version"]),
                crate::pystr(&m["sha256"]),
            );
            let project = self.project(&id)?;
            let version = Self::versions(&project)
                .into_iter()
                .find(|v| v["version"] == ver.as_str() && v["file"]["sha256"] == sha.as_str());
            let Some(version) = version else {
                return Err(VxError::validation(format!(
                    "The pack needs {id} {ver}, which the registry no longer lists"
                )));
            };
            if let Some(reason) = self.revoked(&id, &sha, false) {
                return Err(VxError::validation(format!(
                    "The pack needs {id}, which was taken down: {reason}"
                )));
            }
            chosen.push((m.clone(), project, version));
        }
        let fresh = !store
            .rows()
            .iter()
            .any(|r| r["kind"] == "pack" && r["id"] == info.id.as_str());
        let n_all = chosen.len().max(1) as f64;
        for (n, (m, project, version)) in chosen.iter().enumerate() {
            task.update(
                Some(0.8 + 0.15 * n as f64 / n_all),
                Some(&format!("Installing {}", crate::pystr(&m["id"]))),
            );
            let mod_path = self.fetch(project, version, &task.sub(0.8, 0.8), (0.0, 1.0))?;
            let got = store.add_from_pack(
                &mod_path,
                &self.verify(&mod_path, project, version)?,
                m.get("on").is_none_or(|o| *o != false),
            )?;
            tracing::info!("Pack {} installed {got}", info.id);
        }
        if fresh {
            for (name, _) in members(path)? {
                if name.starts_with("overrides/") && name != PACK {
                    extract_override(path, &name, &store.game_dir)?;
                }
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn ext_matches_accepts_modern_native_hmod_and_zip_packs() {
        assert!(ext_matches(
            &json!("native-mod"),
            "appleskin_hzn-0.2.1.hmod"
        ));
        assert!(ext_matches(&json!("native-mod"), "legacy.hnmod"));
        assert!(ext_matches(&json!("mod"), "jade.hmod"));
        assert!(ext_matches(&json!("shader"), "bliss.hshader"));
        assert!(ext_matches(&json!("shaderpack"), "pack.zip"));
        assert!(ext_matches(&json!("datapack"), "pack.zip"));
        assert!(!ext_matches(&json!("native-mod"), "bad.exe"));
        assert!(!ext_matches(&json!("mod"), "bad.zip"));
    }

    #[test]
    fn failed_refresh_is_not_retried_for_a_minute() {
        use std::sync::atomic::{AtomicUsize, Ordering};
        let dir = tempfile::tempdir().unwrap();
        let dl = Arc::new(Downloader::new(Arc::new(|| 1), None, None));
        let reg = Registry::new(dir.path(), dl);
        let calls = Arc::new(AtomicUsize::new(0));
        let counter = calls.clone();
        *reg.index_fetch.lock().unwrap() = Some(Box::new(move || {
            counter.fetch_add(1, Ordering::SeqCst);
            Err(VxError::network("offline"))
        }));

        // The first refresh tries the network and fails; repeats within a minute do not.
        assert!(reg.index(true).is_err());
        assert!(reg.index(true).is_err());
        assert_eq!(calls.load(Ordering::SeqCst), 1);

        // After the minute has passed, the network is asked again and a good answer is stored.
        let past = Instant::now()
            .checked_sub(FAILURE_TTL + Duration::from_secs(1))
            .unwrap();
        reg.state.lock().unwrap().failed.as_mut().unwrap().0 = past;
        let good = br#"{"schema":1,"projects":[],"revoked":[]}"#.to_vec();
        *reg.index_fetch.lock().unwrap() = Some(Box::new(move || Ok(good.clone())));
        assert!(reg.index(true).is_ok());
        assert!(reg.state.lock().unwrap().failed.is_none());
    }
}
