//! The Horizon mods of one game folder (horizon_store.py): where each kind lives and what is turned on.
//!
//! Layout and `horizon-mods.txt` are Horizon's own, so the game and the official launcher read the same state:
//! `mod.<id>:true` lines, anything else in the file left as it is. VortexMC adds only `.vortex/horizon-sources.json`, a
//! note of where a file came from. It is shown, never trusted: signature status is always worked out from the file.

use crate::bundle::{
    bad, kind_of, pack_folder, read_file, read_listed, stem, suffix, Info, Native, CONTENT, ID,
};
use crate::{is_link, list_dir, name_of};
use serde_json::{json, Map, Value};
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use vx_core::fsutil::{read_json, replace_file, write_json};
use vx_core::security::safe_join;
use vx_core::{VxError, VxResult};

pub const NATIVE_DIR: &str = "horizon-native-mods";
pub const CONTENT_DIR: &str = "horizon-mods";
pub const SHADER_DIR: &str = "shaderpacks";
pub const PACK_DIR: &str = "horizon-packs";
pub const MODS_LIST: &str = "horizon-mods.txt";
pub const SOURCES: &str = ".vortex/horizon-sources.json";
pub const MAX_LIST_BYTES: u64 = 1024 * 1024;
/// (kind, folder, suffix) in Python's FOLDERS order
pub const FOLDERS: &[(&str, &str, &str)] = &[
    ("native", NATIVE_DIR, ".hnmod"),
    ("content", CONTENT_DIR, ".hmod"),
    ("shader", SHADER_DIR, ".hshader"),
    ("pack", PACK_DIR, ".hpack"),
];
pub const TOGGLES: &[&str] = &["native", "content"];

fn native_suffix(suf: &str) -> bool {
    matches!(suf, ".hnmod" | ".hmod")
}

pub fn folder_of(kind: &str) -> (&'static str, &'static str) {
    let f = FOLDERS.iter().find(|f| f.0 == kind).expect("known kind");
    (f.1, f.2)
}

/// Text written the way Python's `write_text` writes it (newlines become CRLF on Windows).
pub fn write_text(path: &Path, text: &str) -> std::io::Result<()> {
    if cfg!(windows) {
        std::fs::write(path, text.replace('\n', "\r\n"))
    } else {
        std::fs::write(path, text)
    }
}

fn lines_of(text: &str) -> Vec<String> {
    vx_content::textconfig::splitlines(text, false)
}

/// What a mod says about itself, for display only. Cut to size: this is text from the file.
fn manifest_facts(data: &Value) -> Map<String, Value> {
    let text = |key: &str, n: usize| {
        data[key]
            .as_str()
            .map(|s| crate::cut(s, n))
            .unwrap_or_default()
    };
    let author = match &data["authors"] {
        Value::Array(a) => crate::cut(
            &a.iter()
                .take(8)
                .filter_map(Value::as_str)
                .collect::<Vec<_>>()
                .join(", "),
            120,
        ),
        _ => String::new(),
    };
    let caps: Vec<Value> = match &data["capabilities"] {
        Value::Array(a) => a
            .iter()
            .take(16)
            .filter_map(Value::as_str)
            .map(|c| json!(crate::cut(c, 40)))
            .collect(),
        _ => vec![],
    };
    let mut m = Map::new();
    m.insert("author".into(), json!(author));
    m.insert("description".into(), json!(text("description", 600)));
    m.insert("capabilities".into(), Value::Array(caps));
    m.insert("side".into(), json!(text("side", 16)));
    m.insert("api".into(), json!(text("api", 16)));
    m.insert("game".into(), json!(text("game", 16)));
    m
}

