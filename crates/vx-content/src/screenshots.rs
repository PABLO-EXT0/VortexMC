//! services/screenshots.py: screenshots of any instance, `<game folder>/screenshots/`. The UI only ever holds ids (a
//! hash of the file name), so an id can only name a file found by listing the folder. Every file is checked by its
//! bytes before it is listed or served.

use crate::trash::Trash;
use base64::Engine;
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::collections::{HashMap, HashSet};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use vx_core::imagecheck::{image_facts, parse_head, ImageFacts};
use vx_core::security::{clean_file_name, safe_join};
use vx_core::{VxError, VxResult};
use vx_game::instances::Instances;

pub const MAX_SHOTS: usize = 5000;
pub const MAX_EXPORT: usize = 2000;
pub const HDR_SUFFIX: &str = "-hdr";
pub const WRITING_GRACE_S: f64 = 5.0;
pub const THUMB_MAX_SIDE: u32 = 640;
pub const THUMB_MAX_BYTES: usize = 256 * 1024;
pub const THUMB_MAX_TEXT: usize = (THUMB_MAX_BYTES * 4) / 3 + 8;

fn ext_kind(name: &str) -> Option<&'static str> {
    match Path::new(name)
        .extension()?
        .to_string_lossy()
        .to_lowercase()
        .as_str()
    {
        "png" => Some("png"),
        "jpg" | "jpeg" => Some("jpeg"),
        _ => None,
    }
}

pub fn shot_id(name: &str) -> String {
    hex::encode(Sha256::digest(name.as_bytes()))[..24].to_string()
}

/// (width, height) from a PNG's header, (0, 0) when it is not one.
pub fn png_size(path: &Path) -> (u32, u32) {
    match image_facts(path, None) {
        Some(f) if f.kind == "png" => (f.width, f.height),
        _ => (0, 0),
    }
}

#[derive(Clone)]
struct Stat {
    name: String,
    mtime: f64,
    mtime_ns: u128,
    size: u64,
}

pub struct Screenshots {
    instances: Arc<Instances>,
    trash: Arc<Trash>,
    thumbs: Option<PathBuf>,
    facts: Mutex<HashMap<(String, String, u128, u64), Option<ImageFacts>>>,
    pub clock: Box<dyn Fn() -> f64 + Send + Sync>,
}

impl Screenshots {
    pub fn new(instances: Arc<Instances>, trash: Arc<Trash>, thumbs: Option<PathBuf>) -> Self {
        Self {
            instances,
            trash,
            thumbs,
            facts: Mutex::new(HashMap::new()),
            clock: Box::new(vx_core::now),
        }
    }

    pub fn folder(&self, id: &str) -> VxResult<PathBuf> {
        self.instances.get(id)?;
        Ok(self.instances.game_dir(id)?.join("screenshots"))
    }

    /// Plain image-named files directly in the folder (subfolders and links are not screenshots).
    fn stats(&self, folder: &Path) -> Vec<Stat> {
        let Ok(rd) = std::fs::read_dir(folder) else {
            return vec![];
        };
        let mut found = vec![];
        for e in rd.flatten() {
            let name = e.file_name().to_string_lossy().to_string();
            let Ok(ft) = e.file_type() else { continue };
            if name.starts_with('.')
                || ext_kind(&name).is_none()
                || ft.is_symlink()
                || !ft.is_file()
            {
                continue;
            }
            let Ok(md) = e.metadata() else { continue };
            let t = md
                .modified()
                .ok()
                .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
                .unwrap_or_default();
            found.push(Stat {
                name,
                mtime: t.as_secs_f64(),
                mtime_ns: t.as_nanos(),
                size: md.len(),
            });
        }
        found.sort_by(|a, b| {
            b.mtime
                .partial_cmp(&a.mtime)
                .unwrap()
                .then_with(|| a.name.cmp(&b.name))
        });
        found.truncate(MAX_SHOTS);
        found
    }

    fn checked(&self, folder: &Path, s: &Stat) -> Option<ImageFacts> {
        let key = (
            folder.to_string_lossy().to_string(),
            s.name.clone(),
            s.mtime_ns,
            s.size,
        );
        if let Some(f) = self.facts.lock().unwrap().get(&key) {
            return f.clone();
        }
        let mut facts = image_facts(&folder.join(&s.name), Some(s.size));
        if facts
            .as_ref()
            .is_some_and(|f| Some(f.kind) != ext_kind(&s.name))
        {
            facts = None
        }
        let mut cache = self.facts.lock().unwrap();
        if cache.len() > MAX_SHOTS * 4 {
            cache.clear()
        }
        if facts.as_ref().is_none_or(|f| f.complete) {
            cache.insert(key, facts.clone());
        }
        facts
    }

