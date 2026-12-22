//! Mojang metadata (services/mojang.py): the version manifest, version JSON, libraries, assets and natives.

use super::rules::{allowed, current_os, OsInfo};
use regex::Regex;
use serde_json::{json, Map, Value};
use std::path::{Path, PathBuf};
use std::sync::{Arc, LazyLock};
use vx_core::fsutil::{inside, read_json, write_bytes, write_json};
use vx_core::paths::Paths;
use vx_core::tasks::Task;
use vx_core::{VxError, VxResult};
use vx_net::downloader::{is_valid, Downloader, Item, RunOpts};
use vx_net::net::fetch_json;

pub const MANIFEST_URL: &str = "https://piston-meta.mojang.com/mc/game/version_manifest_v2.json";
pub const RESOURCES_URL: &str = "https://resources.download.minecraft.net";
pub const LIBRARIES_URL: &str = "https://libraries.minecraft.net";
pub const MANIFEST_TTL: u64 = 3600;
static VERSION_ID: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^[A-Za-z0-9][A-Za-z0-9._ +-]{0,63}\z").unwrap());
static SHA1: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^[0-9a-f]{40}\z").unwrap());
pub const MAX_NATIVE: u64 = 256 * 1024 * 1024;

pub fn bad_meta(version: &str, what: &str) -> VxError {
    VxError::error(format!(
        "The metadata for {version} is damaged or unsupported ({what})"
    ))
}

/// group:artifact:version[:classifier] to its repository path.
pub fn maven_path(name: &str) -> Result<String, String> {
    let p: Vec<&str> = name.split(':').collect();
    if p.len() < 3 {
        return Err(name.to_string());
    }
    let suffix = p.get(3).map(|c| format!("-{c}")).unwrap_or_default();
    Ok(format!(
        "{}/{}/{}/{}-{}{suffix}.jar",
        p[0].replace('.', "/"),
        p[1],
        p[2],
        p[1],
        p[2]
    ))
}

#[derive(Debug, Default, Clone)]
pub struct Libraries {
    pub items: Vec<Item>,
    pub classpath: Vec<PathBuf>,
    /// (jar, excluded prefixes)
    pub natives: Vec<(PathBuf, Vec<String>)>,
    /// made by a loader's installer, never downloaded
    pub local: Vec<PathBuf>,
}

fn st(v: &Value) -> String {
    vx_core::config::rules::py_str(v)
}

fn size(v: &Value) -> Option<u64> {
    v.as_u64()
}

fn sha(v: &Value) -> Option<String> {
    v.as_str().filter(|s| !s.is_empty()).map(String::from)
}

pub struct Mojang {
    pub paths: Paths,
    pub dl: Arc<Downloader>,
    pub os: OsInfo,
    pub versions_dir: PathBuf,
    pub libraries_dir: PathBuf,
    pub assets_dir: PathBuf,
    manifest_file: PathBuf,
    /// Python's MANIFEST_URL (tests point it at the fake server)
    pub manifest_url: String,
    pub resources_url: String,
}

impl Mojang {
    pub fn new(paths: Paths, dl: Arc<Downloader>, os: Option<OsInfo>) -> Self {
        let shared = paths.shared_dir();
        Self {
            versions_dir: shared.join("versions"),
            libraries_dir: shared.join("libraries"),
            assets_dir: shared.join("assets"),
            manifest_file: paths.cache_dir().join("version_manifest_v2.json"),
            paths,
            dl,
            os: os.unwrap_or_else(current_os),
            manifest_url: MANIFEST_URL.into(),
            resources_url: RESOURCES_URL.into(),
        }
    }

