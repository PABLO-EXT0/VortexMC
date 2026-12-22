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
    /// The build this instance runs on ("" when it has none yet).
    pub build_id: String,
    /// The title of that build, or its id when the build is not in the list.
    pub build_title: String,
    /// A Native instance: its build is changed by building its mods again.
    pub native: bool,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct BuildRow {
    pub id: String,
    pub name: String,
    pub version: String,
    /// Used by an instance or the server, or still played by one until its mods are built again.
    pub in_use: bool,
    /// Installed bytes, when included by the bridge build record or its per-build map.
    pub size: String,
    /// "Used by Horizon 26.3 and the Horizon server", "Not used by any instance", and the like.
    pub used_by: String,
    pub prepared: bool,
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

/// Names in a sentence: "A", "A and B", "A, B and C".
fn names_sentence(names: &[String]) -> String {
    match names {
        [] => String::new(),
        [one] => one.clone(),
        [init @ .., last] => format!("{} and {last}", init.join(", ")),
    }
}

/// The bridge names the Horizon server "The Horizon server"; in a sentence it reads "the Horizon server".
fn sentence_label(label: &str) -> String {
    if label == "The Horizon server" {
        "the Horizon server".into()
    } else {
        label.into()
    }
}

/// Who uses a build, in one line: its users, then who still plays it, joined with ". ".
pub fn used_by_text(users: &[String], played: &[String]) -> String {
    let mut parts = Vec::new();
    if !users.is_empty() {
        parts.push(format!("Used by {}", names_sentence(users)));
    }
    if !played.is_empty() {
        let (verb, its) = if played.len() == 1 {
            ("still plays this", "its")
        } else {
            ("still play this", "their")
        };
        parts.push(format!(
            "{} {verb} until you build {its} mods again",
            names_sentence(played)
        ));
    }
    if parts.is_empty() {
        "Not used by any instance".into()
    } else {
        parts.join(". ")
    }
}

/// The labels under `key` of a bridge build record, as they read in a sentence.
fn labels(row: &Value, key: &str) -> Vec<String> {
    row[key]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(Value::as_str)
        .map(sentence_label)
        .collect()
}

/// The build the page speaks of: the first instance's own build, else the newest (the first row).
pub fn base_build(vm: &HorizonViewModel) -> Option<&BuildRow> {
    vm.instances
        .first()
        .and_then(|i| vm.builds.iter().find(|b| b.id == i.build_id))
        .or(vm.builds.first())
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
            let users = labels(row, "used_by");
            let played = labels(row, "played_by");
            BuildRow {
                name: row["title"]
                    .as_str()
                    .or_else(|| row["name"].as_str())
                    .unwrap_or(&id)
                    .to_string(),
                version: row["minecraft"].as_str().unwrap_or("—").to_string(),
                in_use: !users.is_empty() || !played.is_empty(),
                used_by: used_by_text(&users, &played),
                prepared: row["prepared"] == true,
                id,
                size: bytes.map(format_bytes).unwrap_or_default(),
            }
        })
        .collect();
    let horizons: Vec<&Value> = instance_result["instances"]
        .as_array()
        .into_iter()
        .flatten()
        .filter(|row| row["type"].as_str() == Some("horizon"))
        .collect();
    let instances: Vec<InstanceRow> = horizons
        .iter()
        .map(|row| {
            let id = string(row, "id");
            // the build the instance really runs: an empty pin means the newest one (BE-HZN-07)
            let build_id = status["instance_builds"][&id]
                .as_str()
                .unwrap_or("")
                .to_string();
            let build_title = builds
                .iter()
                .find(|b| b.id == build_id)
                .map_or_else(|| build_id.clone(), |b| b.name.clone());
            InstanceRow {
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
                ready: row["state"].as_str() == Some("ready")
                    || prepared_builds.contains(&build_id),
                native: row["horizon_channel"].as_str() == Some("native"),
                build_title,
                build_id,
                id,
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

/// A fixture build: its users and players are labels as the bridge gives them (the server is "the Horizon server").
fn fixture_build(
    id: &str,
    name: &str,
    version: &str,
    users: &[&str],
    prepared: bool,
    size: &str,
) -> BuildRow {
    let users: Vec<String> = users.iter().map(|u| u.to_string()).collect();
    BuildRow {
        id: id.into(),
        name: name.into(),
        version: version.into(),
        in_use: !users.is_empty(),
        used_by: used_by_text(&users, &[]),
        prepared,
        size: size.into(),
    }
}

fn fixture_instance(id: &str, name: &str, build_id: &str, build_title: &str) -> InstanceRow {
    InstanceRow {
        id: id.into(),
        name: name.into(),
        version: "1.21.4".into(),
        build: build_title.into(),
        cover_path: MOCKUP_COVER.into(),
        ready: true,
        build_id: build_id.into(),
        build_title: build_title.into(),
        native: false,
    }
}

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
        instances: vec![fixture_instance(
            "northstar",
            "Northstar",
            "nightly-184",
            "Nightly 184",
        )],
        builds: vec![
            fixture_build(
                "nightly-184",
                "Nightly 184",
                "1.21.4",
                &["Northstar"],
                true,
                "",
            ),
            fixture_build(
                "nightly-179",
                "Nightly 179",
                "1.21.4",
                &["the Horizon server"],
                true,
                "1.1 GB",
            ),
            fixture_build("nightly-161", "Nightly 161", "1.21.1", &[], false, "980 MB"),
        ],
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
        "two-instances" => Some(HorizonViewModel {
            instances: vec![
                fixture_instance("horizon-26-3", "Horizon 26.3", "nightly-184", "Nightly 184"),
                fixture_instance("horizon-26-4", "Horizon 26.4", "nightly-179", "Nightly 179"),
            ],
            builds: vec![
                fixture_build(
                    "nightly-184",
                    "Nightly 184",
                    "1.21.4",
                    &["Horizon 26.3"],
                    true,
                    "",
                ),
                fixture_build(
                    "nightly-179",
                    "Nightly 179",
                    "1.21.4",
                    &["Horizon 26.4", "the Horizon server"],
                    true,
                    "1.1 GB",
                ),
                fixture_build("nightly-161", "Nightly 161", "1.21.1", &[], false, "980 MB"),
            ],
            ..default
        }),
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
                .map(|n| {
                    let users: &[&str] = if n == 20 { &["Northstar"] } else { &[] };
                    fixture_build(
                        &format!("nightly-{n}"),
                        &format!("Nightly {n}"),
                        "1.21.4",
                        users,
                        n == 20,
                        "",
                    )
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
mod tests;
