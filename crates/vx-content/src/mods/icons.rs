//! services/mod_icons.py: a mod's own picture, read from its jar (the icon / logo file Fabric, Quilt, Forge and NeoForge
//! list), and a pack's picture (`pack.png` in a resource pack, a logo in a shader pack, zip or folder). The jar is
//! untrusted: only the metadata files and the one named picture are opened, each read is capped, the picture's first
//! bytes must really be a PNG, JPEG, WebP or GIF, and nothing is extracted to a path taken from the jar.
//! Pictures are cached by the owner's name, size and time; "no picture" is kept too.

use super::meta::{json_of, read, toml_of};
use regex::Regex;
use serde_json::Value;
use sha2::{Digest, Sha256};
use std::io::{Read, Seek};
use std::path::{Path, PathBuf};
use std::sync::LazyLock;
use vx_core::security::open_jar;
use zip::ZipArchive;

pub const MAX_PICTURE: u64 = 1024 * 1024;
/// Bumped when the candidate rules change, so "no picture" markers from an older rule are read again.
const CACHE_RULES: &str = "v2";
/// The largest size of a sized icon map that is used (Fabric and Quilt list sizes such as 16, 128, 512).
const MAX_ICON_SIZE: i64 = 512;
/// Pack pictures, in the order they are tried: resource packs use `pack.png`; shader packs often have a logo instead.
pub const PACK_PICTURES: [&str; 4] = ["pack.png", "shaders/logo.png", "logo.png", "icon.png"];
static FILE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(?i)^[^/\\:]{1,190}\.jar(\.disabled)?$").unwrap());
/// A picture entry name after `normal`: any printable name ending in a picture extension (case ignored).
static PICTURE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?i)^[^\x00-\x1f\x7f:*?<>|]{1,200}\.(png|jpe?g|webp|gif)$").unwrap()
});

fn kind(d: &[u8]) -> Option<(&'static str, &'static str)> {
    if d.starts_with(b"\x89PNG\r\n\x1a\n") {
        Some(("image/png", ".png"))
    } else if d.starts_with(b"\xff\xd8\xff") {
        Some(("image/jpeg", ".jpg"))
    } else if d.starts_with(b"GIF8") {
        Some(("image/gif", ".gif"))
    } else if d.len() >= 12 && &d[..4] == b"RIFF" && &d[8..12] == b"WEBP" {
        Some(("image/webp", ".webp"))
    } else {
        None
    }
}

/// One path from `"icon.png"` or `{"16": "a.png", "128": "b.png"}` (the largest up to 512 px).
fn pick(v: &Value) -> String {
    match v {
        Value::Object(o) => {
            let mut sized: Vec<(i64, &str)> = o
                .iter()
                .filter_map(|(k, v)| {
                    Some((
                        k.parse::<i64>()
                            .ok()
                            .filter(|_| k.chars().all(|c| c.is_ascii_digit()))?,
                        v.as_str()?,
                    ))
                })
                .collect();
            sized.sort_by_key(|(k, _)| *k);
            let fit: Vec<&str> = sized
                .iter()
                .filter(|(k, _)| *k <= MAX_ICON_SIZE)
                .map(|(_, v)| *v)
                .collect();
            let all: Vec<&str> = sized.iter().map(|(_, v)| *v).collect();
            let pool = if fit.is_empty() { all } else { fit };
            pool.last().map(|s| s.to_string()).unwrap_or_default()
        }
        Value::String(s) => s.clone(),
        _ => String::new(),
    }
}

/// A path as the jar or pack wrote it, made the zip's own form: backslashes become slashes, leading "./" and "/" go.
fn normal(p: &str) -> String {
    let t = p.trim().replace('\\', "/");
    let mut t = t.as_str();
    loop {
        if let Some(rest) = t.strip_prefix("./") {
            t = rest;
        } else if let Some(rest) = t.strip_prefix('/') {
            t = rest;
        } else {
            break;
        }
    }
    t.to_string()
}

