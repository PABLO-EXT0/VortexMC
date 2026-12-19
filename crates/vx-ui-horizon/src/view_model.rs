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

/// The dedicated server's line on the page: its real state, the offline warning and which buttons apply.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ServerPanel {
    pub label: String,
    pub offline: bool,
    pub can_start: bool,
    pub can_stop: bool,
    /// starting or stopping: the page re-reads until the state settles
    pub transitional: bool,
    /// Installed and set up: the setup sheet can be used to change the server settings.
    pub configured: bool,
    /// The setup sheet may be submitted: not running, or not set up yet.
    pub can_setup: bool,
    /// The console can show logs and accept commands.
    pub can_console: bool,
    /// World name shown in the setup sheet.
    pub world: String,
    /// Port shown in the setup sheet.
    pub port: String,
    /// "Players join at localhost:port" with the LAN address when one is found. Empty until the server is set up.
    pub address: String,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct HorizonViewModel {
    pub server: ServerPanel,
    pub setup: [SetupStep; 4],
    pub next_step: String,
    pub update_label: String,
    pub update_available: bool,
    pub instances: Vec<InstanceRow>,
    pub builds: Vec<BuildRow>,
    pub disk: Vec<DiskRow>,
    /// Horizon's share of the disk (builds, tools, server and instances over that plus free space), 0 to 1.
    pub disk_used_fraction: f32,
    pub error: String,
    pub loading: bool,
}

/// Maps `horizon_server_status` to the server line. Only what upstream and the launcher report is shown.
pub fn server_panel(server: &Value) -> ServerPanel {
    let available = server["available"] == true;
    let configured = server["configured"] == true;
    let state = server["state"].as_str().unwrap_or("stopped");
    let label = if !available {
        "Install Horizon first"
    } else if !configured {
        "Not set up yet"
    } else {
        match state {
            "running" => "Running",
            "starting" => "Starting…",
            "stopping" => "Stopping…",
            "crashed" => "Crashed",
            _ => "Stopped",
        }
    };
    let ready = available && configured;
    let address = if ready {
        join_text(&server["join"])
    } else {
        String::new()
    };
    ServerPanel {
        label: label.into(),
        offline: ready && server["offline"] == true,
        can_start: ready && matches!(state, "stopped" | "crashed"),
        can_stop: ready && state == "running",
        transitional: ready && matches!(state, "starting" | "stopping"),
        configured: ready,
        can_setup: available && (!configured || matches!(state, "stopped" | "crashed")),
        can_console: ready,
        world: server["world"].as_str().unwrap_or("world").to_string(),
        port: server["port"]
            .as_u64()
            .map_or_else(|| "25565".to_string(), |port| port.to_string()),
        address,
    }
}

/// "Players join at localhost:25570 · LAN 192.168.1.5:25570", from the bridge's `join` (empty when it is missing).
fn join_text(join: &Value) -> String {
    let Some(local) = join["address"].as_str() else {
        return String::new();
    };
    let mut text = format!("Players join at {local}");
    if let Some(lan) = join["lan"]
        .as_array()
        .and_then(|a| a.first())
        .and_then(Value::as_str)
    {
        text.push_str(&format!(" · LAN {lan}"));
    }
    text
}

/// Maps the exact bridge results to display data. Arrays are newest-first as supplied by the backend.
pub fn from_bridge_data(
    status: &Value,
    setup: &Value,
    instance_result: &Value,
    storage: &Value,
) -> HorizonViewModel {
    let next = setup["next"].as_str().unwrap_or("player").to_string();
    // Steps run in order: a step only counts as done once every step before it is done.
    let raw =
        ["player", "tools", "prepared", "played"].map(|key| setup[key].as_bool().unwrap_or(false));
    let mut complete = [false; 4];
    for i in 0..4 {
        complete[i] = raw[i] && (0..i).all(|prev| complete[prev]);
    }
    let current_index = complete.iter().position(|done| !done);
    let setup_steps = std::array::from_fn(|i| SetupStep {
        complete: complete[i],
        current: current_index == Some(i),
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
            build: [
                row["horizon_subtitle"].as_str(),
                row["horizon_build"].as_str(),
            ]
            .into_iter()
            .flatten()
            .find(|s| !s.is_empty())
            .unwrap_or("")
            .to_string(),
            cover_path: row["cover"].as_str().unwrap_or("").to_string(),
            // the build the instance really runs: an empty pin means the newest one (BE-HZN-07)
            ready: row["state"].as_str() == Some("ready")
                || status["instance_builds"][&string(row, "id")]
                    .as_str()
                    .is_some_and(|id| prepared_builds.iter().any(|build| build == id)),
        })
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
                in_use: row["prepared"] == true
                    && row["used_by"]
                        .as_array()
                        .is_some_and(|users| !users.is_empty()),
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
    let horizon_bytes: u64 = [
        parts["builds"].as_u64(),
        parts["tools"].as_u64(),
        parts["server"].as_u64(),
    ]
    .into_iter()
    .flatten()
    .sum::<u64>()
        + instance_bytes;
    let disk_used_fraction = match storage["free"].as_u64() {
        Some(free) if horizon_bytes + free > 0 => {
            horizon_bytes as f32 / (horizon_bytes + free) as f32
        }
        _ => 0.0,
    };
    let disk = vec![
        DiskRow {
            label: "Builds".into(),
            value: disk_size(parts["builds"].as_u64()),
        },
        DiskRow {
            label: "Tools".into(),
            value: disk_size(parts["tools"].as_u64()),
        },
        DiskRow {
            label: "Server".into(),
            value: disk_size(parts["server"].as_u64()),
        },
        DiskRow {
            label: "Horizon instances".into(),
            value: disk_size(Some(instance_bytes)),
        },
        DiskRow {
            label: "Free on disk".into(),
            value: storage["free"]
                .as_u64()
                .map(format_bytes)
                .unwrap_or_else(|| "—".into()),
        },
    ];
    // With no build installed the main action installs one instead of checking for updates.
    let no_builds = builds.is_empty();
    HorizonViewModel {
        server: ServerPanel::default(),
        setup: setup_steps,
        next_step: next,
        update_label: if no_builds {
            "Install build"
        } else {
            "Check for new build"
        }
        .into(),
        update_available: no_builds,
        instances,
        builds,
        disk,
        disk_used_fraction,
        error: String::new(),
        loading: false,
    }
}

