//! Which island an instance or a server gets. The choice follows its name and loader, so it never changes by itself,
//! and instances in one library avoid sharing a design while there are unused ones.
use crate::islands::{BIG, SERVERS};

/// Words in a name that point at a design.
const HINTS: [(&str, &[&str]); 10] = [
    (
        "netherrush",
        &[
            "nether", "hell", "lava", "inferno", "blaze", "fire", "ember",
        ],
    ),
    (
        "polarnight",
        &["snow", "ice", "frost", "winter", "polar", "arctic", "cold"],
    ),
    (
        "redstonelab",
        &[
            "redstone", "tech", "factory", "create", "lab", "test", "dev", "machine", "engineer",
        ],
    ),
    (
        "wildisles",
        &[
            "isle", "island", "beach", "ocean", "sea", "tropic", "jungle", "pirate", "cove",
        ],
    ),
    (
        "deepend",
        &[
            "deep", "cave", "mine", "dungeon", "dark", "horror", "abyss", "under",
        ],
    ),
    (
        "oldschool",
        &[
            "old", "classic", "retro", "castle", "medieval", "rpg", "beta", "legacy", "pvp",
        ],
    ),
    (
        "endgarden",
        &["end", "sky", "void", "space", "astral", "dimension"],
    ),
    (
        "autumn",
        &[
            "autumn", "fall", "farm", "harvest", "valley", "village", "windmill", "cozy",
        ],
    ),
    (
        "meadowcraft",
        &[
            "meadow", "vanilla", "survival", "home", "garden", "cottage", "lake", "smp",
        ],
    ),
    (
        "northstar",
        &[
            "star",
            "magic",
            "arcane",
            "fantasy",
            "crystal",
            "wizard",
            "adventure",
        ],
    ),
];

/// An island design and its variant (see `islands::build`), written `name` or `name~variant`.
pub type Pick = (&'static str, u32);

fn sum(text: &str) -> usize {
    text.bytes().fold(7usize, |h, b| {
        h.wrapping_mul(31).wrapping_add(usize::from(b))
    })
}

fn preferred(name: &str, loader: &str) -> &'static str {
    let name = name.to_lowercase();
    let hinted = HINTS
        .iter()
        .find(|(_, words)| words.iter().any(|w| name.contains(w)));
    if let Some((design, _)) = hinted {
        return design;
    }
    match loader.to_lowercase().as_str() {
        "vanilla" => "meadowcraft",
        "horizon" => "polarnight",
        _ => BIG[sum(&name) % BIG.len()],
    }
}

/// Picks for a whole library. `rows` are `(id, name, loader)`; the answer is in the same order.
pub fn library(rows: &[(&str, &str, &str)]) -> Vec<Pick> {
    // Oldest id first, so adding an instance does not move the others.
    let mut order: Vec<usize> = (0..rows.len()).collect();
    order.sort_by_key(|i| rows[*i].0);
    let mut used = [0u32; BIG.len()];
    let mut picks = vec![(BIG[0], 0); rows.len()];
    for i in order {
        let (_, name, loader) = rows[i];
        let want = preferred(name, loader);
        let wanted = BIG.iter().position(|b| *b == want).unwrap_or(0);
        let least = used.iter().copied().min().unwrap_or(0);
        let slot = if used[wanted] == least {
            wanted
        } else {
            let start = sum(name) % BIG.len();
            (0..BIG.len())
                .map(|k| (start + k) % BIG.len())
                .find(|k| used[*k] == least)
                .unwrap_or(wanted)
        };
        picks[i] = (BIG[slot], used[slot]);
        used[slot] += 1;
    }
    picks
}

/// The small island of a saved or hosted server.
pub fn server(name: &str) -> &'static str {
    SERVERS[sum(name) % SERVERS.len()]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_choose_a_fitting_island_and_a_library_does_not_repeat() {
        let rows = [
            ("a", "Nether Rush", "Quilt"),
            ("b", "Polar Night", "Horizon"),
            ("c", "Nether Two", "Fabric"),
            ("d", "Plain", "Vanilla"),
        ];
        let picks = library(&rows);
        assert_eq!(picks[0].0, "netherrush");
        assert_eq!(picks[1].0, "polarnight");
        let mut names: Vec<_> = picks.iter().map(|p| p.0).collect();
        names.sort_unstable();
        names.dedup();
        assert_eq!(names.len(), 4, "{picks:?}");
    }

    #[test]
    fn a_big_library_repeats_designs_as_new_variants() {
        let ids: Vec<String> = (0..25).map(|i| format!("i{i:02}")).collect();
        let rows: Vec<_> = ids
            .iter()
            .map(|id| (id.as_str(), id.as_str(), "Fabric"))
            .collect();
        let picks = library(&rows);
        let mut unique = picks.clone();
        unique.sort_unstable();
        unique.dedup();
        assert_eq!(unique.len(), 25);
        assert_eq!(library(&rows), picks);
    }
}
