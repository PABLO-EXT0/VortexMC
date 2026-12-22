//! Screenshot fixtures for the Servers page (tour only). Production loading never reads these.

use crate::model::{Kind, ServerRow, State};
use serde_json::{json, Value};

/// The tour states (`Servers@<state>`). The list states show the cards; `detail` opens the first server.
pub const SCREENSHOT_STATES: &[&str] = &["empty", "two-servers", "running", "detail"];

/// One tour state: the rows, the server whose detail opens (if any), and its console lines.
#[derive(Clone, Debug)]
pub struct Fixture {
    pub rows: Vec<ServerRow>,
    pub selected: Option<String>,
    pub console: Vec<Value>,
}

/// The fixture for a tour state; None for any other state (the page then loads from the bridge).
pub fn screenshot(state: &str) -> Option<Fixture> {
    match state {
        "empty" => Some(Fixture {
            rows: Vec::new(),
            selected: None,
            console: Vec::new(),
        }),
        "two-servers" => Some(Fixture {
            rows: vec![paper_stopped(), vanilla_stopped()],
            selected: None,
            console: Vec::new(),
        }),
        "running" => Some(Fixture {
            rows: vec![vanilla_running(), paper_stopped(), fabric_starting()],
            selected: None,
            console: Vec::new(),
        }),
        "detail" => Some(Fixture {
            rows: vec![vanilla_running(), paper_stopped()],
            selected: Some("survival".into()),
            console: console_lines(),
        }),
        _ => None,
    }
}

/// One seeded row. The arguments are the manifest and status fields in their order.
#[allow(clippy::too_many_arguments)]
fn row(
    id: &str,
    name: &str,
    kind: Kind,
    mc_version: &str,
    port: u16,
    ram_mb: u32,
    state: State,
    players: &[&str],
    uptime: Option<i64>,
) -> ServerRow {
    ServerRow {
        id: id.into(),
        name: name.into(),
        kind,
        mc_version: mc_version.into(),
        port,
        ram_mb,
        offline: true,
        state,
        players: players.iter().map(|p| (*p).to_string()).collect(),
        uptime,
        eula_accepted: true,
    }
}

fn vanilla_stopped() -> ServerRow {
    row(
        "survival",
        "Survival World",
        Kind::Vanilla,
        "1.21.4",
        25565,
        2048,
        State::Stopped,
        &[],
        None,
    )
}

fn paper_stopped() -> ServerRow {
    row(
        "creative",
        "Creative Paper",
        Kind::Paper,
        "1.21.4",
        25566,
        4096,
        State::Stopped,
        &[],
        None,
    )
}

fn vanilla_running() -> ServerRow {
    row(
        "survival",
        "Survival World",
        Kind::Vanilla,
        "1.21.4",
        25565,
        2048,
        State::Running,
        &["Ada", "Linus", "Mara"],
        Some(4 * 3600 + 12 * 60),
    )
}

fn fabric_starting() -> ServerRow {
    row(
        "mods",
        "Modded Lake",
        Kind::Fabric,
        "1.21.1",
        25567,
        6144,
        State::Starting,
        &[],
        Some(8),
    )
}

fn console_lines() -> Vec<Value> {
    [
        (
            "info",
            "[10:41:02] [Server thread/INFO]: Starting minecraft server version 1.21.4",
        ),
        (
            "info",
            "[10:41:03] [Server thread/INFO]: Loading properties",
        ),
        (
            "info",
            "[10:41:05] [Server thread/INFO]: Preparing level \"world\"",
        ),
        (
            "info",
            "[10:41:09] [Server thread/INFO]: Done (6.214s)! For help, type \"help\"",
        ),
        (
            "info",
            "[10:42:17] [Server thread/INFO]: Ada joined the game",
        ),
        (
            "info",
            "[10:42:40] [Server thread/INFO]: <Ada> build the bridge by the lake",
        ),
        (
            "warn",
            "[10:43:01] [Server thread/WARN]: Can't keep up! Is the server overloaded?",
        ),
        (
            "info",
            "[10:44:12] [Server thread/INFO]: Linus joined the game",
        ),
        (
            "info",
            "[10:45:58] [Server thread/INFO]: Mara joined the game",
        ),
        (
            "error",
            "[10:46:30] [Server thread/ERROR]: Could not pass event to plugin",
        ),
        (
            "info",
            "[10:47:03] [Server thread/INFO]: [Server] Autosave complete",
        ),
    ]
    .iter()
    .enumerate()
    .map(|(seq, (level, text))| json!({ "seq": seq, "level": level, "text": text }))
    .collect()
}