/// The ids turned on in `horizon-mods.txt`.
pub fn read_enabled(game_dir: &Path) -> BTreeSet<String> {
    let path = game_dir.join(MODS_LIST);
    let Ok(meta) = std::fs::metadata(&path) else {
        return BTreeSet::new();
    };
    if meta.len() > MAX_LIST_BYTES {
        return BTreeSet::new();
    }
    let Ok(raw) = std::fs::read(&path) else {
        return BTreeSet::new();
    };
    let text = String::from_utf8_lossy(&raw);
    let mut on = BTreeSet::new();
    for line in lines_of(&text) {
        if let Some((key, value)) = line.split_once(':') {
            let key = key.trim();
            if key.starts_with("mod.") && value.trim() == "true" {
                on.insert(key[4..].to_string());
            }
        }
    }
    on
}

fn read_lines(path: &Path) -> Vec<String> {
    std::fs::read(path)
        .map(|raw| lines_of(&String::from_utf8_lossy(&raw)))
        .unwrap_or_default()
}

fn key_of(line: &str) -> &str {
    line.split_once(':').map_or(line, |(k, _)| k).trim()
}

fn write_list(game_dir: &Path, kept: &[String]) -> VxResult<()> {
    let path = game_dir.join(MODS_LIST);
    let tmp = game_dir.join(format!(".{MODS_LIST}.tmp"));
    let mut text = kept.join("\n");
    if !kept.is_empty() {
        text.push('\n');
    }
    write_text(&tmp, &text).map_err(|e| crate::fs_err(&e, &tmp))?;
    replace_file(&tmp, &path).map_err(|e| crate::fs_err(&e, &path))
}

pub fn set_enabled(game_dir: &Path, mod_id: &str, on: bool) -> VxResult<()> {
    if !ID.is_match(mod_id) {
        return Err(VxError::validation("Bad mod id"));
    }
    let key = format!("mod.{mod_id}");
    let mut kept: Vec<String> = read_lines(&game_dir.join(MODS_LIST))
        .into_iter()
        .filter(|l| key_of(l) != key)
        .collect();
    if on {
        kept.push(format!("{key}:true"));
    }
    write_list(game_dir, &kept)
}

/// Several switches in one write. Every line that is not one of these mods stays exactly as it was.
pub fn set_many(game_dir: &Path, wanted: &BTreeMap<String, bool>) -> VxResult<()> {
    if !wanted.keys().all(|m| ID.is_match(m)) {
        return Err(VxError::validation("Bad mod id"));
    }
    let keys: BTreeSet<String> = wanted.keys().map(|m| format!("mod.{m}")).collect();
    let mut kept: Vec<String> = read_lines(&game_dir.join(MODS_LIST))
        .into_iter()
        .filter(|l| !keys.contains(key_of(l)))
        .collect();
    kept.extend(
        wanted
            .iter()
            .filter(|(_, on)| **on)
            .map(|(m, _)| format!("mod.{m}:true")),
    );
    write_list(game_dir, &kept)
}

/// (file, manifest, sha256)
pub type NativeFile = (PathBuf, Native, String);

#[derive(Clone)]
pub struct ModStore {
    pub game_dir: PathBuf,
}

impl ModStore {
    pub fn new(game_dir: impl Into<PathBuf>) -> Self {
        Self {
            game_dir: game_dir.into(),
        }
    }

    pub fn sources(&self) -> Map<String, Value> {
        match read_json(&self.game_dir.join(SOURCES)) {
            Some(Value::Object(m)) => m,
            _ => Map::new(),
        }
    }

    pub fn note_source(&self, relative: &str, source: Value) -> VxResult<()> {
        let mut data = self.sources();
        data.insert(relative.into(), source);
        let path = self.game_dir.join(SOURCES);
        if let Some(p) = path.parent() {
            std::fs::create_dir_all(p).map_err(|e| crate::fs_err(&e, p))?;
        }
        write_json(&path, &Value::Object(data), false)
    }

    /// Every Horizon mod file here. A file that fails its checks is listed with why, never hidden or used.
    pub fn rows(&self) -> Vec<Value> {
        let sources = self.sources();
        self.rows_with_sources(&sources)
    }