/// The picture names a mod declares (in the order they are tried), then the usual fallbacks.
fn named<R: Read + Seek>(zf: &mut ZipArchive<R>) -> Vec<String> {
    let mut out: Vec<String> = vec![];
    let mut ids: Vec<String> = vec![];
    if let Some(f) = json_of(zf, "fabric.mod.json") {
        out.push(pick(&f["icon"]));
        ids.extend(f["id"].as_str().map(str::to_string));
    }
    if let Some(q) = json_of(zf, "quilt.mod.json") {
        let loader = &q["quilt_loader"];
        out.push(pick(&loader["metadata"]["icon"]));
        ids.extend(loader["id"].as_str().map(str::to_string));
    }
    for name in ["META-INF/neoforge.mods.toml", "META-INF/mods.toml"] {
        if let Some(t) = toml_of(zf, name) {
            // Forge and NeoForge also allow one logoFile above the [[mods]] tables.
            out.push(t["logoFile"].as_str().unwrap_or("").to_string());
            for m in t["mods"].as_array().into_iter().flatten() {
                ids.extend(m["modId"].as_str().map(str::to_string));
                out.push(m["logoFile"].as_str().unwrap_or("").to_string());
            }
        }
    }
    if let Some(old) = read(zf, "mcmod.info", 1 << 20) {
        let body = old.strip_prefix(b"\xef\xbb\xbf").unwrap_or(&old);
        if let Ok(info) = serde_json::from_slice::<Value>(body) {
            let list = if info.is_object() {
                info["modList"].clone()
            } else {
                info
            };
            for m in list
                .as_array()
                .into_iter()
                .flatten()
                .filter(|m| m.is_object())
            {
                ids.extend(m["modid"].as_str().map(str::to_string));
                out.push(m["logoFile"].as_str().unwrap_or("").to_string());
            }
        }
    }
    let mut names: Vec<String> = out
        .iter()
        .map(|p| normal(p))
        .filter(|p| !p.is_empty())
        .collect();
    names.push("icon.png".into());
    names.extend(ids.iter().map(|id| format!("assets/{id}/icon.png")));
    names.push("pack.png".into());
    names
}

fn picture_ok(p: &str) -> bool {
    PICTURE.is_match(p) && !p.split('/').any(|part| part == "..")
}

/// (bytes, mime, extension) of the jar's own picture, or None.
pub fn jar_icon(jar: &Path) -> Option<(Vec<u8>, &'static str, &'static str)> {
    let mut z = open_jar(jar).ok()?;
    for raw in named(&mut z.archive) {
        if !picture_ok(&raw) {
            continue;
        }
        if let Some(data) = read(&mut z.archive, &raw, MAX_PICTURE) {
            if let Some((mime, ext)) = kind(&data) {
                return Some((data, mime, ext));
            }
        }
    }
    None
}

/// A picture extracted from a file: (bytes, mime, extension).
type Extracted = Option<(Vec<u8>, &'static str, &'static str)>;

/// A Horizon package (`.hmod` and the other zip packages) keeps its picture at the root as `icon.png`.
/// Only that one entry is read, with the same size cap and picture-signature check as a jar's icon.
pub fn package_icon(file: &Path) -> Extracted {
    let mut z = open_jar(file).ok()?;
    let data = read(&mut z.archive, "icon.png", MAX_PICTURE)?;
    let (mime, ext) = kind(&data)?;
    Some((data, mime, ext))
}

/// A zip resource or shader pack's picture: the first of `PACK_PICTURES` present with a real picture signature.
pub fn zip_pack_icon(file: &Path) -> Extracted {
    let mut z = open_jar(file).ok()?;
    for name in PACK_PICTURES {
        if let Some(data) = read(&mut z.archive, name, MAX_PICTURE) {
            if let Some((mime, ext)) = kind(&data) {
                return Some((data, mime, ext));
            }
        }
    }
    None
}

/// A folder resource or shader pack's picture: the first of `PACK_PICTURES` that is a plain file of a sane size.
pub fn folder_pack_icon(dir: &Path) -> Extracted {
    for name in PACK_PICTURES {
        let path = dir.join(name);
        let link = std::fs::symlink_metadata(&path).is_ok_and(|m| m.file_type().is_symlink());
        if link || !path.is_file() || std::fs::metadata(&path).ok()?.len() > MAX_PICTURE {
            continue;
        }
        if let Some((data, mime, ext)) = std::fs::read(&path)
            .ok()
            .and_then(|d| kind(&d).map(|(m, e)| (d, m, e)))
        {
            return Some((data, mime, ext));
        }
    }
    None
}

/// The file whose size and time decide a folder pack's cache name: the picture it has now, else the folder itself
/// (a picture added later changes the folder's time, so it is read then).
fn pack_stamp(dir: &Path) -> PathBuf {
    PACK_PICTURES
        .iter()
        .map(|name| dir.join(name))
        .find(|p| p.is_file())
        .unwrap_or_else(|| dir.to_path_buf())
}

