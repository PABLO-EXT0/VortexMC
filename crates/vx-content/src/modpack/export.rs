//! modpack_export.py: exporting an instance as a modpack, Modrinth `.mrpack` or a CurseForge zip, written to
//! VortexMC's exports folder. Only content that can be re-downloaded is listed by reference: for .mrpack, mods that
//! Modrinth still knows by their exact file hash; for CurseForge, files installed from CurseForge. Anything else is
//! left out unless the player chooses to bundle it, because its author may not allow redistribution. Config folders are
//! bundled as overrides; save files, logs, screenshots, options and launcher data never are.

use super::formats::mr_loader_key;
use super::resolve::Lookups;
use crate::content::store::{on_disk, ContentStore};
use serde_json::{json, Map, Value};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use vx_core::paths::Paths;
use vx_core::pyjson::dumps_indent2;
use vx_core::security::hash_file;
use vx_core::tasks::Task;
use vx_core::{VxError, VxResult};
use vx_game::instances::Instances;

const FORMATS: [&str; 2] = ["mrpack", "curseforge"];
const CONFIG_ROOTS: [&str; 4] = ["config", "defaultconfigs", "kubejs", "scripts"];
const CONTENT_DIRS: [(&str, &str); 3] = [
    ("mods", ".jar"),
    ("resourcepacks", ".zip"),
    ("shaderpacks", ".zip"),
];
const SECRET_HINTS: [&str; 10] = [
    "token",
    "secret",
    "password",
    "apikey",
    "api_key",
    "credential",
    "private",
    ".key",
    ".pem",
    ".p12",
];
const SECRET_HINTS_MORE: [&str; 2] = [".pfx", ".log"];
const MAX_CONFIG_FILE: u64 = 25 * 1024 * 1024;
const MAX_CONFIG_FILES: usize = 5000;
const SHOWN: usize = 50;

fn slug(text: &str) -> String {
    let mut out = String::new();
    let mut dash = false;
    for c in text.to_lowercase().chars() {
        if c.is_ascii_lowercase() || c.is_ascii_digit() {
            if dash && !out.is_empty() {
                out.push('-')
            }
            dash = false;
            out.push(c);
        } else {
            dash = true;
        }
    }
    let s: String = out.chars().take(40).collect();
    let s = s.trim_matches('-').to_string();
    if s.is_empty() {
        "modpack".into()
    } else {
        s
    }
}

pub struct Opts {
    pub format: String,
    pub name: String,
    pub version: String,
    pub summary: String,
    pub author: String,
    pub include_other: bool,
    pub include_configs: bool,
}

pub fn clean(opts: &Value) -> VxResult<Opts> {
    let fmt = opts.get("format").cloned().unwrap_or(json!("mrpack"));
    let fmt = fmt
        .as_str()
        .filter(|f| FORMATS.contains(f))
        .ok_or_else(|| VxError::validation("Choose .mrpack or CurseForge zip"))?
        .to_string();
    let text = |key: &str, default: &str, n: usize| -> String {
        let v = opts
            .get(key)
            .and_then(Value::as_str)
            .unwrap_or(default)
            .trim()
            .chars()
            .take(n)
            .collect::<String>();
        if v.is_empty() {
            default.to_string()
        } else {
            v
        }
    };
    Ok(Opts {
        name: text("name", "My modpack", 64),
        version: text("version", "1.0.0", 32),
        summary: if fmt == "mrpack" {
            text("summary", "", 300)
        } else {
            String::new()
        },
        author: text("author", "", 64),
        include_other: opts.get("include_other") == Some(&json!(true)),
        include_configs: opts.get("include_configs") != Some(&json!(false)),
        format: fmt,
    })
}

struct Item {
    path: String,
    title: String,
    entry: Value,
    file: PathBuf,
    sha1: String,
    blocked: bool,
    why: String,
}

struct Collected {
    instance: Value,
    game: PathBuf,
    listed: Vec<Item>,
    other: Vec<Item>,
    disabled: u64,
    known: std::collections::HashMap<String, Value>,
    configs: Vec<PathBuf>,
}

fn bundled<'a>(c: &'a Collected, o: &Opts) -> Vec<&'a Item> {
    if o.include_other {
        c.other.iter().filter(|i| !i.blocked).collect()
    } else {
        vec![]
    }
}

fn left_out<'a>(c: &'a Collected, o: &Opts) -> Vec<&'a Item> {
    c.other
        .iter()
        .filter(|i| i.blocked || !o.include_other)
        .collect()
}

pub struct Exporter {
    pub paths: Arc<Paths>,
    pub instances: Arc<Instances>,
    pub store: Arc<ContentStore>,
    pub look: Arc<dyn Lookups>,
    pub is_active: Arc<dyn Fn(&str) -> bool + Send + Sync>,
}

