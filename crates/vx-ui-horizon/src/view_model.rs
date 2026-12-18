use serde_json::Value;

#[derive(Clone, Debug, Default, PartialEq)]
pub struct SetupStep {
    pub complete: bool,
    pub current: bool,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct InstanceRow {
    pub id: String,
    pub name: String,
    pub version: String,
    pub build: String,
    pub cover_path: String,
    pub ready: bool,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct BuildRow {
    pub id: String,
    pub name: String,
    pub version: String,
    pub in_use: bool,
    /// Installed bytes, when included by the bridge build record or its per-build map.
    pub size: String,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct DiskRow {
    pub label: String,
    pub value: String,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct HorizonViewModel {
    pub setup: [SetupStep; 4],
    pub next_step: String,
    pub update_label: String,
    pub update_available: bool,
    pub instances: Vec<InstanceRow>,
    pub builds: Vec<BuildRow>,
    pub disk: Vec<DiskRow>,
    pub error: String,
    pub loading: bool,
}

/// Maps the exact bridge results to display data. Arrays are newest-first as supplied by the backend.
pub fn from_bridge_data(
    status: &Value,
    setup: &Value,
    instance_result: &Value,
    storage: &Value,
) -> HorizonViewModel {
    let next = setup["next"].as_str().unwrap_or("player").to_string();
    let complete =
        ["player", "tools", "prepared", "played"].map(|key| setup[key].as_bool().unwrap_or(false));
    let steps = ["player", "tools", "prepare", "play"];
    let setup_steps = std::array::from_fn(|i| SetupStep {
        complete: complete[i],
        current: next == steps[i],
    });
    let prepared_builds: Vec<String> = status["builds"]
        .as_array()
        .into_iter()
        .flatten()
        .filter(|build| build["prepared"] == true)
        .filter_map(|build| build["id"].as_str().map(str::to_owned))
        .collect();
    let horizons: Vec<&Value> = instance_result["instances"]
        .as_array()
        .into_iter()
        .flatten()
        .filter(|row| row["type"].as_str() == Some("horizon"))
        .collect();
    let instances: Vec<InstanceRow> = horizons
        .iter()
        .take(3)
        .map(|row| InstanceRow {
            id: string(row, "id"),
            name: row["name"]
                .as_str()
                .unwrap_or("Horizon instance")
                .to_string(),
            version: row["mc_version"]
                .as_str()
                .or_else(|| row["version"].as_str())
                .or_else(|| row["minecraft_version"].as_str())
                .unwrap_or("—")
                .to_string(),
            build: row["horizon_subtitle"]
                .as_str()
                .filter(|s| !s.is_empty())
                .or_else(|| row["horizon_build"].as_str())
                .unwrap_or("Horizon")
                .to_string(),
            cover_path: row["cover"].as_str().unwrap_or("").to_string(),
            ready: row["state"].as_str() == Some("ready")
                || row["horizon_build"]
                    .as_str()
                    .is_some_and(|id| prepared_builds.iter().any(|build| build == id)),
        })
        .collect();
    let used: Vec<String> = horizons
        .iter()
        .filter_map(|row| row["horizon_build"].as_str().map(str::to_owned))
        .collect();
    let builds: Vec<BuildRow> = status["builds"]
        .as_array()
        .into_iter()
        .flatten()
        .map(|row| {
            let id = string(row, "id");
            let bytes = row["size_bytes"]
                .as_u64()
                .or_else(|| row["size"].as_u64())
                .or_else(|| storage["horizon_parts"]["build_sizes"][&id].as_u64());
            BuildRow {
                name: row["title"]
                    .as_str()
                    .or_else(|| row["name"].as_str())
                    .unwrap_or(&id)
                    .to_string(),
                version: row["minecraft"].as_str().unwrap_or("—").to_string(),
                in_use: row["prepared"] == true && used.iter().any(|build| build == &id),
                id,
                size: bytes.map(format_bytes).unwrap_or_default(),
            }
        })
        .collect();
    let parts = &storage["horizon_parts"];
    let instance_bytes: u64 = storage["instances"]
        .as_array()
        .into_iter()
        .flatten()
        .filter(|row| row["horizon"] == true)
        .filter_map(|row| row["size"].as_u64())
        .sum();
    let disk = vec![
        DiskRow {
            label: "Builds".into(),
            value: format_bytes(parts["builds"].as_u64().unwrap_or(0)),
        },
        DiskRow {
            label: "Tools".into(),
            value: format_bytes(parts["tools"].as_u64().unwrap_or(0)),
        },
        DiskRow {
            label: "Server".into(),
            value: format_bytes(parts["server"].as_u64().unwrap_or(0)),
        },
        DiskRow {
            label: "Horizon instances".into(),
            value: format_bytes(instance_bytes),
        },
        DiskRow {
            label: "Free on disk".into(),
            value: storage["free"]
                .as_u64()
                .map(format_bytes)
                .unwrap_or_else(|| "—".into()),
        },
    ];
    HorizonViewModel {
        setup: setup_steps,
        next_step: next,
        update_label: "Check for new build".into(),
        update_available: false,
        instances,
        builds,
        disk,
        error: String::new(),
        loading: false,
    }
}

fn string(value: &Value, key: &str) -> String {
    value[key].as_str().unwrap_or("").to_string()
}

pub fn format_bytes(bytes: u64) -> String {
    const MB: u64 = 1024 * 1024;
    const GB: u64 = MB * 1024;
    if bytes >= GB {
        format!("{:.1} GB", bytes as f64 / GB as f64)
    } else if bytes >= MB {
        format!("{} MB", (bytes + MB / 2) / MB)
    } else {
        format!("{} KB", (bytes + 512) / 1024)
    }
}

/// Cover for the screenshot fixture: the lakeside still from the settings wallpaper assets, as in mockup 25.
const MOCKUP_COVER: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../vx-ui-slint/ui/pages/settings/assets/lakeside.jpg"
);

pub(crate) fn fixture(state: &str) -> Option<HorizonViewModel> {
    let default = HorizonViewModel {
        setup: [
            SetupStep {
                complete: true,
                current: false,
            },
            SetupStep {
                complete: true,
                current: false,
            },
            SetupStep {
                complete: true,
                current: false,
            },
            SetupStep {
                complete: false,
                current: true,
            },
        ],
        next_step: "play".into(),
        update_label: "Check for new build".into(),
        update_available: false,
        instances: vec![InstanceRow {
            id: "northstar".into(),
            name: "Northstar".into(),
            version: "1.21.4".into(),
            build: "Nightly 184".into(),
            cover_path: MOCKUP_COVER.into(),
            ready: true,
        }],
        builds: [
            ("Nightly 184", "1.21.4", true),
            ("Nightly 179", "1.21.4", false),
            ("Nightly 161", "1.21.1", false),
        ]
        .into_iter()
        .map(|(name, version, in_use)| BuildRow {
            id: name.to_lowercase().replace(' ', "-"),
            name: name.into(),
            version: version.into(),
            in_use,
            size: match name {
                "Nightly 179" => "1.1 GB".into(),
                "Nightly 161" => "980 MB".into(),
                _ => String::new(),
            },
        })
        .collect(),
        disk: [
            ("Builds", "3.2 GB"),
            ("Tools", "1.8 GB"),
            ("Server", "628 MB"),
            ("Horizon instances", "12.4 GB"),
            ("Free on disk", "286 GB"),
        ]
        .into_iter()
        .map(|(label, value)| DiskRow {
            label: label.into(),
            value: value.into(),
        })
        .collect(),
        error: String::new(),
        loading: false,
    };
    match state {
        "default" | "mockup-windows" | "mockup-linux" => Some(default),
        "empty" => Some(HorizonViewModel {
            instances: vec![],
            builds: vec![],
            ..default
        }),
        "loading" => Some(HorizonViewModel {
            loading: true,
            update_label: "Loading Horizon…".into(),
            ..default
        }),
        "error" => Some(HorizonViewModel {
            error: "Could not load Horizon data. Try again.".into(),
            ..default
        }),
        "20-builds" => Some(HorizonViewModel {
            builds: (1..=20)
                .map(|n| BuildRow {
                    id: format!("nightly-{n}"),
                    name: format!("Nightly {n}"),
                    version: "1.21.4".into(),
                    in_use: n == 20,
                    size: String::new(),
                })
                .collect(),
            ..default
        }),
        "update-available" => Some(HorizonViewModel {
            update_label: "Install Nightly 185".into(),
            update_available: true,
            ..default
        }),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn setup_order_is_read_from_backend_and_current_step_is_marked() {
        let setup =
            json!({"player":true,"tools":true,"prepared":false,"played":false,"next":"prepare"});
        let vm = from_bridge_data(
            &json!({"builds":[]}),
            &setup,
            &json!({"instances":[]}),
            &json!({}),
        );
        assert!(vm.setup[0].complete);
        assert!(vm.setup[2].current);
        assert!(!vm.setup[3].current);
    }

    #[test]
    fn filters_instances_and_limits_the_preview_to_three() {
        let rows = (0..5).map(|n| json!({"id":n.to_string(),"name":format!("H{n}"),"type":"horizon","version":"1.21.4"})).chain([json!({"type":"vanilla"})]).collect::<Vec<_>>();
        let vm = from_bridge_data(
            &json!({"builds":[]}),
            &json!({"next":"done"}),
            &json!({"instances":rows}),
            &json!({}),
        );
        assert_eq!(vm.instances.len(), 3);
    }

    #[test]
    fn formats_disk_sizes_at_megabyte_and_gigabyte_boundaries() {
        assert_eq!(format_bytes(1024 * 1024), "1 MB");
        assert_eq!(format_bytes(1536 * 1024), "2 MB");
        assert_eq!(format_bytes(3 * 1024 * 1024 * 1024), "3.0 GB");
    }

    #[test]
    fn reads_available_per_build_sizes_without_reusing_aggregate_totals() {
        let vm = from_bridge_data(
            &json!({"builds":[
                {"id":"a","title":"A","minecraft":"1.21.4","size_bytes":1073741824},
                {"id":"b","title":"B","minecraft":"1.21.4"}
            ]}),
            &json!({"next":"done"}),
            &json!({"instances":[]}),
            &json!({"horizon_parts":{"builds":2147483648_u64,"build_sizes":{"b":524288000}}}),
        );
        assert_eq!(vm.builds[0].size, "1.0 GB");
        assert_eq!(vm.builds[1].size, "500 MB");
    }
}
