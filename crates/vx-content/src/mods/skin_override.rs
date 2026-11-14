//! skin_override.py: a skin-loading mod in an instance wins over the launcher's skin: launcher skin only when no such mod is on.

use super::meta::read_mod;
use std::path::Path;

/// Mod ids (from fabric.mod.json / quilt.mod.json / mods.toml, never file names) of mods that load the player's skin themselves.
pub const SKIN_MOD_IDS: [&str; 3] = ["customskinloader", "skinport", "offlineskins"];

/// The name of an enabled skin-loading mod in `game_dir/mods`, else None. A `.jar.disabled` file is off, so it does not count.
pub fn skin_mod_in(game_dir: &Path) -> Option<String> {
    let mut jars: Vec<_> = std::fs::read_dir(game_dir.join("mods"))
        .ok()?
        .flatten()
        .map(|e| e.path())
        .filter(|p| {
            p.is_file()
                && p.file_name()
                    .is_some_and(|n| n.to_string_lossy().to_lowercase().ends_with(".jar"))
        })
        .collect();
    jars.sort();
    for jar in jars {
        let meta = read_mod(&jar);
        for m in meta["variants"]
            .as_object()
            .into_iter()
            .flat_map(|v| v.values())
        {
            let hit = m["ids"]
                .as_array()
                .into_iter()
                .flatten()
                .filter_map(|i| i.as_str())
                .any(|i| SKIN_MOD_IDS.contains(&i.to_lowercase().as_str()));
            if hit {
                return Some(
                    m["name"]
                        .as_str()
                        .filter(|n| !n.is_empty())
                        .or(m["id"].as_str())
                        .unwrap_or("")
                        .to_string(),
                );
            }
        }
    }
    None
}
