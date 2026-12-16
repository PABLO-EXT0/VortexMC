//! Built-in wallpaper rotation. The persisted anchor is a civil day, so DST and restarts
//! do not shorten a scene's turn. No user background is overwritten when a scene is pinned.
use serde_json::Value;

pub const NAMES: [&str; 4] = [
    "Sakura Valley",
    "Aurora Village",
    "Sunflower Fields",
    "Coral Cove",
];
pub fn selected(ui: &Value, day: i64) -> Option<usize> {
    if crate::layouts::layout_of(ui) != "vortex"
        || matches!(ui["theme"].as_str(), Some("high-contrast" | "amoled"))
        || !ui["bg_image"].as_str().unwrap_or_default().is_empty()
    {
        return None;
    }
    let start = ui["wallpaper_index"].as_i64().unwrap_or_default();
    let delta = match ui["wallpaper_mode"].as_str()? {
        "daily" => day - ui["wallpaper_epoch"].as_i64().unwrap_or(day),
        "fixed" => 0,
        _ => return None,
    };
    Some((start + delta).rem_euclid(NAMES.len() as i64) as usize)
}

#[cfg(feature = "gui")]
pub fn decode(i: usize) -> Option<crate::glass::Pixels> {
    const FILES: [&[u8]; NAMES.len()] = [
        include_bytes!("../assets/scenes/01.jpg"),
        include_bytes!("../assets/scenes/02.jpg"),
        include_bytes!("../assets/scenes/03.jpg"),
        include_bytes!("../assets/scenes/04.jpg"),
    ];
    let img = image::load_from_memory(FILES.get(i)?).ok()?.into_rgba8();
    Some(crate::glass::Pixels {
        w: img.width() as usize,
        h: img.height() as usize,
        data: img.into_raw(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    #[test]
    fn rotation_wraps_and_respects_user_choices() {
        let mut ui = json!({"wallpaper_mode":"daily", "wallpaper_epoch": 100, "wallpaper_index":0});
        for (day, index) in [(99, 3), (100, 0), (101, 1), (102, 2), (103, 3), (104, 0)] {
            assert_eq!(selected(&ui, day), Some(index));
        }
        let reloaded = serde_json::from_str(&ui.to_string()).unwrap();
        assert_eq!(selected(&reloaded, 102), Some(2));
        ui["wallpaper_mode"] = json!("fixed");
        assert_eq!(selected(&ui, 102), Some(0));
        ui["bg_image"] = json!("abcdef1234567890.png");
        assert_eq!(selected(&ui, 102), None);
        ui["bg_image"] = json!("");
        ui["layout"] = json!("critlayout");
        assert_eq!(selected(&ui, 102), None);
    }

    #[test]
    fn an_unsaved_profile_moves_to_the_next_scene_tomorrow() {
        let ui = &vx_core::config::DEFAULTS["ui"];
        let today = selected(ui, 2_461_000).unwrap();
        assert_eq!(selected(ui, 2_461_001), Some((today + 1) % NAMES.len()));
    }
}
