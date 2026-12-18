//! services/config_backup.py: a zip of an instance's config folder, taken before its loader changes, before a reset and
//! before a restore. Names are `config-<local stamp>-<random>-<note>.zip`; the random part keeps two backups made in the
//! same second apart. A zip is written under a `.part` name and renamed only when complete, so a failed write never
//! counts toward `KEEP`.

use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use vx_core::security::{
    check_zip, extract_member, open_zip, safe_join, ZipLimits, MAX_MEMBER_BYTES,
};
use vx_core::{VxError, VxResult};

pub const KEEP: usize = 10;

/// Regular files under `dir`. Symlinks are skipped: a link loop in config/ would otherwise recurse forever, and a link
/// could pull files from outside the instance into the zip.
fn files_under(dir: &Path, out: &mut Vec<PathBuf>) {
    if let Ok(rd) = std::fs::read_dir(dir) {
        let mut v: Vec<_> = rd.flatten().collect();
        v.sort_by_key(|e| e.file_name());
        for e in v {
            let p = e.path();
            let Ok(meta) = std::fs::symlink_metadata(&p) else {
                continue;
            };
            let kind = meta.file_type();
            if kind.is_symlink() {
                continue;
            } else if kind.is_dir() {
                files_under(&p, out)
            } else if kind.is_file() {
                out.push(p)
            }
        }
    }
}

/// Eight random hex digits, for names that must not collide.
fn unique_suffix() -> String {
    format!("{:08x}", rand::random::<u32>())
}

/// Zip game_dir/config into instance_dir/backups. None when there is nothing to save.
pub fn backup_config(
    instance_dir: &Path,
    game_dir: &Path,
    note: &str,
) -> VxResult<Option<PathBuf>> {
    backup_config_keeping(instance_dir, game_dir, note, None)
}

/// Like `backup_config`, but the retention step never removes `keep`: a backup the caller is about to restore.
pub fn backup_config_keeping(
    instance_dir: &Path,
    game_dir: &Path,
    note: &str,
    keep: Option<&Path>,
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
    let io = |e: std::io::Error| VxError::fs(format!("Could not back up the config folder: {e}"));
    std::fs::create_dir_all(&folder).map_err(io)?;
    let name = format!("config-{}-{}-{safe}.zip", local_stamp(), unique_suffix());
    let target = folder.join(&name);
    let part = folder.join(format!("{name}.part"));
    if let Err(e) = write_zip(&part, game_dir, &files) {
        let _ = std::fs::remove_file(&part);
        return Err(e);
    }
    if let Err(e) = std::fs::rename(&part, &target) {
        let _ = std::fs::remove_file(&part);
        return Err(io(e));
    }
    prune(&folder, keep)?;
    Ok(Some(target))
}