impl Exporter {
    fn collect(&self, instance_id: &str, opts: &Opts) -> VxResult<Collected> {
        let instance = self.instances.get(instance_id)?;
        if instance["type"] == "horizon" {
            return Err(VxError::validation(
                "Horizon instances cannot be exported as Modrinth or CurseForge modpacks.",
            ));
        }
        let game = self.instances.game_dir(instance_id)?;
        let tracked = self.store.read(instance_id)?;
        let (mut listed, mut other, mut disabled) = (Vec::<Item>::new(), Vec::<Item>::new(), 0u64);
        let mut seen = std::collections::HashSet::new();
        let mut keys: Vec<&String> = tracked.keys().collect();
        keys.sort();
        for path in keys {
            let e = &tracked[path];
            let state = on_disk(&game, path)?;
            if state.is_none()
                || !matches!(e["kind"].as_str(), Some("mod" | "resourcepack" | "shader"))
            {
                continue;
            }
            seen.insert(path.clone());
            if state == Some("disabled") {
                disabled += 1;
                continue;
            }
            let file = game.join(path);
            let s = |k: &str| e.get(k).map(crate::pystr).unwrap_or_default();
            let ok_ref = if opts.format == "mrpack" {
                e["source"] == "modrinth"
                    && !s("project_id").is_empty()
                    && s("project_id") != "None"
                    && !s("version_id").is_empty()
                    && s("version_id") != "None"
            } else {
                e["source"] == "curseforge"
                    && !s("project_id").is_empty()
                    && s("project_id").chars().all(|c| c.is_ascii_digit())
                    && !s("version_id").is_empty()
                    && s("version_id").chars().all(|c| c.is_ascii_digit())
            };
            let title = e["title"]
                .as_str()
                .filter(|t| !t.is_empty())
                .map(String::from)
                .unwrap_or_else(|| {
                    file.file_name()
                        .map(|n| n.to_string_lossy().into_owned())
                        .unwrap_or_default()
                });
            (if ok_ref { &mut listed } else { &mut other }).push(Item {
                path: path.clone(),
                title,
                entry: e.clone(),
                file,
                sha1: String::new(),
                blocked: false,
                why: String::new(),
            });
        }
        for (folder, ext) in CONTENT_DIRS {
            // files dropped in by hand
            let mut names: Vec<PathBuf> = std::fs::read_dir(game.join(folder))
                .map(|rd| rd.flatten().map(|e| e.path()).collect())
                .unwrap_or_default();
            names.sort();
            for f in names {
                let name = f
                    .file_name()
                    .map(|n| n.to_string_lossy().into_owned())
                    .unwrap_or_default();
                let rel = format!("{folder}/{name}");
                if f.is_file() && name.to_lowercase().ends_with(ext) && !seen.contains(&rel) {
                    other.push(Item {
                        path: rel,
                        title: name,
                        entry: json!({}),
                        file: f,
                        sha1: String::new(),
                        blocked: false,
                        why: String::new(),
                    });
                }
            }
        }
        for item in &mut other {
            // CurseForge's terms: its files travel by reference, never inside someone else's archive
            if item.entry["source"] == "curseforge" {
                item.blocked = true;
                item.why = "From CurseForge, whose files can only be shared by reference.".into();
            }
        }
        let mut known = std::collections::HashMap::new();
        if opts.format == "mrpack" && !listed.is_empty() {
            // Modrinth must know the exact file, or it cannot be listed
            for i in &mut listed {
                i.sha1 = hash_file(&i.file, "sha1").map_err(|e| VxError::fs(e.to_string()))?;
            }
            let mut sums: Vec<String> = listed
                .iter()
                .map(|i| i.sha1.clone())
                .collect::<std::collections::BTreeSet<_>>()
                .into_iter()
                .collect();
            sums.sort();
            known = self.look.files_by_hashes(&sums)?;
            let (keep, drop): (Vec<Item>, Vec<Item>) = listed
                .into_iter()
                .partition(|i| known.contains_key(&i.sha1));
            listed = keep;
            for mut i in drop {
                i.why = "Modrinth does not know this exact file (it was changed or came from elsewhere).".into();
                other.push(i);
            }
        }
        let configs = if opts.include_configs {
            configs(&game)?
        } else {
            vec![]
        };
        Ok(Collected {
            instance,
            game,
            listed,
            other,
            disabled,
            known,
            configs,
        })
    }

    pub fn file_name(opts: &Opts) -> String {
        format!(
            "{}-{}{}",
            slug(&opts.name),
            slug(&opts.version),
            if opts.format == "mrpack" {
                ".mrpack"
            } else {
                ".zip"
            }
        )
    }

