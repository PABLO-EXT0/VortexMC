//! services/config_backup.py: a zip of an instance's config folder, taken before its loader changes.

use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use vx_core::{VxError, VxResult};

pub const KEEP: usize = 10;

fn files_under(dir: &Path, out: &mut Vec<PathBuf>) {
    if let Ok(rd) = std::fs::read_dir(dir) {
        let mut v: Vec<_> = rd.flatten().collect();
        v.sort_by_key(|e| e.file_name());
        for e in v {
            let p = e.path();
            if p.is_dir() {
                files_under(&p, out)
            } else if p.is_file() {
                out.push(p)
            }
        }
    }
}

/// Zip game_dir/config into instance_dir/backups. None when there is nothing to save.
pub fn backup_config(
    instance_dir: &Path,
    game_dir: &Path,
    note: &str,
) -> VxResult<Option<PathBuf>> {
    let config = game_dir.join("config");
    let mut files = vec![];
    if config.is_dir() {
        files_under(&config, &mut files)
    }
    if files.is_empty() {
        return Ok(None);
    }
    let folder = instance_dir.join("backups");
    let safe: String = note
        .chars()
        .map(|c| {
            if c.is_alphanumeric() || "-._".contains(c) {
                c
            } else {
                '_'
            }
        })
        .take(60)
        .collect();
    let target = folder.join(format!("config-{}-{safe}.zip", local_stamp()));
    let io = |e: std::io::Error| VxError::fs(format!("Could not back up the config folder: {e}"));
    std::fs::create_dir_all(&folder).map_err(io)?;
    let mut z = zip::ZipWriter::new(std::fs::File::create(&target).map_err(io)?);
    let opts = zip::write::SimpleFileOptions::default()
        .compression_method(zip::CompressionMethod::Deflated);
    for f in &files {
        let rel = f
            .strip_prefix(game_dir)
            .unwrap()
            .to_string_lossy()
            .replace('\\', "/");
        let mut data = vec![];
        std::fs::File::open(f)
            .and_then(|mut h| h.read_to_end(&mut data))
            .map_err(io)?;
        z.start_file(rel, opts).map_err(|e| io(e.into()))?;
        z.write_all(&data).map_err(io)?;
    }
    z.finish().map_err(|e| io(e.into()))?;
    let mut old: Vec<_> = std::fs::read_dir(&folder)
        .map_err(io)?
        .flatten()
        .map(|e| e.path())
        .filter(|p| {
            p.file_name().is_some_and(|n| {
                let n = n.to_string_lossy();
                n.starts_with("config-") && n.ends_with(".zip")
            })
        })
        .collect();
    old.sort();
    let n = old.len().saturating_sub(KEEP);
    for p in old.into_iter().take(n) {
        let _ = std::fs::remove_file(p);
    }
    Ok(Some(target))
}

pub fn local_stamp() -> String {
    let t = time::OffsetDateTime::now_local().unwrap_or_else(|_| time::OffsetDateTime::now_utc());
    format!(
        "{:04}{:02}{:02}-{:02}{:02}{:02}",
        t.year(),
        u8::from(t.month()),
        t.day(),
        t.hour(),
        t.minute(),
        t.second()
    )
}