fn write_zip(path: &Path, game_dir: &Path, files: &[PathBuf]) -> VxResult<()> {
    let io = |e: std::io::Error| VxError::fs(format!("Could not back up the config folder: {e}"));
    let file = std::fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(path)
        .map_err(io)?;
    let mut z = zip::ZipWriter::new(file);
    let opts = zip::write::SimpleFileOptions::default()
        .compression_method(zip::CompressionMethod::Deflated);
    for f in files {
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
    Ok(())
}

/// Keep the newest `KEEP` complete backups. `keep` takes one of those slots and is never removed.
fn prune(folder: &Path, keep: Option<&Path>) -> VxResult<()> {
    let io = |e: std::io::Error| VxError::fs(format!("Could not back up the config folder: {e}"));
    let mut old: Vec<PathBuf> = std::fs::read_dir(folder)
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
    let keep_name = keep.and_then(|k| k.file_name());
    let n = old.len().saturating_sub(KEEP);
    for p in old
        .into_iter()
        .filter(|p| p.file_name() != keep_name)
        .take(n)
    {
        let _ = std::fs::remove_file(p);
    }
    Ok(())
}

/// Put the config folder back from `archive`, a backup made by `backup_config`.
///
/// The zip is read into a staging folder first, so a bad archive leaves the current config untouched. Then the current
/// config is backed up, with `archive` protected from the retention step, and the staged copy is swapped in.
pub fn restore_config_from(instance_dir: &Path, game_dir: &Path, archive: &Path) -> VxResult<()> {
    let suffix = unique_suffix();
    let staging = game_dir.join(format!(".config-restore-{suffix}"));
    let result = stage_from_zip(archive, &staging).and_then(|_| {
        backup_config_keeping(instance_dir, game_dir, "before-restore", Some(archive))?;
        swap_in(game_dir, &staging, &suffix)
    });
    let _ = std::fs::remove_dir_all(&staging);
    result
}

/// Unpack the `config/` entries of `archive` into `staging/config`.
fn stage_from_zip(archive: &Path, staging: &Path) -> VxResult<()> {
    let mut zip = open_zip(archive)?;
    let members = check_zip(&mut zip, &ZipLimits::default())?;
    std::fs::create_dir_all(staging.join("config"))
        .map_err(|e| VxError::fs(format!("Could not unpack the backup: {e}")))?;
    for info in members {
        if info.raw_name.split('/').next() == Some("config") {
            extract_member(
                &mut zip,
                &info,
                &safe_join(staging, &info.raw_name)?,
                MAX_MEMBER_BYTES,
            )?;
        }
    }
    Ok(())
}

/// Move the current config aside, move `staging/config` into place, then drop the old one. Puts the old one back if
/// the move fails.
fn swap_in(game_dir: &Path, staging: &Path, suffix: &str) -> VxResult<()> {
    let cfg = game_dir.join("config");
    let old = game_dir.join(format!(".config-old-{suffix}"));
    let io = |e: std::io::Error| VxError::fs(format!("Could not restore the config folder: {e}"));
    let had_cfg = cfg.exists();
    if had_cfg {
        std::fs::rename(&cfg, &old).map_err(io)?;
    }
    if let Err(e) = std::fs::rename(staging.join("config"), &cfg) {
        if had_cfg {
            let _ = std::fs::rename(&old, &cfg);
        }
        return Err(io(e));
    }
    if had_cfg {
        let _ = std::fs::remove_dir_all(&old);
    }
    Ok(())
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

#[cfg(test)]
mod tests {
    use super::*;

    fn write_backup(path: &Path, files: &[(&str, &[u8])]) {
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        let mut z = zip::ZipWriter::new(std::fs::File::create(path).unwrap());
        let opts = zip::write::SimpleFileOptions::default();
        for (name, data) in files {
            z.start_file(*name, opts).unwrap();
            z.write_all(data).unwrap();
        }
        z.finish().unwrap();
    }

    fn zip_count(folder: &Path) -> usize {
        std::fs::read_dir(folder)
            .unwrap()
            .flatten()
            .filter(|e| e.file_name().to_string_lossy().ends_with(".zip"))
            .count()
    }

    /// An instance with a live config folder holding `now.cfg`.
    fn instance(dir: &Path) -> (PathBuf, PathBuf) {
        let inst = dir.join("inst");
        let game = inst.join("game");
        std::fs::create_dir_all(game.join("config")).unwrap();
        std::fs::write(game.join("config/now.cfg"), "current").unwrap();
        (inst, game)
    }

    // M1: restoring the oldest of KEEP backups used to prune that same backup during the safety backup, then fail.
    #[test]
    fn restoring_the_oldest_of_ten_backups_keeps_it_and_restores_it() {
        let dir = tempfile::tempdir().unwrap();
        let (inst, game) = instance(dir.path());
        let backups = inst.join("backups");
        let archive = backups.join("config-20200101-000000-reset.zip");
        write_backup(&archive, &[("config/old.cfg", b"restored")]);
        for i in 1..KEEP {
            write_backup(
                &backups.join(format!("config-20200101-00000{i}-reset.zip")),
                &[("config/x.cfg", b"x")],
            );
        }
        assert_eq!(zip_count(&backups), KEEP);

        restore_config_from(&inst, &game, &archive).unwrap();

        assert!(archive.is_file(), "the backup being restored was pruned");
        assert_eq!(
            std::fs::read_to_string(game.join("config/old.cfg")).unwrap(),
            "restored"
        );
        assert!(!game.join("config/now.cfg").exists());
        // the replaced config went into a new before-restore backup, and the folder still holds KEEP zips
        let names: Vec<String> = std::fs::read_dir(&backups)
            .unwrap()
            .flatten()
            .map(|e| e.file_name().to_string_lossy().into_owned())
            .collect();
        assert!(names.iter().any(|n| n.ends_with("-before-restore.zip")));
        assert_eq!(zip_count(&backups), KEEP);
        assert!(!names.iter().any(|n| n.starts_with(".config-")));
    }

    #[test]
    fn a_bad_archive_leaves_the_current_config_alone() {
        let dir = tempfile::tempdir().unwrap();
        let (inst, game) = instance(dir.path());
        let bad = inst.join("backups/config-20200101-000000-reset.zip");
        std::fs::create_dir_all(bad.parent().unwrap()).unwrap();
        std::fs::write(&bad, b"not a zip").unwrap();

        assert!(restore_config_from(&inst, &game, &bad).is_err());
        assert_eq!(
            std::fs::read_to_string(game.join("config/now.cfg")).unwrap(),
            "current"
        );
        let leftovers = std::fs::read_dir(&game)
            .unwrap()
            .flatten()
            .any(|e| e.file_name().to_string_lossy().starts_with(".config-"));
        assert!(!leftovers, "staging folder was left behind");
    }

    #[test]
    fn two_backups_in_the_same_second_both_survive() {
        let dir = tempfile::tempdir().unwrap();
        let (inst, game) = instance(dir.path());
        let a = backup_config(&inst, &game, "loader").unwrap().unwrap();
        let b = backup_config(&inst, &game, "loader").unwrap().unwrap();
        assert_ne!(a, b);
        assert_eq!(zip_count(&inst.join("backups")), 2);
    }

    #[cfg(unix)]
    #[test]
    fn symlinks_are_not_followed_or_archived() {
        let dir = tempfile::tempdir().unwrap();
        let (inst, game) = instance(dir.path());
        let cfg = game.join("config");
        std::os::unix::fs::symlink(&cfg, cfg.join("loop")).unwrap();
        std::os::unix::fs::symlink(dir.path(), cfg.join("outside")).unwrap();

        let made = backup_config(&inst, &game, "x").unwrap().unwrap();
        let z = zip::ZipArchive::new(std::fs::File::open(made).unwrap()).unwrap();
        let names: Vec<String> = z
            .file_names()
            .filter_map(Result::ok)
            .map(String::from)
            .collect();
        assert_eq!(names, vec!["config/now.cfg".to_string()]);
    }
}
