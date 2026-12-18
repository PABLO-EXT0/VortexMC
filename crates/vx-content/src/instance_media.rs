//! Cheap per-instance facts for the instance list: folder counts and a card image path, no file reads.

use serde_json::{json, Value};
use std::path::Path;
use std::time::SystemTime;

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
            let is_dir = e.file_type().ok()?.is_dir();
            if is_dir != directories {
                return None;
            }
            e.metadata().ok().map(|m| (e, m))
        })
        .collect()
}

fn newest<T>(items: impl Iterator<Item = (SystemTime, T)>) -> Option<T> {
    items.max_by_key(|(t, _)| *t).map(|(_, v)| v)
}

/// `world_count`, `screenshot_count` and `cover` (absolute path or null) for a game folder.
/// One `read_dir` each for `saves` and `screenshots`; any error counts as 0 / null.
pub fn media_facts(game_dir: &Path) -> Value {
    let shots: Vec<_> = entries(&game_dir.join("screenshots"), false, true);
    let worlds: Vec<_> = entries(&game_dir.join("saves"), true, false);
    let mtime = |m: &std::fs::Metadata| m.modified().unwrap_or(SystemTime::UNIX_EPOCH);
    // shortcut: world recency is the folder mtime, not level.dat's LastPlayed; upgrade if that proves too coarse
    let cover = newest(shots.iter().map(|(e, m)| (mtime(m), e.path()))).or_else(|| {
        let mut by_recent: Vec<_> = worlds.iter().map(|(e, m)| (mtime(m), e.path())).collect();
        by_recent.sort_by_key(|(t, _)| std::cmp::Reverse(*t));
        by_recent
            .into_iter()
            .map(|(_, p)| p.join("icon.png"))
            .find(|p| p.is_file())
    });
    json!({
        "world_count": worlds.len(),
        "screenshot_count": shots.len(),
        "cover": cover.map(|p| p.to_string_lossy().into_owned()),
    })
}
