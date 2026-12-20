//! Screenshot fixtures for the instance tabs. Production loading never reads these.

use super::*;

/// Data fixture names are stable identifiers consumed by screenshot rendering.
pub fn screenshot_states() -> &'static [&'static str] {
    &[
        "default",
        "empty",
        "loading",
        "error",
        "31-northstar-worlds",
        "32-northstar-screenshots",
        "33-northstar-servers",
        "34-northstar-backups",
        "35-northstar-diagnostics",
        "36-northstar-settings",
        "50-northstar-ignored-warnings",
    ]
}

/// Screenshot-only fixtures. Production loading never calls this function.
pub fn fixture(state: &str) -> Option<TabData> {
    let mut data = TabData::default();
    match state {
        "loading" => {
            data.loading = true;
            return Some(data);
        }
        "error" => {
            data.error = Some("Could not load this instance data.".into());
            return Some(data);
        }
        "empty" => return Some(data),
        "31-northstar-worlds" => {
            data.rows = rows(&[
                (
                    "Lake house",
                    "12 min ago   /   Survival",
                    "bundled:lakeside",
                ),
                (
                    "East ridge",
                    "Yesterday   /   Survival",
                    "bundled:cherry-dusk",
                ),
                (
                    "The orchard",
                    "3 days ago   /   Survival",
                    "bundled:tropical-cove",
                ),
            ])
        }
        "32-northstar-screenshots" => {
            data.rows = rows(&[
                (
                    "Capture  128",
                    "12 min ago   /   1920 × 1080",
                    "bundled:lakeside",
                ),
                (
                    "Capture  127",
                    "Yesterday   /   1920 × 1080",
                    "bundled:cherry-dusk",
                ),
                (
                    "Capture  126",
                    "3 days ago   /   1920 × 1080",
                    "bundled:tropical-cove",
                ),
            ])
        }
        "33-northstar-servers" => {
            data.rows = rows(&[
                (
                    "Lake house SMP",
                    "12 min ago   /   Multiplayer",
                    "bundled:lakeside",
                ),
                (
                    "East ridge SMP",
                    "Yesterday   /   Multiplayer",
                    "bundled:cherry-dusk",
                ),
                (
                    "The orchard SMP",
                    "3 days ago   /   Multiplayer",
                    "bundled:tropical-cove",
                ),
            ])
        }
        "34-northstar-backups" => {
            data.rows = rows(&[
                (
                    "Lake house backup",
                    "12 min ago   /   1.2 GB",
                    "bundled:lakeside",
                ),
                (
                    "East ridge backup",
                    "Yesterday   /   1.2 GB",
                    "bundled:cherry-dusk",
                ),
                (
                    "The orchard backup",
                    "3 days ago   /   1.2 GB",
                    "bundled:tropical-cove",
                ),
            ]);
            data.rows[0].auto = true;
            data.rows[2].auto = true;
        }
        "35-northstar-diagnostics" | "50-northstar-ignored-warnings" => {
            data.diagnostics.summary = "1 warning".into();
            data.diagnostics.findings = rows(&[(
                "Map Markers targets Minecraft 1.21.1",
                "Northstar runs 1.21.4. Keep this mod disabled until a compatible update is available.",
                "",
            )]);
            data.diagnostics.ignored = rows(&[(
                "Duplicate resource pack",
                "Two copies of Soft Leaves were found.",
                "",
            )]);
            data.diagnostics.last_check = "12 min ago".into();
        }
        "36-northstar-settings" => {
            data.settings = Settings {
                name: "Northstar".into(),
                memory_mb: 6144,
                java_path: String::new(),
                jvm_args: String::new(),
                width: 1280,
                height: 720,
                appearance_preset: String::new(),
                ..Default::default()
            }
        }
        "default" => return Some(data),
        _ => return None,
    }
    Some(data)
}

/// Fixture rows: title, detail line and a `bundled:` thumbnail key (or "" for none).
fn rows(items: &[(&str, &str, &str)]) -> Vec<Row> {
    items
        .iter()
        .map(|(title, detail, thumb)| Row {
            id: (*title).into(),
            title: (*title).into(),
            detail: (*detail).into(),
            timestamp: 0,
            thumb: (*thumb).into(),
            auto: false,
            motd: Vec::new(),
            badge: String::new(),
        })
        .collect()
}