    /// (manifest, stale). A stale copy stands in when Mojang cannot be reached.
    pub fn manifest(&self, refresh: bool) -> VxResult<(Value, bool)> {
        let cached = read_json(&self.manifest_file).filter(|c| c["versions"].is_array());
        if let (Some(c), false) = (&cached, refresh) {
            let fresh = std::fs::metadata(&self.manifest_file)
                .and_then(|m| m.modified())
                .ok()
                .and_then(|m| m.elapsed().ok())
                .is_some_and(|a| a.as_secs() < MANIFEST_TTL);
            if fresh {
                return Ok((c.clone(), false));
            }
        }
        let got = fetch_json(&self.manifest_url, None).and_then(|(d, _)| {
            if d["versions"].is_array() {
                Ok(d)
            } else {
                Err(VxError::network("Mojang sent an unexpected version list"))
            }
        });
        match got {
            Ok(d) => {
                write_json(&self.manifest_file, &d, false)?;
                Ok((d, false))
            }
            Err(e) if e.is_network() && cached.is_some() => {
                tracing::warn!("Using cached version list");
                Ok((cached.unwrap(), true))
            }
            Err(e) => Err(e),
        }
    }

    pub fn list_versions(&self, refresh: bool) -> VxResult<Value> {
        let (data, stale) = self.manifest(refresh)?;
        let versions: Vec<Value> = data["versions"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|v| v.get("id").is_some() && v.get("url").is_some())
            .map(|v| json!({"id": v["id"], "type": v.get("type").cloned().unwrap_or(json!("release")), "released": v.get("releaseTime").cloned().unwrap_or(json!(""))}))
            .collect();
        let latest = data
            .get("latest")
            .filter(|l| vx_core::bridge::truthy(l))
            .cloned()
            .unwrap_or(json!({}));
        Ok(json!({"versions": versions, "latest": latest, "stale": stale}))
    }

    pub fn entry(&self, version: &str) -> VxResult<Value> {
        let (data, _) = self.manifest(false)?;
        data["versions"]
            .as_array()
            .unwrap()
            .iter()
            .find(|v| v["id"] == version)
            .cloned()
            .ok_or_else(|| {
                VxError::not_found(format!(
                    "Minecraft {version} is not in Mojang's version list"
                ))
            })
    }

    pub fn version_dir(&self, version: &str) -> VxResult<PathBuf> {
        if !VERSION_ID.is_match(version) {
            return Err(bad_meta(version, "invalid id"));
        }
        Ok(self.versions_dir.join(version))
    }

    pub fn meta(&self, version: &str) -> VxResult<Value> {
        let path = self.version_dir(version)?.join(format!("{version}.json"));
        let local = read_json(&path).filter(Value::is_object);
        let entry = match self.entry(version) {
            Ok(e) => e,
            Err(e) if (e.is_network() || e.code == "not_found") && local.is_some() => {
                return Ok(local.unwrap())
            }
            Err(e) => return Err(e),
        };
        if let Some(l) = &local {
            if is_valid(
                &Item {
                    dest: path.clone(),
                    sha1: sha(&entry["sha1"]),
                    ..Default::default()
                },
                true,
            ) {
                return Ok(l.clone());
            }
        }
        let (data, raw) = fetch_json(entry["url"].as_str().unwrap_or(""), entry["sha1"].as_str())?;
        if !data.is_object() || data.get("mainClass").is_none() {
            return Err(bad_meta(version, "no main class"));
        }
        write_bytes(&path, &raw)?; // byte for byte, so its hash keeps matching the manifest
        Ok(data)
    }

    pub fn client_jar(&self, version: &str) -> VxResult<PathBuf> {
        Ok(self.version_dir(version)?.join(format!("{version}.jar")))
    }

    pub fn client_item(&self, meta: &Value) -> VxResult<Item> {
        let version = meta.get("id").map(st).unwrap_or("?".into());
        let client = &meta["downloads"]["client"];
        let Some(url) = client.get("url").and_then(Value::as_str) else {
            return Err(bad_meta(&version, "no client download"));
        };
        Ok(Item {
            url: url.into(),
            dest: self.client_jar(&version)?,
            size: size(&client["size"]),
            sha1: sha(&client["sha1"]),
            ..Default::default()
        })
    }