    pub fn preview(&self, instance_id: &str, options: &Value) -> VxResult<Value> {
        let opts = clean(options)?;
        let c = self.collect(instance_id, &opts)?;
        let left = left_out(&c, &opts);
        let bytes: u64 = c
            .configs
            .iter()
            .filter_map(|f| std::fs::metadata(f).ok())
            .map(|m| m.len())
            .sum();
        Ok(
            json!({"format": opts.format, "file_name": Self::file_name(&opts), "listed": c.listed.len(), "bundled": bundled(&c, &opts).len(), "disabled": c.disabled,
            "left_out": left.iter().take(SHOWN).map(|o| json!({"title": o.title, "reason": if o.why.is_empty() { "Not listed on this site, so it is not shared by reference." } else { &o.why }})).collect::<Vec<_>>(),
            "left_out_count": left.len(), "config_files": c.configs.len(), "config_bytes": bytes}),
        )
    }

    pub fn write(&self, instance_id: &str, options: &Value, task: &Task) -> VxResult<Value> {
        if (self.is_active)(instance_id) {
            return Err(VxError::validation("Stop the game first"));
        }
        let opts = clean(options)?;
        task.update(Some(0.05), Some("Collecting what to export"), None);
        let c = self.collect(instance_id, &opts)?;
        let loader = c.instance["loader"].as_str().unwrap_or("");
        let loader_version = c.instance["loader_version"].as_str().unwrap_or("");
        let mc = c.instance["mc_version"].as_str().unwrap_or("");
        let bundled = bundled(&c, &opts);
        let dest_dir = self.paths.exports_dir();
        std::fs::create_dir_all(&dest_dir)
            .map_err(|e| VxError::fs(format!("Could not write the export: {e}")))?;
        let mut final_path = dest_dir.join(Self::file_name(&opts));
        let mut n = 1;
        while final_path.exists() {
            n += 1;
            let stem = final_path
                .file_stem()
                .map(|s| s.to_string_lossy().into_owned())
                .unwrap_or_default();
            let base = stem
                .rsplit_once("-copy")
                .map(|(a, _)| a.to_string())
                .unwrap_or(stem);
            let ext = final_path
                .extension()
                .map(|e| format!(".{}", e.to_string_lossy()))
                .unwrap_or_default();
            final_path = dest_dir.join(format!("{base}-copy{n}{ext}"));
        }
        let tmp = PathBuf::from(format!("{}.part", final_path.display()));
        let r = self.write_zip(&tmp, &opts, &c, loader, loader_version, mc, &bundled, task);
        let r = r.and_then(|_| {
            vx_core::fsutil::replace_file(&tmp, &final_path)
                .map_err(|e| VxError::fs(format!("Could not write the export: {e}")))
        });
        let _ = std::fs::remove_file(&tmp);
        r?;
        let left = left_out(&c, &opts).len();
        let name = final_path
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_default();
        task.update(
            Some(1.0),
            Some(&format!(
                "Exported {name}{}",
                if left > 0 {
                    format!(" ({left} files left out)")
                } else {
                    String::new()
                }
            )),
            None,
        );
        Ok(
            json!({"file": name, "listed": c.listed.len(), "bundled": bundled.len(), "left_out": left}),
        )
    }