    /// Listing with a caller-owned source snapshot, so a composite view can share one JSON read.
    pub fn rows_with_sources(&self, sources: &Map<String, Value>) -> Vec<Value> {
        let on = read_enabled(&self.game_dir);
        let mut out = Vec::new();
        for (kind, folder, suf) in FOLDERS {
            let dir = self.game_dir.join(folder);
            if !dir.is_dir() {
                continue;
            }
            for path in list_dir(&dir) {
                let name = name_of(&path);
                let ext = suffix(&name).to_lowercase();
                if is_link(&path)
                    || !path.is_file()
                    || !(ext == *suf || (*kind == "native" && native_suffix(&ext)))
                {
                    continue;
                }
                out.push(self.row(kind, &path, &format!("{folder}/{name}"), &on, sources));
            }
        }
        out
    }

    fn row(
        &self,
        kind: &str,
        path: &Path,
        relative: &str,
        on: &BTreeSet<String>,
        sources: &Map<String, Value>,
    ) -> Value {
        let source = match sources.get(relative) {
            Some(Value::Object(s)) => s.get("source").cloned().unwrap_or(Value::Null),
            _ => json!("local"),
        };
        let mut row = json!({
            "file": relative, "kind": kind, "name": stem(&name_of(path)), "id": "", "version": "", "sha256": "",
            "size": 0, "error": null, "enabled": false, "toggle": TOGGLES.contains(&kind), "source": source,
            "horizon": "", "mixins": "", "hooks": null, "author": "", "description": "", "capabilities": [],
            "side": "", "api": "", "game": "",
        });
        // Installed files are named after their id. Keep a broken enabled file
        // visible as enabled so the player can turn it off before replacing it.
        row["enabled"] = json!(TOGGLES.contains(&kind) && on.contains(&stem(&name_of(path))));
        let info = match read_listed(path) {
            Ok(i) => i,
            Err(e) if crate::is_validation(&e) => {
                row["error"] = json!(e.message);
                return row;
            }
            Err(e) => {
                row["error"] = json!(e.message);
                return row;
            }
        };
        if info.kind != kind {
            row["error"] = json!(format!(
                "This file is a {} mod, not a {kind} mod.",
                info.kind
            ));
            return row;
        }
        row["name"] = json!(info.name);
        row["id"] = json!(info.id);
        row["version"] = json!(info.version);
        row["sha256"] = json!(info.sha256);
        row["size"] = json!(info.size);
        row["enabled"] = json!(on.contains(&info.id) && TOGGLES.contains(&kind));
        for (k, v) in manifest_facts(&info.manifest) {
            row[k] = v;
        }
        if let Some(n) = &info.native {
            row["horizon"] = json!(n.horizon);
            row["mixins"] = json!(n.mixins);
            row["hooks"] = json!(n.hooks);
            row["game"] = json!(n.game);
            if !n.unsupported.is_empty() {
                row["error"] = json!(format!(
                    "This mod needs {}, which VortexMC cannot build yet.",
                    n.unsupported.join(", ")
                ));
            }
        }
        row
    }

    /// Each native mod turned on. Files that fail their checks raise: a build must never quietly leave out a mod the
    /// player turned on.
    pub fn enabled_native(&self) -> VxResult<Vec<NativeFile>> {
        let on = read_enabled(&self.game_dir);
        let mut out = Vec::new();
        for path in list_dir(&self.game_dir.join(NATIVE_DIR)) {
            let name = name_of(&path);
            if !native_suffix(&suffix(&name).to_lowercase()) {
                continue;
            }
            let stem_on = on.contains(&stem(&name));
            if is_link(&path) {
                if stem_on {
                    return Err(bad(format!("{name}: native mod is a symbolic link")));
                }
                continue;
            }
            let info = match read_file(&path) {
                Ok(i) => i,
                Err(e) if crate::is_validation(&e) => {
                    if stem_on {
                        return Err(bad(format!("{name}: {}", e.message)));
                    }
                    continue;
                }
                Err(e) => return Err(e),
            };
            if info.kind != "native" {
                if stem_on || on.contains(&info.id) {
                    return Err(bad(format!("{name}: expected a native mod")));
                }
                continue;
            }
            if let Some(n) = info.native {
                if on.contains(&info.id) {
                    out.push((path, n, info.sha256));
                }
            }
        }
        Ok(out)
    }

