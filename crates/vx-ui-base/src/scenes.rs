//! Built-in wallpaper rotation. The persisted anchor is a civil day, so DST and restarts
//! do not shorten a scene's turn. No user background is overwritten when a scene is pinned.
use serde_json::Value;

pub const NAMES: [&str; 4] = [
    "Sakura Valley",
    "Aurora Village",
    "Sunflower Fields",
    "Coral Cove",
];
/// A stored custom picture stays referenced while a Vortex scene is active.
pub fn custom_active(ui: &Value) -> bool {
    !ui["bg_image"].as_str().unwrap_or_default().is_empty()
        && (crate::layouts::layout_of(ui) != "vortex"
            || ui["wallpaper_custom"].as_bool().unwrap_or(true))
}

/// The local civil day number (days since 1970-01-01 in the local zone; UTC where the zone is unknown).
pub fn local_day() -> i64 {
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_secs() as i64);
    (now + local_offset(now)).div_euclid(86400)
}

/// Seconds until the next local midnight (at least 1).
pub fn secs_to_midnight() -> u64 {
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_secs() as i64);
    (86400 - (now + local_offset(now)).rem_euclid(86400)).max(1) as u64
}

pub fn selected(ui: &Value, day: i64) -> Option<usize> {
    if crate::layouts::layout_of(ui) != "vortex"
        || matches!(ui["theme"].as_str(), Some("high-contrast" | "amoled"))
        || custom_active(ui)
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
        include_bytes!("../../vx-ui/assets/scenes/01.jpg"),
        include_bytes!("../../vx-ui/assets/scenes/02.jpg"),
        include_bytes!("../../vx-ui/assets/scenes/03.jpg"),
        include_bytes!("../../vx-ui/assets/scenes/04.jpg"),
    ];
    let img = image::load_from_memory(FILES.get(i)?).ok()?.into_rgba8();
    Some(crate::glass::Pixels {
        w: img.width() as usize,
        h: img.height() as usize,
        data: img.into_raw(),
    })
}

/// The local zone's offset from UTC in seconds (Unix: `localtime_r`; elsewhere 0).
pub fn local_offset(now: i64) -> i64 {
    #[cfg(unix)]
    {
        // SAFETY: `localtime_r` writes only into the `tm` we pass and reads the plain integer `now`.
        unsafe {
            let t: libc::time_t = now as libc::time_t;
            let mut tm: libc::tm = std::mem::zeroed();
            if libc::localtime_r(&t, &mut tm).is_null() {
                return 0;
            }
            tm.tm_gmtoff as i64
        }
    }
    #[cfg(not(unix))]
    {
        let _ = now;
        0
    }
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
    fn switching_scenes_preserves_the_custom_picture() {
        let mut ui = json!({
            "layout": "vortex", "wallpaper_mode": "fixed", "wallpaper_index": 1,
            "bg_image": "abcdef1234567890.png", "wallpaper_custom": true
        });
        assert!(custom_active(&ui));
        assert_eq!(selected(&ui, 100), None);
        ui["wallpaper_custom"] = json!(false);
        assert!(!custom_active(&ui));
        assert_eq!(selected(&ui, 100), Some(1));
        assert_eq!(ui["bg_image"], "abcdef1234567890.png");
        ui["wallpaper_mode"] = json!("off");
        assert_eq!(selected(&ui, 100), None);
        assert!(!custom_active(&ui));
        ui["layout"] = json!("critlayout");
        assert!(
            custom_active(&ui),
            "other layouts retain their custom picture"
        );
        ui["layout"] = json!("vortex");
        ui["wallpaper_custom"] = json!(true);
        assert!(custom_active(&ui));
        assert_eq!(selected(&ui, 100), None);
    }

    #[test]
    fn an_unsaved_profile_moves_to_the_next_scene_tomorrow() {
        let ui = &vx_core::config::DEFAULTS["ui"];
        let today = selected(ui, 2_461_000).unwrap();
        assert_eq!(selected(ui, 2_461_001), Some((today + 1) % NAMES.len()));
    }
}
