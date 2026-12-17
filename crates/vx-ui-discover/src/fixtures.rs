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
        ready_results(horizon)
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
    let names: &[&str] = if horizon {
        &[
            "Terrain Tools",
            "Light Meter",
            "Map Markers",
            "Inventory Search",
            "Zoom",
            "Chunk Viewer",
            "Block Overlay",
            "Quick Sort",
            "Biome Compass",
            "Craft Helper",
            "HUD Tools",
            "World Clock",
            "Better Fog",
            "Frame Monitor",
            "Native Core",
        ]
    } else {
        &[
            "Sodium",
            "Iris Shaders",
            "AppleSkin",
            "Lithium",
            "Jade",
            "Modern Menu",
            "FerriteCore",
            "Waystones",
            "Cloth Config",
            "Entity Culling",
            "Nature's Compass",
            "Continuity",
            "BetterF3",
            "Mouse Tweaks",
            "Fabric API",
        ]
    };
    SearchResults {
        categories: vec![],
        items: names
            .iter()
            .enumerate()
            .map(|(i, name)| ResultItem {
                id: format!("fixture-{i}"),
                source: if horizon { "horizon" } else { "curseforge" }.into(),
                title: (*name).into(),
                author: if horizon {
                    String::new()
                } else {
                    "Example author".into()
                },
                category: "Performance".into(),
                relative_updated: if horizon { "Updated 2h ago" } else { "2h ago" }.into(),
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
    fn default_fixture_installs_to_better_adventures() {
        assert_eq!(
            fixture_state("default").unwrap().instance,
            "Better Adventures"
        );
    }
}