    /// Every readable native mod here, on or off.
    pub fn all_native(&self) -> Vec<NativeFile> {
        let mut out = Vec::new();
        for path in list_dir(&self.game_dir.join(NATIVE_DIR)) {
            if is_link(&path) || !native_suffix(&suffix(&name_of(&path)).to_lowercase()) {
                continue;
            }
            if let Ok(Info {
                kind,
                native: Some(n),
                sha256,
                ..
            }) = read_file(&path)
            {
                if kind == "native" {
                    out.push((path, n, sha256));
                }
            }
        }
        out
    }

    pub fn java_mods(&self) -> Vec<String> {
        let mut names: Vec<String> = list_dir(&self.game_dir.join("mods"))
            .iter()
            .map(|p| name_of(p))
            .filter(|n| n.ends_with(".jar") || n.ends_with(".jar.disabled"))
            .collect();
        names.sort();
        names.truncate(20);
        names
    }

    /// Checks `source` and places a copy where Horizon expects it. A mod of the same id is replaced only by a newer copy
    /// of itself from the same place; a file the player put there by hand is never overwritten silently.
    pub fn add(&self, source: &Path, origin: &Value, display_name: &str) -> VxResult<Info> {
        let info = read_file(source)?;
        if let Some(n) = info.native.as_ref().filter(|n| !n.unsupported.is_empty()) {
            return Err(bad(format!(
                "{} needs {}, which VortexMC cannot build yet.",
                info.id,
                n.unsupported.join(", ")
            )));
        }
        if info.kind == "content" {
            let ok = match info.manifest.get("capabilities") {
                None => true,
                Some(Value::Array(a)) => a.iter().all(|c| c == "registries"),
                _ => false,
            };
            if !ok {
                return Err(bad(
                    "This .hmod asks for more than the content capability, so it was not installed.",
                ));
            }
        }
        let (folder, mut suf) = folder_of(&info.kind);
        if info.native.as_ref().is_some_and(|n| n.flat) {
            suf = ".hmod";
        }
        let relative = format!("{folder}/{}{suf}", info.id);
        let target = safe_join(&self.game_dir, &relative)?;
        if info.kind == "native" {
            let other_suffix = if suf == ".hmod" { ".hnmod" } else { ".hmod" };
            let other = safe_join(
                &self.game_dir,
                &format!("{folder}/{}{other_suffix}", info.id),
            )?;
            if other.exists() {
                return Err(VxError::validation(format!(
                    "{} is already installed in another native format. Remove it first to replace it.",
                    name_of(&other)
                )));
            }
        }
        if target.exists()
            && !self
                .sources()
                .get(&relative)
                .is_some_and(vx_core::bridge::truthy)
            && read_file(&target)?.sha256 != info.sha256
        {
            return Err(VxError::validation(format!(
                "{} is already installed. Remove it first to replace it.",
                name_of(&target)
            )));
        }
        if let Some(p) = target.parent() {
            std::fs::create_dir_all(p).map_err(|e| crate::fs_err(&e, p))?;
        }
        let tmp = target.with_file_name(format!(".{}.part", name_of(&target)));
        std::fs::copy(source, &tmp).map_err(|e| crate::fs_err(&e, &tmp))?;
        replace_file(&tmp, &target).map_err(|e| crate::fs_err(&e, &target))?;
        let mut note = origin.as_object().cloned().unwrap_or_default();
        note.insert("sha256".into(), json!(info.sha256));
        if !display_name.is_empty() {
            note.insert("name".into(), json!(display_name));
        }
        self.note_source(&relative, Value::Object(note))?;
        if TOGGLES.contains(&info.kind.as_str()) {
            set_enabled(&self.game_dir, &info.id, true)?;
        }
        Ok(info)
    }