fn string(value: &Value, key: &str) -> String {
    value[key].as_str().unwrap_or("").to_string()
}

/// Disk rows show a dash for an unknown or empty folder instead of "0 KB".
fn disk_size(bytes: Option<u64>) -> String {
    match bytes {
        Some(0) | None => "—".into(),
        Some(n) => format_bytes(n),
    }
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
        server: ServerPanel {
            label: "Stopped".into(),
            can_start: true,
            ..ServerPanel::default()
        },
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
        disk_used_fraction: 0.06,
        error: String::new(),
        loading: false,
    };
    match state {
        "default" | "mockup-windows" | "mockup-linux" => Some(default),
        "empty" => Some(HorizonViewModel {
            instances: vec![],
            builds: vec![],
            update_label: "Install build".into(),
            update_available: true,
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
    fn the_server_line_follows_the_real_state_and_warns_about_offline_mode() {
        let up = json!({"available":true,"configured":true,"state":"running","offline":true});
        let panel = server_panel(&up);
        assert_eq!(panel.label, "Running");
        assert!(panel.offline && panel.can_stop && !panel.can_start && !panel.transitional);

        let starting =
            server_panel(&json!({"available":true,"configured":true,"state":"starting"}));
        assert_eq!(starting.label, "Starting…");
        assert!(starting.transitional && !starting.can_start && !starting.can_stop);

        let crashed = server_panel(&json!({"available":true,"configured":true,"state":"crashed"}));
        assert_eq!(crashed.label, "Crashed");
        assert!(crashed.can_start && !crashed.offline);

        let stopped = server_panel(
            &json!({"available":true,"configured":true,"state":"stopped","offline":false}),
        );
        assert_eq!(stopped.label, "Stopped");
        assert!(stopped.can_start && !stopped.can_stop && !stopped.offline);

        let unset = server_panel(
            &json!({"available":true,"configured":false,"state":"stopped","offline":true}),
        );
        assert_eq!(unset.label, "Not set up yet");
        assert!(!unset.can_start && !unset.offline);
        assert!(unset.can_setup && !unset.can_console && !unset.configured);

        let running = server_panel(
            &json!({"available":true,"configured":true,"state":"running","world":"survival","port":25570}),
        );
        assert!(!running.can_setup && running.can_console && running.configured);
        assert_eq!(
            (running.world.as_str(), running.port.as_str()),
            ("survival", "25570")
        );

        assert_eq!(
            server_panel(&json!({"available":false})).label,
            "Install Horizon first"
        );
    }

    #[test]
    fn the_server_line_shows_the_join_address_once_set_up() {
        let set_up = server_panel(&json!({
            "available": true, "configured": true, "state": "running", "port": 25570,
            "join": {"address": "localhost:25570", "lan": ["192.168.1.5:25570"]},
        }));
        assert_eq!(
            set_up.address,
            "Players join at localhost:25570 · LAN 192.168.1.5:25570"
        );
        let no_lan = server_panel(&json!({
            "available": true, "configured": true, "state": "stopped",
            "join": {"address": "localhost:25565", "lan": []},
        }));
        assert_eq!(no_lan.address, "Players join at localhost:25565");
        let unset = server_panel(&json!({"available": true, "configured": false, "join": null}));
        assert_eq!(unset.address, "");
    }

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
    fn a_later_step_is_not_done_while_an_earlier_one_is_pending() {
        let setup =
            json!({"player":true,"tools":false,"prepared":false,"played":true,"next":"tools"});
        let vm = from_bridge_data(
            &json!({"builds":[]}),
            &setup,
            &json!({"instances":[]}),
            &json!({}),
        );
        assert!(vm.setup[0].complete);
        assert!(!vm.setup[3].complete);
        assert!(vm.setup[1].current);
        assert_eq!(vm.update_label, "Install build");
        assert!(vm.update_available);
    }

    #[test]
    fn a_missing_build_name_leaves_no_empty_separator() {
        let vm = from_bridge_data(
            &json!({"builds":[]}),
            &json!({"next":"done"}),
            &json!({"instances":[{"id":"h","name":"H","type":"horizon","mc_version":"1.21.4","horizon_build":""}]}),
            &json!({}),
        );
        assert_eq!(vm.instances[0].build, "");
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
    fn disk_use_is_horizon_bytes_over_horizon_bytes_plus_free_space() {
        let storage = json!({
            "horizon_parts": {"builds": 1000, "tools": 500, "server": 500},
            "instances": [{"horizon": true, "size": 1000}],
            "free": 2000,
        });
        let vm = from_bridge_data(&json!({}), &json!({}), &json!({}), &storage);
        assert!((vm.disk_used_fraction - 0.6).abs() < 1e-6);
        let no_free = from_bridge_data(&json!({}), &json!({}), &json!({}), &json!({}));
        assert_eq!(no_free.disk_used_fraction, 0.0);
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
