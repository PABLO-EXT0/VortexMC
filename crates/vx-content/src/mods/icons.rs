//! services/mod_icons.py: a mod's own picture, read from its jar (the icon / logo file Fabric, Quilt, Forge and NeoForge
//! list). The jar is untrusted: only the metadata files and the one named picture are opened, each read is capped, the
//! picture's first bytes must really be a PNG, JPEG, WebP or GIF, and nothing is extracted to a path taken from the jar.
//! Pictures are cached by the jar's name, size and time; "no picture" is kept too.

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
static FILE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(?i)^[^/\\:]{1,190}\.jar(\.disabled)?$").unwrap());
static PICTURE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(?i)^[\w ./+()\-]{1,200}\.(png|jpe?g|webp|gif)$").unwrap());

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

/// One path from `"icon.png"` or `{"16": "a.png", "128": "b.png"}` (the largest up to 256 px).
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
                .filter(|(k, _)| *k <= 256)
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

fn named<R: Read + Seek>(zf: &mut ZipArchive<R>) -> Vec<String> {
    let mut out: Vec<String> = vec![];
    if let Some(f) = json_of(zf, "fabric.mod.json") {
        out.push(pick(&f["icon"]))
    }
    if let Some(q) = json_of(zf, "quilt.mod.json") {
        out.push(pick(&q["quilt_loader"]["metadata"]["icon"]))
    }
    for name in ["META-INF/neoforge.mods.toml", "META-INF/mods.toml"] {
        if let Some(t) = toml_of(zf, name) {
            for m in t["mods"].as_array().into_iter().flatten() {
                out.push(if m.is_object() {
                    m["logoFile"].as_str().unwrap_or("").to_string()
                } else {
                    String::new()
                });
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
                out.push(m["logoFile"].as_str().unwrap_or("").to_string());
            }
        }
    }
    out.retain(|p| !p.is_empty());
    out.push("pack.png".into());
    out
}

fn picture_ok(p: &str) -> bool {
    PICTURE.is_match(p) && !p.starts_with('/') && !p.contains("..")
}

/// (bytes, mime, extension) of the jar's own picture, or None.
pub fn jar_icon(jar: &Path) -> Option<(Vec<u8>, &'static str, &'static str)> {
    let mut z = open_jar(jar).ok()?;
    for name in named(&mut z.archive) {
        if !picture_ok(&name) {
            continue;
        }
        if let Some(data) = read(&mut z.archive, &name, MAX_PICTURE) {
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
        if !source.is_file() {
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
            format!("{key}|{}|{mtime}", md.len()).as_bytes(),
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