    fn artifact(&self, spec: &Value) -> Result<Item, String> {
        let url = spec.get("url").and_then(Value::as_str).ok_or("'url'")?;
        let path = spec.get("path").and_then(Value::as_str).ok_or("'path'")?;
        Ok(Item {
            url: url.into(),
            dest: inside(&self.libraries_dir, path).map_err(|e| format!("\u{0}{}", e.message))?,
            size: size(&spec["size"]),
            sha1: sha(&spec["sha1"]),
            ..Default::default()
        })
    }

    pub fn libraries(&self, meta: &Value) -> VxResult<Libraries> {
        let mut out = Libraries::default();
        let version = meta.get("id").map(st).unwrap_or("?".into());
        for lib in meta["libraries"].as_array().into_iter().flatten() {
            if !lib.is_object()
                || !allowed(
                    lib.get("rules").unwrap_or(&Value::Null),
                    &self.os,
                    &Map::new(),
                )
            {
                continue;
            }
            match self.add_library(lib, &mut out) {
                Ok(()) => {}
                // a refused path is Python's ValidationError, which passes through unwrapped
                Err(e) if e.starts_with('\u{0}') => return Err(VxError::validation(&e[1..])),
                Err(e) => {
                    return Err(bad_meta(
                        &version,
                        &format!(
                            "library {}: {e}",
                            lib.get("name").map(st).unwrap_or("None".into())
                        ),
                    ))
                }
            }
        }
        let mut seen = std::collections::HashSet::new();
        out.classpath.retain(|p| seen.insert(p.clone()));
        Ok(out)
    }

    fn add_library(&self, lib: &Value, out: &mut Libraries) -> Result<(), String> {
        let downloads = lib
            .get("downloads")
            .filter(|d| vx_core::bridge::truthy(d))
            .cloned()
            .unwrap_or(json!({}));
        let native_key = lib
            .get("natives")
            .and_then(|n| n.get(&self.os.name))
            .and_then(Value::as_str)
            .map(String::from);
        let artifact = downloads.get("artifact").cloned().unwrap_or(Value::Null);
        if artifact.is_object() && artifact.get("url") == Some(&json!("")) {
            let dest = inside(
                &self.libraries_dir,
                artifact
                    .get("path")
                    .and_then(Value::as_str)
                    .ok_or("'path'")?,
            )
            .map_err(|e| format!("\u{0}{}", e.message))?;
            out.classpath.push(dest.clone());
            out.local.push(dest);
        } else if vx_core::bridge::truthy(&artifact) {
            let item = self.artifact(&artifact)?;
            out.classpath.push(item.dest.clone());
            out.items.push(item);
        } else if !vx_core::bridge::truthy(&downloads) && native_key.is_none() {
            let name = lib.get("name").and_then(Value::as_str).ok_or("'name'")?;
            let path = maven_path(name)?;
            let base = lib
                .get("url")
                .filter(|u| vx_core::bridge::truthy(u))
                .map(st)
                .unwrap_or(LIBRARIES_URL.into());
            let dest =
                inside(&self.libraries_dir, &path).map_err(|e| format!("\u{0}{}", e.message))?;
            out.items.push(Item {
                url: format!("{}/{path}", base.trim_end_matches('/')),
                dest: dest.clone(),
                size: size(&lib["size"]),
                sha1: sha(&lib["sha1"]),
                ..Default::default()
            });
            out.classpath.push(dest);
        }
        if let Some(key) = native_key {
            let bits = if self.os.arch == "x86" { "32" } else { "64" };
            let spec = downloads
                .get("classifiers")
                .and_then(|c| c.get(key.replace("${arch}", bits)))
                .ok_or("missing native classifier")?;
            let item = self.artifact(spec)?;
            let exclude: Vec<String> = lib["extract"]["exclude"]
                .as_array()
                .into_iter()
                .flatten()
                .map(st)
                .collect();
            out.natives.push((item.dest.clone(), exclude));
            out.items.push(item);
        }
        Ok(())
    }