    fn split(name: &str) -> (String, String) {
        let p = Path::new(name);
        (
            p.file_stem()
                .map(|s| s.to_string_lossy().to_string())
                .unwrap_or_default(),
            p.extension()
                .map(|e| format!(".{}", e.to_string_lossy()))
                .unwrap_or_default(),
        )
    }

    fn row(&self, id: &str, folder: &Path, s: &Stat, names: &HashSet<String>) -> Option<Value> {
        let facts = self.checked(folder, s)?;
        if !facts.complete && (self.clock)() - s.mtime < WRITING_GRACE_S {
            return None;
        }
        let (stem, suffix) = Self::split(&s.name);
        if let Some(base) = stem.strip_suffix(HDR_SUFFIX) {
            if names.contains(&format!("{base}{suffix}")) {
                return None;
            }
        }
        let thumb = self.thumbs.is_some() && self.thumb(id, s).is_some_and(|p| p.is_file());
        Some(
            json!({"id": shot_id(&s.name), "name": s.name, "taken": s.mtime, "size": s.size, "width": facts.width, "height": facts.height,
            "hdr": names.contains(&format!("{stem}{HDR_SUFFIX}{suffix}")), "thumb": thumb}),
        )
    }

    pub fn list(&self, id: &str, limit: usize) -> VxResult<Vec<Value>> {
        let folder = self.folder(id)?;
        let stats = self.stats(&folder);
        let names: HashSet<String> = stats.iter().map(|s| s.name.clone()).collect();
        let mut out = vec![];
        for s in &stats {
            if let Some(r) = self.row(id, &folder, s, &names) {
                out.push(r);
                if limit > 0 && out.len() >= limit {
                    break;
                }
            }
        }
        Ok(out)
    }

    pub fn latest(&self, id: &str) -> VxResult<Option<Value>> {
        Ok(self.list(id, 1)?.into_iter().next())
    }

    /// Changes when the folder does. Only stats files.
    pub fn signature(&self, id: &str) -> VxResult<String> {
        let stats = self.stats(&self.folder(id)?);
        Ok(format!(
            "{}:{}:{}",
            stats.len(),
            stats.first().map(|s| s.mtime_ns).unwrap_or(0),
            stats.iter().map(|s| s.size).sum::<u64>()
        ))
    }

    fn find(&self, id: &str, wanted: &Value) -> VxResult<(PathBuf, Stat)> {
        let w = match wanted.as_str() {
            Some(s) if s.len() == 24 && s.chars().all(|c| "0123456789abcdef".contains(c)) => s,
            _ => return Err(VxError::validation("Pick a screenshot from the list")),
        };
        let folder = self.folder(id)?;
        for s in self.stats(&folder) {
            if shot_id(&s.name) == w && self.checked(&folder, &s).is_some() {
                return Ok((safe_join(&folder, &s.name)?, s));
            }
        }
        Err(VxError::not_found("That screenshot is no longer there"))
    }

    pub fn file(&self, id: &str, wanted: &Value) -> VxResult<PathBuf> {
        Ok(self.find(id, wanted)?.0)
    }

    /// For the UI server: `<id>` or `<id>.thumb`, or None for anything else.
    pub fn served(&self, id: &str, token: &str) -> Option<PathBuf> {
        if let Some(t) = token.strip_suffix(".thumb") {
            let (_, s) = self.find(id, &json!(t)).ok()?;
            let thumb = self.thumb(id, &s)?;
            return (self.thumbs.is_some() && thumb.is_file()).then_some(thumb);
        }
        self.find(id, &json!(token)).ok().map(|f| f.0)
    }

    fn thumb(&self, instance_id: &str, s: &Stat) -> Option<PathBuf> {
        let key = hex::encode(Sha256::digest(
            format!("{}|{}|{}", s.name, s.mtime_ns, s.size).as_bytes(),
        ))[..32]
            .to_string();
        Some(
            self.thumbs
                .as_ref()?
                .join(instance_id)
                .join(format!("{key}.jpg")),
        )
    }

