//! Cheap per-instance facts for the instance list: folder counts and a card image path, no file reads.

use serde_json::{json, Value};
use std::path::{Path, PathBuf};
use std::time::SystemTime;
use vx_core::imagecheck::image_facts;

fn entries(
    dir: &Path,
    directories: bool,
    screenshots_only: bool,
) -> Vec<(std::fs::DirEntry, std::fs::Metadata)> {
    let Ok(rd) = std::fs::read_dir(dir) else {
        return Vec::new();
    };
    rd.flatten()
        .filter_map(|e| {
            if screenshots_only
                && !e
                    .path()
                    .extension()
                    .and_then(|x| x.to_str())
                    .is_some_and(|x| {
                        matches!(x.to_ascii_lowercase().as_str(), "png" | "jpg" | "jpeg")
                    })
            {
                return None;
            }
            let ft = e.file_type().ok()?;
            // links are never followed: they are not screenshots or worlds here
            if ft.is_symlink() || ft.is_dir() != directories {
                return None;
            }
            e.metadata().ok().map(|m| (e, m))
        })
        .collect()
}

/// A world is a folder in saves/ with its own level.dat (a plain file, not a link) and no leading dot.
fn is_world(p: &Path, name: &str) -> bool {
    !name.starts_with('.')
        && std::fs::symlink_metadata(p.join("level.dat")).is_ok_and(|m| m.is_file())
}

/// A card cover is never smaller than this: a thumbnail-sized picture looks blurred when the card stretches it.
pub const MIN_COVER_WIDTH: u32 = 480;

/// The image is a real PNG or JPEG by its bytes, as wide as a card needs (the byte check is the one the screenshots
/// list uses; no pixels are read).
fn cover_image(path: &Path, size: u64) -> bool {
    let want = match path.extension().and_then(|x| x.to_str()) {
        Some(x) if x.eq_ignore_ascii_case("png") => "png",
        _ => "jpeg",
    };
    image_facts(path, Some(size)).is_some_and(|f| f.kind == want && f.width >= MIN_COVER_WIDTH)
}

/// `world_count`, `screenshot_count` and `cover` (absolute path or null) for a game folder. The cover is the newest
/// screenshot that is a real picture at least `MIN_COVER_WIDTH` wide; there is no fallback to world icons.
/// One `read_dir` each for `saves` and `screenshots`; any error counts as 0 / null.
pub fn media_facts(game_dir: &Path) -> Value {
    let shots: Vec<_> = entries(&game_dir.join("screenshots"), false, true);
    let worlds: Vec<_> = entries(&game_dir.join("saves"), true, false)
        .into_iter()
        .filter(|(e, _)| is_world(&e.path(), &e.file_name().to_string_lossy()))
        .collect();
    let mtime = |m: &std::fs::Metadata| m.modified().unwrap_or(SystemTime::UNIX_EPOCH);
    let mut by_recent: Vec<(SystemTime, PathBuf, u64)> = shots
        .iter()
        .map(|(e, m)| (mtime(m), e.path(), m.len()))
        .collect();
    by_recent.sort_by_key(|(t, _, _)| std::cmp::Reverse(*t));
    let cover = by_recent
        .into_iter()
        .find(|(_, p, size)| cover_image(p, *size))
        .map(|(_, p, _)| p);
    json!({
        "world_count": worlds.len(),
        "screenshot_count": shots.len(),
        "cover": cover.map(|p| p.to_string_lossy().into_owned()),
    })
}