    pub fn add_from_pack(&self, source: &Path, info: &Info, on: bool) -> VxResult<String> {
        self.add(
            source,
            &json!({"source": "registry", "project": info.id, "version": info.version}),
            "",
        )?;
        if TOGGLES.contains(&info.kind.as_str()) && !on {
            set_enabled(&self.game_dir, &info.id, false)?;
        }
        Ok(info.id.clone())
    }

    pub fn add_folder(&self, folder: &Path, default_mixins: &str) -> VxResult<Info> {
        let work = tempdir("vortex-hnmod-")?;
        let r = (|| {
            if folder.join(CONTENT).is_file() {
                return Err(bad("Content mod folders work as they are: put the folder in horizon-mods, or pack it with cargo horizon-mod build."));
            }
            let packed = work.join("bundle.hnmod");
            pack_folder(folder, &packed, default_mixins)?;
            self.add(&packed, &json!({"source": "local"}), "")
        })();
        crate::rmtree(&work);
        r
    }

    fn path(&self, relative: &str) -> VxResult<(PathBuf, &'static str)> {
        for (kind, folder, suf) in FOLDERS {
            let ext = suffix(relative).to_lowercase();
            if relative.starts_with(&format!("{folder}/"))
                && (ext == *suf || (*kind == "native" && native_suffix(&ext)))
                && relative.matches('/').count() == 1
            {
                let path = safe_join(&self.game_dir, relative)?;
                if path.is_file() {
                    return Ok((path, kind));
                }
                break;
            }
        }
        Err(VxError::not_found("That mod is no longer installed"))
    }

    pub fn toggle(&self, relative: &str, on: bool) -> VxResult<()> {
        let (path, kind) = self.path(relative)?;
        if !TOGGLES.contains(&kind) {
            return Err(VxError::validation(
                "Only mods can be turned on and off here",
            ));
        }
        let info = match read_file(&path) {
            Ok(info) => info,
            Err(_) if !on && ID.is_match(&stem(&name_of(&path))) => {
                return set_enabled(&self.game_dir, &stem(&name_of(&path)), false);
            }
            Err(e) => return Err(e),
        };
        if info.kind != kind {
            return Err(bad(format!(
                "This file is a {} mod, not a {kind} mod.",
                info.kind
            )));
        }
        if let Some(n) = info
            .native
            .as_ref()
            .filter(|n| on && !n.unsupported.is_empty())
        {
            return Err(bad(format!(
                "{} needs {}, which VortexMC cannot build yet.",
                info.id,
                n.unsupported.join(", ")
            )));
        }
        set_enabled(&self.game_dir, &info.id, on)
    }

    pub fn path_of(&self, relative: &str) -> VxResult<PathBuf> {
        Ok(self.path(relative)?.0)
    }

    /// After `path` left (the trash took it): turn it off and drop its note.
    pub fn forget(&self, relative: &str, path: &Path, mod_id: &str) -> VxResult<()> {
        let id = if mod_id.is_empty() {
            stem(&name_of(path))
        } else {
            mod_id.to_string()
        };
        match set_enabled(&self.game_dir, &id, false) {
            Err(e) if e.code == "validation" => {}
            r => r?,
        }
        let mut data = self.sources();
        if data.remove(relative).is_some() {
            write_json(&self.game_dir.join(SOURCES), &Value::Object(data), false)?;
        }
        Ok(())
    }
}

/// `tempfile.TemporaryDirectory(prefix=...)` in the system temp folder (removed by the caller).
pub fn tempdir(prefix: &str) -> VxResult<PathBuf> {
    let p = std::env::temp_dir().join(format!(
        "{prefix}{}",
        &uuid::Uuid::new_v4().simple().to_string()[..8]
    ));
    // a new folder only this user can read, as Python's TemporaryDirectory makes it
    #[allow(unused_mut)] // only Unix sets a mode
    let mut new = std::fs::DirBuilder::new();
    #[cfg(unix)]
    std::os::unix::fs::DirBuilderExt::mode(&mut new, 0o700);
    new.create(&p).map_err(|e| crate::fs_err(&e, &p))?;
    Ok(p)
}

