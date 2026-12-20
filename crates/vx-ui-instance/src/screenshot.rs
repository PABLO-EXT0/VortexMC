use crate::{ContentItem, InstanceViewModel, PageStatus};

const STATES: &[&str] = &[
    "default",
    "empty",
    "loading",
    "error",
    "26-northstar-overview",
    "27-northstar-mods",
    "28-northstar-resource-packs",
    "29-northstar-shaders",
    "30-northstar-build-profile",
    "54-northstar-mod-information",
];

pub fn screenshot_states() -> &'static [&'static str] {
    STATES
}

/// UI state that a named screenshot needs on top of the model.
#[derive(Clone, Debug, PartialEq)]
pub struct Fixture {
    pub model: InstanceViewModel,
    pub selected_tab: &'static str,
    pub content_tab: &'static str,
    /// "list" or "mod-information".
    pub detail_mode: &'static str,
    pub profile_menu_open: bool,
    /// The mod shown in the mod-information panel, when that state is open.
    pub mod_detail: Option<ContentItem>,
}

/// Fixed sample content is isolated to screenshot support and never used by the live controller.
pub fn load_fixture(state: &str) -> Option<Fixture> {
    let (selected_tab, content_tab, detail_mode, profile_menu_open) = match state {
        "default" | "26-northstar-overview" | "empty" | "loading" | "error" => {
            ("overview", "mods", "list", false)
        }
        "27-northstar-mods" => ("content", "mods", "list", false),
        "28-northstar-resource-packs" => ("content", "resource-packs", "list", false),
        "29-northstar-shaders" => ("content", "shaders", "list", false),
        "30-northstar-build-profile" => ("content", "mods", "list", true),
        "54-northstar-mod-information" => ("content", "mods", "mod-information", false),
        _ => return None,
    };
    let mut model = sample_model();
    match state {
        "empty" => {
            model.mods.clear();
            model.resource_packs.clear();
            model.shaders.clear();
            model.status = PageStatus::Empty;
        }
        "loading" => model.status = PageStatus::Loading,
        "error" => {
            model.status = PageStatus::Failed;
            model.health_title = "Could not load instance".into();
        }
        _ => {}
    }
    let mod_detail = (detail_mode == "mod-information").then(|| model.mods[0].clone());
    Some(Fixture {
        model,
        selected_tab,
        content_tab,
        detail_mode,
        profile_menu_open,
        mod_detail,
    })
}

fn sample_model() -> InstanceViewModel {
    InstanceViewModel {
        instance_id: "fixture-northstar".into(),
        name: "Northstar".into(),
        subtitle: "Horizon   /   1.21.4".into(),
        cover: "bundled:lakeside".into(),
        instance_type: "horizon".into(),
        horizon_channel: "nightly".into(),
        minecraft_version: "1.21.4".into(),
        loader: "Horizon".into(),
        loader_id: "horizon".into(),
        playtime: "84h 12m".into(),
        sessions: "46".into(),
        worlds: "3".into(),
        screenshots: "128".into(),
        last_played: "12 min ago".into(),
        state: "stopped".into(),
        downloading: false,
        busy_task: None,
        base_build: "Nightly 184".into(),
        build_profile: "Performance".into(),
        health_title: "1 warning".into(),
        health_detail: "One mod targets a different game version.".into(),
        health_tone: "warning".into(),
        health_finding_id: "fixture-finding".into(),
        java_options: String::new(),
        appearance_preset: String::new(),
        mods: fixture_mods(),
        resource_packs: vec![
            item("Soft Leaves", "soft-leaves.zip", "1.4.2", "1.21.4", true),
            item("Clear Water", "clear-water.zip", "2.0.1", "1.21.4", true),
            item("Autumn Birch", "autumn-birch.zip", "1.8.0", "1.21.1", false),
        ],
        shaders: vec![
            item("Warm Light", "warm-light.zip", "1.4.2", "1.21.4", true),
            item("Evening Mist", "evening-mist.zip", "2.0.1", "1.21.4", true),
            item("Alpine Sky", "alpine-sky.zip", "1.8.0", "1.21.1", false),
        ],
        status: PageStatus::Ready,
    }
}

/// Thirty mods, so the tile grid shows more rows than fit at once. Each leaves `icon_path` empty
/// so the shots render distinct color-coded letter badges instead of cloned wallpapers.
fn fixture_mods() -> Vec<ContentItem> {
    const NAMES: [&str; 30] = [
        "Terrain Tools",
        "Light Meter",
        "Map Markers",
        "Shader Loader",
        "Biome Atlas",
        "Chest Sorter",
        "Crafting Tweaks",
        "Damage Numbers",
        "Ender Storage",
        "Fast Furnace",
        "Glow Berries",
        "Hunger Ticker",
        "Inventory Plus",
        "Journey Map",
        "Key Bindings Pro",
        "Lantern Lights",
        "Mob Health Bars",
        "Night Vision Lite",
        "Ore Radar",
        "Particle Dust",
        "Quick Trade",
        "Redstone Clock",
        "Sky Islands",
        "Torch Timer",
        "Unicode Fixes",
        "Villager Names",
        "Wither Warning",
        "XP Orbs",
        "Yield Guide",
        "Zoom Plus",
    ];
    NAMES
        .iter()
        .enumerate()
        .map(|(i, name)| {
            let file = format!("{}-{}.jar", name.to_lowercase().replace(' ', "-"), i);
            let game = if i % 6 == 5 { "1.21.1" } else { "1.21.4" };
            item(
                name,
                &file,
                &format!("{}.{}.{}", 1 + i % 3, i % 9, i % 5),
                game,
                i % 7 != 3,
            )
        })
        .collect()
}

fn item(name: &str, file: &str, version: &str, game: &str, enabled: bool) -> ContentItem {
    ContentItem {
        id: file.into(),
        file: file.into(),
        name: name.into(),
        version: version.into(),
        game_version: game.into(),
        enabled,
        icon: String::new(),
        icon_path: String::new(),
        ..Default::default()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fixture_mods_leave_icon_path_empty_for_letter_badges() {
        let fixture = load_fixture("27-northstar-mods").expect("fixture loads");
        assert!(!fixture.model.mods.is_empty());
        assert!(fixture
            .model
            .mods
            .iter()
            .all(|item| item.icon_path.is_empty()));
    }
}
