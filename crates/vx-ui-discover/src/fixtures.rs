use crate::{DiscoverViewModel, Filters, ResultItem, SearchResults};

pub fn screenshot_states() -> &'static [&'static str] {
    &[
        "default",
        "empty",
        "loading",
        "error",
        "10-content",
        "11-loader",
        "12-minecraft",
        "13-category",
        "14-source",
        "15-sort-by",
        "16-horizon",
    ]
}
pub fn fixture_data(state: &str) -> Option<SearchResults> {
    if matches!(state, "loading" | "error" | "empty") {
        return Some(SearchResults::default());
    }
    if !screenshot_states().contains(&state) {
        return None;
    }
    let horizon = state == "16-horizon";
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
    Some(SearchResults {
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
    })
}

/// Bridges page searches to the view's UI-thread callback. `begin` invalidates older replies.