#[cfg(all(test, unix))]
#[test]
fn a_temp_folder_is_private_and_new() {
    use std::os::unix::fs::PermissionsExt;
    let d = tempdir("vx-private-").unwrap();
    assert_eq!(
        std::fs::metadata(&d).unwrap().permissions().mode() & 0o777,
        0o700
    );
    std::fs::remove_dir(d).unwrap();
}

/// Is this file name one VortexMC reads as a Horizon mod?
pub fn is_mod_name(name: &str) -> bool {
    kind_of(&suffix(name)).is_some()
}

#[cfg(test)]
mod native_store_tests {
    use super::*;
    use std::io::Write;

    const H: &str = "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa";
    const M: &str = "bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb";

    fn zip(path: &Path, entries: &[(&str, &str)]) {
        let mut zip = zip::ZipWriter::new(std::fs::File::create(path).unwrap());
        for (name, body) in entries {
            zip.start_file(*name, zip::write::SimpleFileOptions::default())
                .unwrap();
            zip.write_all(body.as_bytes()).unwrap();
        }
        zip.finish().unwrap();
    }

    #[test]
    fn flat_and_legacy_native_install_discover_and_toggle() {
        let tmp = tempfile::tempdir().unwrap();
        let game = tmp.path().join("game");
        std::fs::create_dir(&game).unwrap();
        let flat = tmp.path().join("download.hmod");
        let manifest = format!(
            "id = \"flat\"\nversion = \"1\"\napi = \"0.2\"\ncapabilities = [\"native\"]\n[native]\ngame = \"26.3\"\nhorizon = \"{H}\"\nmixins = \"{M}\"\n"
        );
        zip(
            &flat,
            &[
                ("horizon-mod.toml", &manifest),
                ("Cargo.toml", ""),
                ("src/lib.rs", ""),
            ],
        );
        let legacy = tmp.path().join("download.hnmod");
        let native = json!({"schema": 1, "id": "legacy", "version": "1", "game": "26.3", "horizon": H, "mixins": M}).to_string();
        let mixin = format!("[mod]\nid = \"legacy\"\nversion = \"1\"\n[compatibility]\nhorizon_revision = \"{H}\"\n");
        zip(
            &legacy,
            &[
                ("horizon-native.json", &native),
                ("mixins/legacy/horizon-mixin.toml", &mixin),
            ],
        );
        let store = ModStore::new(&game);
        store.add(&flat, &json!({"source": "local"}), "").unwrap();
        store.add(&legacy, &json!({"source": "local"}), "").unwrap();
        assert!(store
            .path_of("horizon-native-mods/flat.hmod")
            .unwrap()
            .is_file());
        assert!(store
            .path_of("horizon-native-mods/legacy.hnmod")
            .unwrap()
            .is_file());
        assert_eq!(store.rows().len(), 2);
        assert_eq!(store.all_native().len(), 2);
        assert_eq!(store.enabled_native().unwrap().len(), 2);
        store
            .toggle("horizon-native-mods/flat.hmod", false)
            .unwrap();
        assert_eq!(store.enabled_native().unwrap().len(), 1);
        store.toggle("horizon-native-mods/flat.hmod", true).unwrap();
        assert_eq!(store.enabled_native().unwrap().len(), 2);
    }

    #[test]
    fn broken_enabled_native_fails_closed_and_can_be_disabled() {
        let tmp = tempfile::tempdir().unwrap();
        let store = ModStore::new(tmp.path());
        std::fs::create_dir(tmp.path().join(NATIVE_DIR)).unwrap();
        std::fs::write(tmp.path().join(NATIVE_DIR).join("broken.hmod"), b"invalid").unwrap();
        set_enabled(tmp.path(), "broken", true).unwrap();
        assert!(store.enabled_native().is_err());
        let rows = store.rows();
        assert_eq!(rows[0]["enabled"], true);
        assert!(!rows[0]["error"].is_null());
        store
            .toggle("horizon-native-mods/broken.hmod", false)
            .unwrap();
        assert!(store.enabled_native().unwrap().is_empty());
    }
}
