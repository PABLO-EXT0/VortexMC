//! What the Servers page shows for one hosted server. Built from the `server_list` items (manifests, each with its
//! folder `id`) and the `server_status` reply. Nothing here knows about Slint.

use serde_json::Value;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Kind {
    #[default]
    Vanilla,
    Paper,
    Purpur,
    Fabric,
}

impl Kind {
    pub fn parse(s: &str) -> Option<Kind> {
        match s {
            "vanilla" => Some(Kind::Vanilla),
            "paper" => Some(Kind::Paper),
            "purpur" => Some(Kind::Purpur),
            "fabric" => Some(Kind::Fabric),
            _ => None,
        }
    }

    /// The wire name (server.json and the bridge).
    pub fn id(self) -> &'static str {
        match self {
            Kind::Vanilla => "vanilla",
            Kind::Paper => "paper",
            Kind::Purpur => "purpur",
            Kind::Fabric => "fabric",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Kind::Vanilla => "Vanilla",
            Kind::Paper => "Paper",
            Kind::Purpur => "Purpur",
            Kind::Fabric => "Fabric",
        }
    }

    /// What the add-on tab is called for this kind. Vanilla takes no add-ons, so it has no tab (None).
    pub fn addon_label(self) -> Option<&'static str> {
        match self {
            Kind::Vanilla => None,
            Kind::Fabric => Some("Mods"),
            Kind::Paper | Kind::Purpur => Some("Plugins"),
        }
    }
}

/// One entry of the kind picker: the wire id and the label.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct KindOption {
    pub id: String,
    pub label: String,
}

/// The kinds the bridge offers (`server_kinds`: a list of {id, label}).
pub fn kind_options(v: &Value) -> Vec<KindOption> {
    v.as_array()
        .into_iter()
        .flatten()
        .filter_map(|k| {
            Some(KindOption {
                id: k["id"].as_str()?.to_string(),
                label: k["label"].as_str()?.to_string(),
            })
        })
        .collect()
}