    /// The webview draws the small copy and this keeps it, after checking it like any other image.
    pub fn put_thumb(&self, id: &str, wanted: &Value, encoded: &Value) -> VxResult<bool> {
        if self.thumbs.is_none() {
            return Ok(false);
        }
        let (_, st) = self.find(id, wanted)?;
        let text = match encoded.as_str() {
            Some(s) if s.len() <= THUMB_MAX_TEXT => s,
            _ => return Err(VxError::validation("That thumbnail is too large")),
        };
        let raw = base64::engine::general_purpose::STANDARD
            .decode(text)
            .map_err(|_| VxError::validation("That thumbnail is damaged"))?;
        match parse_head(&raw[..raw.len().min(64 * 1024)]) {
            Some(("jpeg", w, h)) if w.max(h) <= THUMB_MAX_SIDE && raw.len() <= THUMB_MAX_BYTES => {}
            _ => return Err(VxError::validation("That thumbnail is not a small JPEG")),
        }
        vx_core::fsutil::write_bytes(&self.thumb(id, &st).unwrap(), &raw)?;
        Ok(true)
    }

    fn with_copy(path: PathBuf) -> Vec<PathBuf> {
        let name = path.file_name().unwrap().to_string_lossy().to_string();
        let (stem, suffix) = Self::split(&name);
        let copy = path.with_file_name(format!("{stem}{HDR_SUFFIX}{suffix}"));
        let link = std::fs::symlink_metadata(&copy).is_ok_and(|m| m.file_type().is_symlink());
        if !link && copy.is_file() {
            vec![path, copy]
        } else {
            vec![path]
        }
    }

    fn trash_all(&self, id: &str, paths: Vec<PathBuf>) -> VxResult<Vec<Value>> {
        paths
            .iter()
            .map(|p| {
                let label = p.file_name().unwrap().to_string_lossy().to_string();
                Ok(self.trash.put("screenshot", p, &label, id, None)?["id"].clone())
            })
            .collect()
    }

    /// To the trash, HDR copy included. Returns the trash ids (the UI offers Undo with them).
    pub fn delete(&self, id: &str, wanted: &Value) -> VxResult<Vec<Value>> {
        self.trash_all(id, Self::with_copy(self.file(id, wanted)?))
    }

    fn ids(v: &Value) -> VxResult<Vec<Value>> {
        match v.as_array() {
            Some(a) if !a.is_empty() && a.len() <= MAX_EXPORT => {
                let mut out: Vec<Value> = vec![];
                for x in a {
                    if !out.contains(x) {
                        out.push(x.clone())
                    }
                }
                Ok(out)
            }
            _ => Err(VxError::validation("Pick some screenshots first")),
        }
    }

    pub fn delete_many(&self, id: &str, ids: &Value) -> VxResult<Vec<Value>> {
        let mut paths = vec![];
        for i in Self::ids(ids)? {
            paths.extend(Self::with_copy(self.file(id, &i)?));
        }
        self.trash_all(id, paths)
    }

    /// Pictures are already compressed, so stored. Names are made safe, whatever the folder held.
    pub fn export_zip(&self, id: &str, ids: &Value, target: &Path) -> VxResult<usize> {
        let mut paths = vec![];
        for i in Self::ids(ids)? {
            paths.push(self.file(id, &i)?);
        }
        let part = target.with_file_name(format!(".shots-{:08x}.part", rand::random::<u32>()));
        let io = |e: std::io::Error| VxError::fs(e.to_string());
        let run = || -> VxResult<()> {
            let mut zf = zip::ZipWriter::new(std::fs::File::create(&part).map_err(io)?);
            let opts = zip::write::SimpleFileOptions::default()
                .compression_method(zip::CompressionMethod::Stored)
                .large_file(true);
            let mut used: HashSet<String> = HashSet::new();
            for p in &paths {
                let mut name =
                    clean_file_name(&p.file_name().unwrap().to_string_lossy(), "screenshot.png");
                let (stem, suffix) = Self::split(&name);
                let mut n = 1;
                while used.contains(&name) {
                    n += 1;
                    name = format!("{stem} ({n}){suffix}");
                }
                used.insert(name.clone());
                zf.start_file(name, opts).map_err(|e| io(e.into()))?;
                zf.write_all(&std::fs::read(p).map_err(io)?).map_err(io)?;
            }
            zf.finish().map_err(|e| io(e.into()))?;
            vx_core::fsutil::replace_file(&part, target).map_err(io)
        };
        let r = run();
        let _ = std::fs::remove_file(&part);
        r?;
        Ok(paths.len())
    }

    pub fn save_copy(&self, id: &str, wanted: &Value, target: &Path) -> VxResult<()> {
        let part = target.with_file_name(format!(
            ".{}.part",
            target.file_name().unwrap().to_string_lossy()
        ));
        let io = |e: std::io::Error| VxError::fs(e.to_string());
        std::fs::copy(self.file(id, wanted)?, &part).map_err(io)?;
        vx_core::fsutil::replace_file(&part, target).map_err(io)
    }
}