    pub fn logging_item(&self, meta: &Value) -> VxResult<Option<(Item, String)>> {
        let client = &meta["logging"]["client"];
        let Some(f) = client.get("file").filter(|f| f.is_object()) else {
            return Ok(None);
        };
        let dest = inside(&self.assets_dir.join("log_configs"), &st(&f["id"]))?;
        Ok(Some((
            Item {
                url: st(&f["url"]),
                dest,
                size: size(&f["size"]),
                sha1: sha(&f["sha1"]),
                ..Default::default()
            },
            client.get("argument").map(st).unwrap_or_default(),
        )))
    }

    pub fn install_assets(
        &self,
        meta: &Value,
        game_dir: &Path,
        task: Option<&Task>,
        span: (f64, f64),
    ) -> VxResult<()> {
        let version = meta.get("id").map(st).unwrap_or("?".into());
        let spec = &meta["assetIndex"];
        if spec.get("url").is_none() || spec.get("id").is_none() {
            return Err(bad_meta(&version, "no asset index"));
        }
        let index_file = inside(
            &self.assets_dir.join("indexes"),
            &format!("{}.json", st(&spec["id"])),
        )?;
        let it = Item {
            url: st(&spec["url"]),
            dest: index_file.clone(),
            size: size(&spec["size"]),
            sha1: sha(&spec["sha1"]),
            ..Default::default()
        };
        self.dl.run_urgent(
            &[it],
            task,
            RunOpts {
                label: "Asset index",
                span: (span.0, span.0),
                thorough: true,
                owner: "",
            },
        )?;
        let index = read_json(&index_file);
        let Some(objects) = index
            .as_ref()
            .and_then(|i| i.get("objects"))
            .and_then(Value::as_object)
            .cloned()
        else {
            let _ = std::fs::remove_file(&index_file);
            return Err(bad_meta(&version, "asset index"));
        };
        let mut items = vec![];
        for entry in objects.values() {
            let digest = entry.get("hash").and_then(Value::as_str).unwrap_or("");
            if !SHA1.is_match(digest) {
                return Err(bad_meta(&version, "asset hash"));
            }
            let rel = format!("{}/{digest}", &digest[..2]);
            items.push(Item {
                url: format!("{}/{rel}", self.resources_url),
                dest: inside(&self.assets_dir.join("objects"), &rel)?,
                size: size(&entry["size"]),
                sha1: Some(digest.into()),
                ..Default::default()
            });
        }
        self.dl.run_urgent(
            &items,
            task,
            RunOpts {
                label: "Assets",
                span,
                ..Default::default()
            },
        )?;
        let idx = index.unwrap();
        let to_resources = vx_core::bridge::truthy(&idx["map_to_resources"]);
        if vx_core::bridge::truthy(&idx["virtual"]) || to_resources {
            self.copy_legacy(&objects, &st(&spec["id"]), game_dir, to_resources)?;
        }
        Ok(())
    }

    fn copy_legacy(
        &self,
        objects: &Map<String, Value>,
        index_id: &str,
        game_dir: &Path,
        to_resources: bool,
    ) -> VxResult<()> {
        let root = if to_resources {
            game_dir.join("resources")
        } else {
            self.virtual_dir(index_id)?
        };
        for (name, entry) in objects {
            let digest = st(&entry["hash"]);
            let target = inside(&root, name)?;
            if target.exists() {
                continue;
            }
            std::fs::create_dir_all(target.parent().unwrap())?;
            std::fs::copy(
                self.assets_dir
                    .join("objects")
                    .join(&digest[..2])
                    .join(&digest),
                &target,
            )?;
        }
        Ok(())
    }

    pub fn virtual_dir(&self, index_id: &str) -> VxResult<PathBuf> {
        inside(&self.assets_dir.join("virtual"), index_id)
    }

