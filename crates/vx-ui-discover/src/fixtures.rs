use crate::{ResultItem, ResultState, SearchResults};

/// Screenshot-only page state. Never used outside the screenshot harness.
#[derive(Clone, Debug, PartialEq)]
pub struct Fixture {
    pub state: ResultState,
    pub results: SearchResults,
    /// The instance shown in "Install to" and the compatibility line.
    pub instance: &'static str,
}

pub fn screenshot_states() -> &'static [&'static str] {
    &[
        "default",
        "empty",
        "loading",
        "error",
        "no-horizon",
        "09-discover",
        "10-discover-content",
        "11-discover-loader",
        "12-discover-minecraft",
        "13-discover-category",
        "14-discover-source",
        "15-discover-sort-by",
        "16-discover-horizon",
        "55-discover-modpack-review",
        "end-of-results",
    ]
}

/// Page state for a named screenshot. Mockup 09 ("09-discover") shows Better Adventures selected.
pub fn fixture_state(name: &str) -> Option<Fixture> {
    if !screenshot_states().contains(&name) {
        return None;
    }
    let state = match name {
        "loading" => ResultState::Loading,
        "error" => ResultState::Error,
        "empty" => ResultState::Empty,
        "no-horizon" => ResultState::NoHorizonInstance,
        _ => ResultState::Ready,
    };
    let horizon = name == "16-discover-horizon";
    let results = if state == ResultState::Ready {
        let mut results = ready_results(horizon);
        if name == "end-of-results" {
            // The last cards of the loaded list sit above the fold: "Load more" and "Showing 6 of 45" follow them.
            results.items.truncate(6);
        }
        results
    } else {
        SearchResults::default()
    };
    let instance = if horizon {
        "Northstar"
    } else {
        "Better Adventures"
    };
    Some(Fixture {
        state,
        results,
        instance,
    })
}

/// Result rows for a named screenshot. None for states that have no rows.
pub fn fixture_data(state: &str) -> Option<SearchResults> {
    fixture_state(state)
        .filter(|f| f.state == ResultState::Ready)
        .map(|f| f.results)
}

fn ready_results(horizon: bool) -> SearchResults {
    // Mockup 09 (CurseForge) and 16 (Horizon) rows: name, author, category, updated.
    let rows: &[(&str, &str, &str, &str)] = if horizon {
        &[
            ("Terrain Tools", "", "", "2h"),
            ("Light Meter", "", "", "5h"),
            ("Map Markers", "", "", "1d"),
            ("Inventory Search", "", "", "3d"),
            ("Zoom", "", "", "6d"),
            ("Chunk Viewer", "", "", "2h"),
            ("Block Overlay", "", "", "5h"),
            ("Quick Sort", "", "", "1d"),
            ("Biome Compass", "", "", "3d"),
            ("Craft Helper", "", "", "6d"),
            ("HUD Tools", "", "", "2h"),
            ("World Clock", "", "", "5h"),
            ("Better Fog", "", "", "1d"),
            ("Frame Monitor", "", "", "3d"),
            ("Native Core", "", "", "6d"),
        ]
    } else {
        &[
            ("Sodium", "CaffeineMC", "Performance", "2h"),
            ("Iris Shaders", "IrisShaders", "Shaders", "5h"),
            ("AppleSkin", "squeek502", "Food HUD", "1d"),
            ("Lithium", "CaffeineMC", "Performance", "3d"),
            ("Jade", "Snownee", "Block info", "6d"),
            ("Mod Menu", "TerraformersMC", "Interface", "2h"),
            ("FerriteCore", "malte0811", "Performance", "5h"),
            ("Waystones", "BlayTheNinth", "Travel", "1d"),
            ("Cloth Config", "shedaniel", "Library", "3d"),
            ("Entity Culling", "tr7zw", "Rendering", "6d"),
            ("Nature’s Compass", "Chaosyr", "Exploration", "2h"),
            ("Continuity", "Pepper_Bell", "Textures", "5h"),
            ("BetterF3", "cominixo", "Interface", "1d"),
            ("Mouse Tweaks", "YaLTeR", "Inventory", "3d"),
            ("Fabric API", "FabricMC", "Library", "6d"),
        ]
    };
    SearchResults {
        categories: vec![],
        items: rows
            .iter()
            .enumerate()
            .map(|(i, (name, author, category, updated))| ResultItem {
                id: format!("fixture-{i}"),
                source: if horizon { "horizon" } else { "curseforge" }.into(),
                title: (*name).into(),
                author: (*author).into(),
                category: (*category).into(),
                relative_updated: if horizon {
                    format!("Updated {updated} ago")
                } else {
                    format!("{updated} ago")
                },
                summary: String::new(),
                downloads: 100_000,
                compatible: Some(true),
                installed: false,
                can_install: true,
                icon: String::new(),
            })
            .collect(),
        has_more: true,
        total: 45,
        failed_sources: vec![],
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_screenshot_state_has_a_fixture() {
        for name in screenshot_states() {
            assert!(fixture_state(name).is_some(), "{name} has no fixture");
        }
    }

    #[test]
    fn only_ready_states_carry_rows() {
        assert_eq!(fixture_state("error").unwrap().state, ResultState::Error);
        assert_eq!(
            fixture_state("no-horizon").unwrap().state,
            ResultState::NoHorizonInstance
        );
        assert!(fixture_state("error").unwrap().results.items.is_empty());
        assert!(!fixture_state("default").unwrap().results.items.is_empty());
        assert!(fixture_data("loading").is_none());
        assert!(fixture_data("default").is_some());
    }

    #[test]
    fn end_of_results_fixture_shows_a_short_page_with_more_to_load() {
        let f = fixture_state("end-of-results").unwrap();
        assert_eq!(f.state, ResultState::Ready);
        assert_eq!(f.results.items.len(), 6);
        assert!(f.results.has_more);
        assert_eq!(f.results.total, 45);
    }

    #[test]
    fn default_fixture_installs_to_better_adventures() {
        assert_eq!(
            fixture_state("default").unwrap().instance,
            "Better Adventures"
        );
    }
}
