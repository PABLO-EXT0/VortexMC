//! Which island an instance or a server gets. The choice follows its name and loader, so it never changes by itself,
//! and instances in one library avoid sharing a design while there are unused ones.
use crate::islands::{BIG, SERVERS};
use std::collections::HashMap;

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

/// What an instance's island is chosen from.
#[derive(Clone, Copy, Debug, Default)]
pub struct Row<'a> {
    pub id: &'a str,
    pub name: &'a str,
    pub loader: &'a str,
    /// When it was made, in seconds.
    pub created: f64,
    /// The id of the instance it is a copy of, or empty.
    pub copied_from: &'a str,
}

/// Picks for a whole library, in the order of `rows`. A copy looks like the instance it comes from.
pub fn library(rows: &[Row]) -> Vec<Pick> {
    // Oldest first, so adding an instance does not change the others.
    let mut order: Vec<usize> = (0..rows.len()).collect();
    order.sort_by(|a, b| {
        let (a, b) = (&rows[*a], &rows[*b]);
        a.created.total_cmp(&b.created).then_with(|| a.id.cmp(b.id))
    });
    let mut done: HashMap<&str, Pick> = HashMap::new();
    let mut used = [0u32; BIG.len()];
    let mut picks = vec![(BIG[0], 0); rows.len()];
    for i in order {
        let Row {
            id,
            name,
            loader,
            copied_from,
            ..
        } = rows[i];
        if let Some(same) = done.get(copied_from).copied() {
            picks[i] = same;
            done.insert(id, same);
            continue;
        }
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
        done.insert(id, picks[i]);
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

    fn row<'a>(id: &'a str, name: &'a str, loader: &'a str) -> Row<'a> {
        Row {
            id,
            name,
            loader,
            ..Row::default()
        }
    }

    #[test]
    fn a_copy_looks_like_its_source_and_a_new_instance_changes_no_other() {
        let mut rows = vec![
            row("m", "Nether Rush", "Quilt"),
            row("z", "Tower", "Fabric"),
        ];
        rows[0].created = 1.0;
        rows[1].created = 2.0;
        let before = library(&rows);
        // Both ids sort first; the copy has a name of its own.
        for (id, name, from, created) in [("a", "Other", "z", 3.0), ("b", "Copy again", "a", 4.0)] {
            rows.push(Row {
                created,
                copied_from: from,
                ..row(id, name, "Fabric")
            });
        }
        rows.push(Row {
            created: 5.0,
            ..row("c", "Fresh", "Fabric")
        });
        let after = library(&rows);
        assert_eq!(after[..2], before[..]);
        assert_eq!((after[2], after[3]), (before[1], before[1]));
        assert!(!after[..4].contains(&after[4]));
    }

    #[test]
    fn names_choose_a_fitting_island_and_a_library_does_not_repeat() {
        let rows = [
            row("a", "Nether Rush", "Quilt"),
            row("b", "Polar Night", "Horizon"),
            row("c", "Nether Two", "Fabric"),
            row("d", "Plain", "Vanilla"),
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
        let rows: Vec<_> = ids.iter().map(|id| row(id, id, "Fabric")).collect();
        let picks = library(&rows);
        let mut unique = picks.clone();
        unique.sort_unstable();
        unique.dedup();
        assert_eq!(unique.len(), 25);
        assert_eq!(library(&rows), picks);
    }
}