pub struct ModIcons {
    folder: PathBuf,
    game_dir: Box<dyn Fn(&str) -> vx_core::VxResult<PathBuf> + Send + Sync>,
}

impl ModIcons {
    pub fn new(
        folder: impl Into<PathBuf>,
        game_dir: impl Fn(&str) -> vx_core::VxResult<PathBuf> + Send + Sync + 'static,
    ) -> Self {
        Self {
            folder: folder.into(),
            game_dir: Box::new(game_dir),
        }
    }

    /// For the UI server: the picture of `mods/<name>` in an instance, or None.
    pub fn served(&self, instance_id: &str, name: &str) -> Option<(PathBuf, String)> {
        if !FILE.is_match(name) {
            return None;
        }
        let jar = (self.game_dir)(instance_id).ok()?.join("mods").join(name);
        self.cached(&format!("{instance_id}|{name}"), &jar, jar_icon)
    }

    /// The picture of a resource or shader pack (`resourcepacks/<name>` or `shaderpacks/<name>`, a zip or a folder)
    /// in an instance, or None. `rel` is the row id the packs page lists; anything else is refused.
    pub fn served_pack(&self, instance_id: &str, rel: &str) -> Option<(PathBuf, String)> {
        let (folder, name) = rel.split_once('/')?;
        if !matches!(folder, "resourcepacks" | "shaderpacks")
            || name.is_empty()
            || name.contains(['/', '\\'])
            || name.starts_with('.')
        {
            return None;
        }
        let path = (self.game_dir)(instance_id).ok()?.join(folder).join(name);
        let md = std::fs::symlink_metadata(&path).ok()?;
        if md.file_type().is_symlink() {
            return None;
        }
        let key = format!("pack|{instance_id}|{rel}");
        if md.is_dir() {
            let stamp = pack_stamp(&path);
            self.cached(&key, &stamp, |_| folder_pack_icon(&path))
        } else {
            self.cached(&key, &path, zip_pack_icon)
        }
    }

    /// `mod_icons::served_file`: the cached picture of any mod package at `file` (a Horizon `.hmod`, `.hnmod`...),
    /// read from its root `icon.png` on the first call only. Keyed by the file's path, size and time, so
    /// a changed file is read again and a file with no picture is remembered as such. Cheap on later calls.
    pub fn served_file(&self, file: &Path) -> Option<(PathBuf, String)> {
        self.cached(&format!("package|{}", file.display()), file, package_icon)
    }

    /// The cached picture for `source`: its key (the owner's name, not the path alone), the file's size and time
    /// decide the cache name. `extract` runs only when no picture or "none" marker is cached yet.
    fn cached(
        &self,
        key: &str,
        source: &Path,
        extract: impl FnOnce(&Path) -> Extracted,
    ) -> Option<(PathBuf, String)> {
        if !(source.is_file() || source.is_dir()) {
            return None;
        }
        let md = std::fs::metadata(source).ok()?;
        let mtime = md
            .modified()
            .ok()?
            .duration_since(std::time::UNIX_EPOCH)
            .ok()?
            .as_nanos();
        let stem = hex::encode(Sha256::digest(
            format!("{CACHE_RULES}|{key}|{}|{mtime}", md.len()).as_bytes(),
        ))[..32]
            .to_string();
        for (ext, mime) in [
            (".png", "image/png"),
            (".jpg", "image/jpeg"),
            (".webp", "image/webp"),
            (".gif", "image/gif"),
        ] {
            let p = self.folder.join(format!("{stem}{ext}"));
            if p.is_file() {
                return Some((p, mime.into()));
            }
        }
        if self.folder.join(format!("{stem}.none")).is_file() {
            return None;
        }
        let found = extract(source);
        std::fs::create_dir_all(&self.folder).ok()?;
        let Some((data, mime, ext)) = found else {
            let _ = std::fs::write(self.folder.join(format!("{stem}.none")), b"");
            return None;
        };
        let path = self.folder.join(format!("{stem}{ext}"));
        let tmp = self.folder.join(format!("{stem}{ext}.part"));
        std::fs::write(&tmp, data).ok()?;
        std::fs::rename(&tmp, &path).ok()?;
        Some((path, mime.into()))
    }
}
