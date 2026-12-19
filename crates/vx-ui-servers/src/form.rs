//! The New server dialog and the Settings tab: what the person typed, checked before a bridge call. The limits and
//! the name rule mirror crates/vx-server/src/validate.rs, so a value that passes here is one the backend accepts.

use serde_json::{json, Map, Value};

pub const NAME_MAX: usize = 48;
pub const PORT_RANGE: (i64, i64) = (1, 65_535);
pub const RAM_RANGE: (i64, i64) = (512, 131_072);
pub const PLAYERS_RANGE: (i64, i64) = (1, 10_000);
pub const MOTD_MAX: usize = 256;
pub const DEFAULT_PORT: i64 = 25_565;
pub const DEFAULT_RAM_MB: i64 = 2048;
pub const EULA_URL: &str = "https://aka.ms/MinecraftEULA";

/// One field's problem, for the message under that field.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FieldError {
    pub field: &'static str,
    pub message: String,
}

fn fail(field: &'static str, message: impl Into<String>) -> FieldError {
    FieldError {
        field,
        message: message.into(),
    }
}

/// The display name, trimmed: letters, digits, spaces, `-` and `_`, up to 48 characters, with at least one letter
/// or digit. Same rule as validate::name.
pub fn check_name(raw: &str) -> Result<String, FieldError> {
    let t = raw.trim();
    let allowed = t
        .chars()
        .all(|c| c.is_ascii_alphanumeric() || c == ' ' || c == '_' || c == '-');
    let has_alnum = t.chars().any(|c| c.is_ascii_alphanumeric());
    if !t.is_empty() && t.chars().count() <= NAME_MAX && allowed && has_alnum {
        Ok(t.to_string())
    } else {
        Err(fail(
            "name",
            "Use letters, digits, spaces, - and _ (up to 48 characters)",
        ))
    }
}

/// A whole number inside a range, typed as text. The message names the range, as the backend does.
pub fn check_number(
    field: &'static str,
    raw: &str,
    label: &str,
    (lo, hi): (i64, i64),
) -> Result<i64, FieldError> {
    raw.trim()
        .parse::<i64>()
        .ok()
        .filter(|v| (lo..=hi).contains(v))
        .ok_or_else(|| fail(field, format!("{label} must be between {lo} and {hi}")))
}

pub fn check_port(raw: &str) -> Result<i64, FieldError> {
    check_number("port", raw, "The port", PORT_RANGE)
}

pub fn check_ram(raw: &str) -> Result<i64, FieldError> {
    check_number("ram", raw, "The memory (MB)", RAM_RANGE)
}

pub fn check_players(raw: &str) -> Result<i64, FieldError> {
    check_number("max_players", raw, "The player limit", PLAYERS_RANGE)
}

/// A message of the day: at most 256 characters, no line breaks or other control characters.
pub fn check_motd(raw: &str) -> Result<String, FieldError> {
    if raw.chars().count() > MOTD_MAX {
        return Err(fail(
            "motd",
            format!("The message of the day can be at most {MOTD_MAX} characters"),
        ));
    }
    if raw.chars().any(char::is_control) {
        return Err(fail(
            "motd",
            "The message of the day cannot have line breaks",
        ));
    }
    Ok(raw.to_string())
}

/// The New server dialog. Numbers are kept as typed; `validate` turns them into the bridge arguments.
#[derive(Clone, Debug, PartialEq)]
pub struct CreateForm {
    pub name: String,
    pub kind: String,
    pub mc_version: String,
    pub port: String,
    pub ram_mb: String,
    pub offline: bool,
    pub eula: bool,
}

impl Default for CreateForm {
    fn default() -> Self {
        Self {
            name: String::new(),
            kind: "vanilla".into(),
            mc_version: String::new(),
            port: DEFAULT_PORT.to_string(),
            ram_mb: DEFAULT_RAM_MB.to_string(),
            offline: false,
            eula: false,
        }
    }
}

impl CreateForm {
    /// The arguments of `server_create`: name, kind, mc_version, port, ram_mb, offline, accept_eula. Every problem
    /// is reported at once, so the dialog can mark all the fields.
    pub fn validate(&self) -> Result<Vec<Value>, Vec<FieldError>> {
        let mut errors = Vec::new();
        let name = check_name(&self.name).map_err(|e| errors.push(e)).ok();
        let port = check_port(&self.port).map_err(|e| errors.push(e)).ok();
        let ram = check_ram(&self.ram_mb).map_err(|e| errors.push(e)).ok();
        if self.kind.is_empty() {
            errors.push(fail("kind", "Choose a server type"));
        }
        if self.mc_version.trim().is_empty() {
            errors.push(fail("mc_version", "Choose a Minecraft version"));
        }
        if !self.eula {
            errors.push(fail("eula", "Accept the Minecraft EULA to create a server"));
        }
        match (name, port, ram) {
            (Some(name), Some(port), Some(ram)) if errors.is_empty() => Ok(vec![
                json!(name),
                json!(self.kind),
                json!(self.mc_version.trim()),
                json!(port),
                json!(ram),
                json!(self.offline),
                json!(true),
            ]),
            _ => Err(errors),
        }
    }
}

/// The Settings tab. A server must be stopped for these to change. MOTD and player limit are optional: blank keeps
/// the value in server.properties (the bridge has no read for those two yet).
#[derive(Clone, Debug, PartialEq)]
pub struct SettingsForm {
    pub port: String,
    pub ram_mb: String,
    pub offline: bool,
    pub motd: String,
    pub max_players: String,
}

impl SettingsForm {
    pub fn for_server(port: u16, ram_mb: u32, offline: bool) -> Self {
        Self {
            port: port.to_string(),
            ram_mb: ram_mb.to_string(),
            offline,
            motd: String::new(),
            max_players: String::new(),
        }
    }