    #[allow(clippy::too_many_arguments)]
    fn write_zip(
        &self,
        tmp: &Path,
        opts: &Opts,
        c: &Collected,
        loader: &str,
        loader_version: &str,
        mc: &str,
        bundled: &[&Item],
        task: &Task,
    ) -> VxResult<()> {
        let fs =
            |e: &dyn std::fmt::Display| VxError::fs(format!("Could not write the export: {e}"));
        let file = std::fs::File::create(tmp).map_err(|e| fs(&e))?;
        let mut zf = zip::ZipWriter::new(file);
        let o = zip::write::SimpleFileOptions::default()
            .compression_method(zip::CompressionMethod::Deflated)
            .large_file(false);
        if opts.format == "mrpack" {
            let mut deps = Map::new();
            deps.insert("minecraft".into(), json!(mc));
            if let (Some(key), false) = (mr_loader_key(loader), loader_version.is_empty()) {
                deps.insert(key.into(), json!(loader_version));
            }
            let mut files = vec![];
            for item in &c.listed {
                let k = &c.known[&item.sha1];
                let sha512 = match k["sha512"].as_str().filter(|s| !s.is_empty()) {
                    Some(s) => s.to_string(),
                    None => hash_file(&item.file, "sha512").map_err(|e| fs(&e))?,
                };
                let size = std::fs::metadata(&item.file).map_err(|e| fs(&e))?.len();
                files.push(json!({"path": item.path, "hashes": {"sha1": item.sha1, "sha512": sha512}, "downloads": [k["url"]], "fileSize": size}));
            }
            let index = json!({"formatVersion": 1, "game": "minecraft", "versionId": opts.version, "name": opts.name, "summary": opts.summary, "files": files, "dependencies": deps});
            zf.start_file("modrinth.index.json", o)
                .map_err(|e| fs(&e))?;
            zf.write_all(dumps_indent2(&index).as_bytes())
                .map_err(|e| fs(&e))?;
        } else {
            let mods: Vec<Value> = c.listed.iter().map(|i| json!({"projectID": i.entry["project_id"].as_str().unwrap_or("0").parse::<i64>().unwrap_or(0),
                "fileID": i.entry["version_id"].as_str().unwrap_or("0").parse::<i64>().unwrap_or(0), "required": true})).collect();
            let loaders = if !loader.is_empty() && !loader_version.is_empty() {
                json!([{"id": format!("{loader}-{loader_version}"), "primary": true}])
            } else {
                json!([])
            };
            let manifest = json!({"minecraft": {"version": mc, "modLoaders": loaders}, "manifestType": "minecraftModpack", "manifestVersion": 1, "name": opts.name,
                "version": opts.version, "author": opts.author, "files": mods, "overrides": "overrides"});
            zf.start_file("manifest.json", o).map_err(|e| fs(&e))?;
            zf.write_all(dumps_indent2(&manifest).as_bytes())
                .map_err(|e| fs(&e))?;
        }
        let extra: Vec<(PathBuf, String)> = bundled
            .iter()
            .map(|b| (b.file.clone(), b.path.clone()))
            .chain(c.configs.iter().map(|f| {
                (
                    f.clone(),
                    f.strip_prefix(&c.game)
                        .map(|p| p.to_string_lossy().replace('\\', "/"))
                        .unwrap_or_default(),
                )
            }))
            .collect();
        for (k, (src, rel)) in extra.iter().enumerate() {
            if k % 25 == 0 {
                task.check_cancelled()?;
                task.update(
                    Some(0.2 + 0.75 * k as f64 / extra.len().max(1) as f64),
                    Some("Adding files"),
                    None,
                );
            }
            zf.start_file(format!("overrides/{rel}"), o)
                .map_err(|e| fs(&e))?;
            let mut f = std::fs::File::open(src).map_err(|e| fs(&e))?;
            std::io::copy(&mut f, &mut zf).map_err(|e| fs(&e))?;
        }
        zf.finish().map_err(|e| fs(&e))?;
        Ok(())
    }
}

fn configs(game: &Path) -> VxResult<Vec<PathBuf>> {
    let mut out: Vec<PathBuf> = vec![];
    for root in CONFIG_ROOTS {
        let mut stack = vec![game.join(root)];
        while let Some(dir) = stack.pop() {
            let Ok(rd) = std::fs::read_dir(&dir) else {
                continue;
            };
            let mut entries: Vec<_> = rd.flatten().collect();
            entries.sort_by_key(|e| e.file_name());
            for e in entries {
                let p = e.path();
                let Ok(md) = std::fs::symlink_metadata(&p) else {
                    continue;
                };
                if md.file_type().is_symlink() {
                    continue;
                }
                if md.is_dir() {
                    stack.push(p);
                    continue;
                }
                let low = e.file_name().to_string_lossy().to_lowercase();
                if SECRET_HINTS
                    .iter()
                    .chain(SECRET_HINTS_MORE.iter())
                    .any(|h| low.contains(h))
                    || md.len() > MAX_CONFIG_FILE
                {
                    continue;
                }
                out.push(p);
                if out.len() > MAX_CONFIG_FILES {
                    return Err(VxError::validation("The config folders hold too many files to bundle. Clean them up or turn config bundling off."));
                }
            }
        }
    }
    out.sort();
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn item(title: &str, blocked: bool) -> Item {
        Item {
            path: String::new(),
            title: title.into(),
            entry: Value::Null,
            file: PathBuf::new(),
            sha1: String::new(),
            blocked,
            why: String::new(),
        }
    }

    /// test_hardening_runtime.py::test_curseforge_files_are_never_bundled_into_an_export
    #[test]
    fn curseforge_files_are_never_bundled_into_an_export() {
        let c = Collected {
            instance: Value::Null,
            game: PathBuf::new(),
            listed: vec![],
            other: vec![item("cf", true), item("own", false)],
            disabled: 0,
            known: Default::default(),
            configs: vec![],
        };
        let o = Opts {
            format: "mrpack".into(),
            name: String::new(),
            version: String::new(),
            summary: String::new(),
            author: String::new(),
            include_other: true,
            include_configs: true,
        };
        let titles = |v: Vec<&Item>| v.iter().map(|i| i.title.clone()).collect::<Vec<_>>();
        assert_eq!(titles(bundled(&c, &o)), ["own"]);
        assert_eq!(titles(left_out(&c, &o)), ["cf"]);
    }
}