    pub fn natives_dir(&self, version: &str) -> VxResult<PathBuf> {
        Ok(self.version_dir(version)?.join("natives"))
    }

    pub fn extract_natives(
        &self,
        version: &str,
        natives: &[(PathBuf, Vec<String>)],
    ) -> VxResult<PathBuf> {
        let root = self.natives_dir(version)?;
        let fail = |e: String| VxError::fs(format!("Could not unpack native libraries: {e}"));
        for sub in ["java", "jna", "lwjgl", "netty"] {
            std::fs::create_dir_all(root.join(sub)).map_err(|e| fail(e.to_string()))?;
        }
        for (jar, exclude) in natives {
            let mut z = vx_core::security::open_zip(jar).map_err(|e| fail(e.message))?;
            for i in 0..z.archive.len() {
                let (name, is_dir, fsize) = {
                    let f = z.archive.by_index_raw(i).map_err(|e| fail(e.to_string()))?;
                    let name = f.name().map_err(|e| fail(e.to_string()))?.into_owned();
                    (name, f.is_dir(), f.size())
                };
                if is_dir || exclude.iter().any(|e| name.starts_with(e.as_str())) {
                    continue;
                }
                let target = inside(&root, &name)?;
                if std::fs::metadata(&target).is_ok_and(|m| m.len() == fsize) {
                    continue;
                }
                let entry = vx_core::security::ZipEntry {
                    index: i,
                    name: name.clone(),
                    raw_name: name.clone(),
                    size: fsize,
                };
                vx_core::security::extract_member(&mut z, &entry, &target, MAX_NATIVE)?;
                std::fs::copy(&target, root.join("java").join(target.file_name().unwrap()))
                    .map_err(|e| fail(e.to_string()))?;
            }
        }
        Ok(root)
    }

    /// Everything a version needs. Uses 0..0.8 of the task's progress. Returns (libraries, log item, log argument).
    pub fn install(
        &self,
        meta: &Value,
        game_dir: &Path,
        task: Option<&Task>,
        thorough: bool,
    ) -> VxResult<(Libraries, Option<Item>, String)> {
        self.install_in(meta, game_dir, task, thorough, (0.0, 0.8))
    }

    /// As `install`, with its 0..0.8 progress mapped into `span`, so a loader launch can give the files the part of the
    /// bar after its own steps (the progress never goes backwards).
    pub fn install_in(
        &self,
        meta: &Value,
        game_dir: &Path,
        task: Option<&Task>,
        thorough: bool,
        span: (f64, f64),
    ) -> VxResult<(Libraries, Option<Item>, String)> {
        let at = |x: f64| span.0 + (span.1 - span.0) * x / 0.8;
        let libs = self.libraries(meta)?;
        let log_spec = self.logging_item(meta)?;
        let mut items = vec![self.client_item(meta)?];
        items.extend(libs.items.iter().cloned());
        let (log_item, log_arg) = match log_spec {
            Some((i, a)) => {
                items.push(i.clone());
                (Some(i), a)
            }
            None => (None, String::new()),
        };
        self.dl.run_urgent(
            &items,
            task,
            RunOpts {
                label: "Game files",
                span: (at(0.0), at(0.3)),
                thorough,
                owner: "",
            },
        )?;
        let missing: Vec<String> = libs
            .local
            .iter()
            .filter(|p| !p.is_file())
            .take(3)
            .map(|p| {
                p.file_name()
                    .unwrap_or_default()
                    .to_string_lossy()
                    .into_owned()
            })
            .collect();
        if !missing.is_empty() {
            return Err(VxError::error(format!(
                "The loader is missing files it created at install ({}). Switch the loader again on the instance page to reinstall it.",
                missing.join(", ")
            )));
        }
        self.install_assets(meta, game_dir, task, (at(0.3), at(0.8)))?;
        self.extract_natives(&meta.get("id").map(st).unwrap_or_default(), &libs.natives)?;
        Ok((libs, log_item, log_arg))
    }
}