/// The Minecraft versions of a kind (`server_versions` replies {"versions": [...]}, newest first).
pub fn versions_from(v: &Value) -> Vec<String> {
    v["versions"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(Value::as_str)
        .map(str::to_string)
        .collect()
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum State {
    #[default]
    Stopped,
    Starting,
    Running,
    Stopping,
    Crashed,
}

impl State {
    /// Unknown or missing names read as stopped: a status the page does not know is not a running server.
    pub fn parse(s: &str) -> State {
        match s {
            "starting" => State::Starting,
            "running" => State::Running,
            "stopping" => State::Stopping,
            "crashed" => State::Crashed,
            _ => State::Stopped,
        }
    }

    pub fn id(self) -> &'static str {
        match self {
            State::Stopped => "stopped",
            State::Starting => "starting",
            State::Running => "running",
            State::Stopping => "stopping",
            State::Crashed => "crashed",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            State::Stopped => "Stopped",
            State::Starting => "Starting",
            State::Running => "Running",
            State::Stopping => "Stopping",
            State::Crashed => "Crashed",
        }
    }

    /// A process exists (or is on its way): the status must keep being read.
    pub fn is_live(self) -> bool {
        matches!(self, State::Starting | State::Running | State::Stopping)
    }

    /// Start is offered only when no process exists.
    pub fn can_start(self) -> bool {
        matches!(self, State::Stopped | State::Crashed)
    }

    /// Stop is offered while the process is starting or running.
    pub fn can_stop(self) -> bool {
        matches!(self, State::Starting | State::Running)
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct ServerRow {
    pub id: String,
    pub name: String,
    pub kind: Kind,
    pub mc_version: String,
    pub port: u16,
    pub ram_mb: u32,
    pub offline: bool,
    pub state: State,
    pub players: Vec<String>,
    /// Whole seconds since the process started; None when it is not running.
    pub uptime: Option<i64>,
    /// eula.txt already accepts the Minecraft EULA.
    pub eula_accepted: bool,
}

impl ServerRow {
    /// Reads a list item (manifest with `id`) and, when it is known, the status reply. A list item without an id
    /// or with an unknown kind is skipped (None): the page cannot address it.
    pub fn from_json(manifest: &Value, status: Option<&Value>) -> Option<ServerRow> {
        let id = manifest["id"].as_str().filter(|s| !s.is_empty())?;
        let kind = Kind::parse(manifest["kind"].as_str()?)?;
        let mut row = ServerRow {
            id: id.to_string(),
            name: manifest["name"].as_str().unwrap_or(id).to_string(),
            kind,
            mc_version: manifest["mc_version"].as_str().unwrap_or("").to_string(),
            port: manifest["port"]
                .as_u64()
                .and_then(|p| u16::try_from(p).ok())
                .unwrap_or(25565),
            ram_mb: manifest["ram_mb"]
                .as_u64()
                .and_then(|r| u32::try_from(r).ok())
                .unwrap_or(2048),
            offline: manifest["offline"].as_bool().unwrap_or(false),
            state: State::Stopped,
            players: Vec::new(),
            uptime: None,
            eula_accepted: manifest["eula_accepted"].as_bool().unwrap_or(false),
        };
        if let Some(s) = status {
            row.apply_status(s);
        }
        Some(row)
    }

    /// Takes a `server_status` reply: the state, the players and the uptime.
    pub fn apply_status(&mut self, status: &Value) {
        self.state = State::parse(status["state"].as_str().unwrap_or(""));
        self.players = status["players"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(Value::as_str)
            .map(str::to_string)
            .collect();
        self.uptime = status["uptime"].as_i64().filter(|_| self.state.is_live());
    }

    /// "Paper 1.21.4" style line for the card.
    pub fn version_line(&self) -> String {
        if self.mc_version.is_empty() {
            self.kind.label().to_string()
        } else {
            format!("{}  {}", self.kind.label(), self.mc_version)
        }
    }

    pub fn players_label(&self) -> String {
        match self.players.len() {
            0 => "No players online".to_string(),
            1 => "1 player online".to_string(),
            n => format!("{n} players online"),
        }
    }
}

/// "1h 02m", "4m 10s", "42s": the uptime on the card. None when the server is not running.
pub fn uptime_label(seconds: Option<i64>) -> String {
    match seconds {
        None => String::new(),
        Some(s) if s >= 3600 => format!("{}h {:02}m", s / 3600, (s % 3600) / 60),
        Some(s) if s >= 60 => format!("{}m {:02}s", s / 60, s % 60),
        Some(s) => format!("{}s", s.max(0)),
    }
}

/// The rows in the order the page lists them: by name, without case.
pub fn sort_rows(rows: &mut [ServerRow]) {
    rows.sort_by_key(|r| r.name.to_lowercase());
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn manifest() -> Value {
        json!({"id": "my-world", "name": "My World", "kind": "paper", "mc_version": "1.21.4",
               "port": 25570, "ram_mb": 4096, "offline": true, "format": 1})
    }

    #[test]
    fn kinds_parse_and_label() {
        assert_eq!(Kind::parse("purpur"), Some(Kind::Purpur));
        assert_eq!(Kind::parse("forge"), None);
        assert_eq!(Kind::Fabric.label(), "Fabric");
        assert_eq!(Kind::Paper.id(), "paper");
    }

    #[test]
    fn add_on_word_follows_the_kind() {
        assert_eq!(Kind::Vanilla.addon_label(), None);
        assert_eq!(Kind::Fabric.addon_label(), Some("Mods"));
        assert_eq!(Kind::Paper.addon_label(), Some("Plugins"));
        assert_eq!(Kind::Purpur.addon_label(), Some("Plugins"));
    }

    #[test]
    fn kind_options_skip_damaged_entries() {
        let v = json!([{"id": "vanilla", "label": "Vanilla"}, {"id": "paper"}, {"label": "x"}]);
        assert_eq!(
            kind_options(&v),
            vec![KindOption {
                id: "vanilla".into(),
                label: "Vanilla".into()
            }]
        );
        assert!(kind_options(&json!("nope")).is_empty());
    }

    #[test]
    fn versions_are_read_from_the_reply() {
        assert_eq!(
            versions_from(&json!({"versions": ["1.21.4", "1.21.3"]})),
            ["1.21.4", "1.21.3"]
        );
        assert!(versions_from(&json!({})).is_empty());
    }

    #[test]
    fn state_names_map_and_unknown_is_stopped() {
        assert_eq!(State::parse("crashed"), State::Crashed);
        assert_eq!(State::parse("exploded"), State::Stopped);
        assert_eq!(State::parse(""), State::Stopped);
        assert!(State::Starting.is_live() && State::Stopping.is_live());
        assert!(!State::Stopped.is_live() && !State::Crashed.is_live());
        assert!(State::Crashed.can_start() && !State::Running.can_start());
        assert!(State::Running.can_stop() && !State::Stopping.can_stop());
    }

    #[test]
    fn a_list_item_becomes_a_card() {
        let row = ServerRow::from_json(&manifest(), None).unwrap();
        assert_eq!(row.id, "my-world");
        assert_eq!(row.name, "My World");
        assert_eq!(row.kind, Kind::Paper);
        assert_eq!((row.port, row.ram_mb, row.offline), (25570, 4096, true));
        assert_eq!(row.state, State::Stopped);
        assert_eq!(row.version_line(), "Paper  1.21.4");
    }

    #[test]
    fn a_list_item_without_an_id_or_kind_is_skipped() {
        let mut no_id = manifest();
        no_id.as_object_mut().unwrap().remove("id");
        assert!(ServerRow::from_json(&no_id, None).is_none());
        let mut bad_kind = manifest();
        bad_kind["kind"] = json!("forge");
        assert!(ServerRow::from_json(&bad_kind, None).is_none());
    }

    #[test]
    fn status_fills_state_players_and_uptime() {
        let status =
            json!({"state": "running", "uptime": 125, "players": ["Ann", "Bo"], "port": 25570});
        let row = ServerRow::from_json(&manifest(), Some(&status)).unwrap();
        assert_eq!(row.state, State::Running);
        assert_eq!(row.players_label(), "2 players online");
        assert_eq!(row.uptime, Some(125));
    }

    #[test]
    fn a_stopped_status_has_no_uptime() {
        let status = json!({"state": "stopped", "uptime": null, "players": []});
        let row = ServerRow::from_json(&manifest(), Some(&status)).unwrap();
        assert_eq!(row.uptime, None);
        assert_eq!(row.players_label(), "No players online");
    }

    #[test]
    fn player_counts_read_naturally() {
        let mut row = ServerRow::from_json(&manifest(), None).unwrap();
        row.players = vec!["Ann".into()];
        assert_eq!(row.players_label(), "1 player online");
    }

    #[test]
    fn uptime_reads_in_hours_minutes_and_seconds() {
        assert_eq!(uptime_label(None), "");
        assert_eq!(uptime_label(Some(42)), "42s");
        assert_eq!(uptime_label(Some(250)), "4m 10s");
        assert_eq!(uptime_label(Some(3720)), "1h 02m");
        assert_eq!(uptime_label(Some(-5)), "0s");
    }

    #[test]
    fn rows_sort_by_name_without_case() {
        let mut rows = vec![
            ServerRow::from_json(&json!({"id": "b", "name": "beta", "kind": "vanilla"}), None)
                .unwrap(),
            ServerRow::from_json(
                &json!({"id": "a", "name": "Alpha", "kind": "vanilla"}),
                None,
            )
            .unwrap(),
        ];
        sort_rows(&mut rows);
        assert_eq!(rows[0].id, "a");
    }
}