    /// The `changes` map of `server_update_settings`. Errors name every field that is wrong.
    pub fn validate(&self) -> Result<Map<String, Value>, Vec<FieldError>> {
        let mut errors = Vec::new();
        let port = check_port(&self.port).map_err(|e| errors.push(e)).ok();
        let ram = check_ram(&self.ram_mb).map_err(|e| errors.push(e)).ok();
        let mut changes = Map::new();
        if !self.motd.is_empty() {
            match check_motd(&self.motd) {
                Ok(m) => {
                    changes.insert("motd".into(), json!(m));
                }
                Err(e) => errors.push(e),
            }
        }
        if !self.max_players.trim().is_empty() {
            match check_players(&self.max_players) {
                Ok(p) => {
                    changes.insert("max_players".into(), json!(p));
                }
                Err(e) => errors.push(e),
            }
        }
        match (port, ram) {
            (Some(port), Some(ram)) if errors.is_empty() => {
                changes.insert("port".into(), json!(port));
                changes.insert("ram_mb".into(), json!(ram));
                changes.insert("offline".into(), json!(self.offline));
                Ok(changes)
            }
            _ => Err(errors),
        }
    }
}

/// The message under a field, if this list has one for it.
pub fn message_for(errors: &[FieldError], field: &str) -> String {
    errors
        .iter()
        .find(|e| e.field == field)
        .map(|e| e.message.clone())
        .unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn new_servers_default_to_online_mode() {
        assert!(!CreateForm::default().offline);
    }

    #[test]
    fn names_follow_the_backend_rule() {
        assert_eq!(check_name("  Survival 1 ").unwrap(), "Survival 1");
        assert!(check_name("a/b").is_err());
        assert!(check_name("   ").is_err());
        assert!(check_name("").is_err());
        assert!(check_name(&"x".repeat(49)).is_err());
        assert!(check_name(&"x".repeat(48)).is_ok());
        assert!(check_name("---").is_err(), "needs a letter or digit");
        assert!(
            check_name("Ünï").is_err(),
            "ASCII only, as the folder name is"
        );
    }

    #[test]
    fn ports_run_from_1_to_65535() {
        assert_eq!(check_port("25565").unwrap(), 25565);
        assert_eq!(check_port(" 1 ").unwrap(), 1);
        assert_eq!(check_port("65535").unwrap(), 65535);
        for bad in ["0", "65536", "-1", "abc", "", "25.5"] {
            let e = check_port(bad).unwrap_err();
            assert_eq!(e.field, "port");
            assert_eq!(e.message, "The port must be between 1 and 65535");
        }
    }

    #[test]
    fn memory_runs_from_512_to_131072() {
        assert_eq!(check_ram("2048").unwrap(), 2048);
        assert!(check_ram("511").is_err());
        assert!(check_ram("131073").is_err());
        assert_eq!(check_ram("131072").unwrap(), 131_072);
        assert_eq!(check_ram("512").unwrap(), 512);
    }

    #[test]
    fn motd_and_players_have_their_limits() {
        assert!(check_motd("Hello there").is_ok());
        assert!(check_motd("line\nbreak").is_err());
        assert!(check_motd(&"x".repeat(MOTD_MAX + 1)).is_err());
        assert_eq!(check_players("20").unwrap(), 20);
        assert!(check_players("0").is_err());
        assert!(check_players("10001").is_err());
    }

    #[test]
    fn a_new_server_needs_its_eula_and_version() {
        let mut f = CreateForm {
            name: "My World".into(),
            mc_version: "1.21.4".into(),
            ..Default::default()
        };
        let errs = f.validate().unwrap_err();
        assert_eq!(errs.len(), 1);
        assert_eq!(errs[0].field, "eula");
        f.eula = true;
        let args = f.validate().unwrap();
        assert_eq!(
            args,
            vec![
                json!("My World"),
                json!("vanilla"),
                json!("1.21.4"),
                json!(25565),
                json!(2048),
                json!(false),
                json!(true)
            ]
        );
        f.mc_version.clear();
        assert_eq!(f.validate().unwrap_err()[0].field, "mc_version");
    }

    #[test]
    fn every_bad_field_is_reported_together() {
        let f = CreateForm {
            name: "a/b".into(),
            port: "0".into(),
            ram_mb: "1".into(),
            ..Default::default()
        };
        let fields: Vec<&str> = f.validate().unwrap_err().iter().map(|e| e.field).collect();
        assert_eq!(fields, ["name", "port", "ram", "mc_version", "eula"]);
    }

    #[test]
    fn settings_send_only_what_is_filled_in() {
        let f = SettingsForm::for_server(25565, 2048, true);
        let changes = f.validate().unwrap();
        assert_eq!(changes.len(), 3);
        assert_eq!(changes["port"], json!(25565));
        assert!(!changes.contains_key("motd"));

        let f = SettingsForm {
            motd: "Hi".into(),
            max_players: "12".into(),
            ..f
        };
        let changes = f.validate().unwrap();
        assert_eq!(changes["motd"], json!("Hi"));
        assert_eq!(changes["max_players"], json!(12));
    }

    #[test]
    fn settings_report_each_wrong_field() {
        let f = SettingsForm {
            port: "70000".into(),
            ram_mb: "100".into(),
            offline: false,
            motd: "x".repeat(300),
            max_players: "0".into(),
        };
        let errs = f.validate().unwrap_err();
        assert_eq!(errs.len(), 4);
        assert_eq!(
            message_for(&errs, "port"),
            "The port must be between 1 and 65535"
        );
        assert_eq!(
            message_for(&errs, "ram"),
            "The memory (MB) must be between 512 and 131072"
        );
        assert_eq!(message_for(&errs, "nope"), "");
    }
}
