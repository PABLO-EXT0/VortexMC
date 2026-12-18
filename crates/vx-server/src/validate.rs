//! Limits on what a person may type for a server. Every value that reaches a file or a path goes through here.

use regex::Regex;
use std::sync::LazyLock;
use vx_core::{VxError, VxResult};

pub const MAX_NAME: usize = 48;
pub const PORT_RANGE: (i64, i64) = (1, 65535);
pub const RAM_RANGE: (i64, i64) = (512, 131_072);
pub const PLAYERS_RANGE: (i64, i64) = (1, 10_000);
pub const MAX_MOTD: usize = 256;

static NAME: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^[A-Za-z0-9 _-]{1,48}$").unwrap());
static ID: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^[a-z0-9][a-z0-9-]{0,47}$").unwrap());

/// The display name, trimmed. Letters, digits, spaces, dashes and underscores; at most 48 characters.
pub fn name(v: &str) -> VxResult<String> {
    let t = v.trim();
    if NAME.is_match(t) && t.chars().any(|c| c.is_ascii_alphanumeric()) {
        Ok(t.to_string())
    } else {
        Err(VxError::validation(
            "A server name may use letters, digits, spaces, - and _ (up to 48 characters)",
        ))
    }
}

/// The folder name a server name becomes: lower case, dashes for separators.
pub fn slug(name: &str) -> String {
    let mut out = String::new();
    for c in name.chars().map(|c| c.to_ascii_lowercase()) {
        if c.is_ascii_alphanumeric() {
            out.push(c);
        } else if !out.ends_with('-') {
            out.push('-');
        }
    }
    out.trim_matches('-')
        .chars()
        .take(MAX_NAME)
        .collect::<String>()
        .trim_matches('-')
        .to_string()
}

/// A server folder name as stored on disk. Anything else is refused before it touches a path.
pub fn id(v: &str) -> VxResult<String> {
    if ID.is_match(v) {
        Ok(v.to_string())
    } else {
        Err(VxError::not_found("That server does not exist"))
    }
}

fn in_range(v: i64, (lo, hi): (i64, i64), what: &str) -> VxResult<i64> {
    if (lo..=hi).contains(&v) {
        Ok(v)
    } else {
        Err(VxError::validation(format!(
            "{what} must be between {lo} and {hi}"
        )))
    }
}

pub fn port(v: i64) -> VxResult<u16> {
    in_range(v, PORT_RANGE, "The port").map(|p| p as u16)
}

pub fn ram_mb(v: i64) -> VxResult<u32> {
    in_range(v, RAM_RANGE, "The memory (MB)").map(|r| r as u32)
}

pub fn max_players(v: i64) -> VxResult<u32> {
    in_range(v, PLAYERS_RANGE, "The player limit").map(|p| p as u32)
}

/// A message of the day: no control characters (a line break would break server.properties), at most 256 characters.
pub fn motd(v: &str) -> VxResult<String> {
    if v.chars().count() > MAX_MOTD {
        return Err(VxError::validation(format!(
            "The message of the day can be at most {MAX_MOTD} characters"
        )));
    }
    if v.chars().any(char::is_control) {
        return Err(VxError::validation(
            "The message of the day cannot have line breaks or control characters",
        ));
    }
    Ok(v.to_string())
}

/// A Minecraft version as written in a URL or a folder name.
pub fn mc_version(v: &str) -> VxResult<String> {
    crate::sources::token("Minecraft version", v)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_are_checked_and_trimmed() {
        assert_eq!(name("  Survival 1 ").unwrap(), "Survival 1");
        assert!(name("a/b").is_err());
        assert!(name("   ").is_err());
        assert!(name(&"x".repeat(49)).is_err());
        assert!(
            name("---").is_err(),
            "a name needs at least one letter or digit"
        );
    }

    #[test]
    fn slugs_are_folder_safe() {
        assert_eq!(slug("My Survival_World!!"), "my-survival-world");
        assert_eq!(slug("  Ünï  "), "n");
        assert_eq!(slug("---"), "");
        assert!(slug(&"ab ".repeat(40)).len() <= MAX_NAME);
    }

    #[test]
    fn ids_must_be_plain_folder_names() {
        assert!(id("my-server").is_ok());
        assert!(id("../etc").is_err());
        assert!(id("Upper").is_err());
        assert!(id("").is_err());
    }

    #[test]
    fn numbers_have_their_ranges() {
        assert_eq!(port(25565).unwrap(), 25565);
        assert!(port(0).is_err());
        assert!(port(65536).is_err());
        assert!(ram_mb(511).is_err());
        assert_eq!(ram_mb(2048).unwrap(), 2048);
        assert!(max_players(0).is_err());
        assert_eq!(max_players(20).unwrap(), 20);
    }

    #[test]
    fn motd_rejects_line_breaks() {
        assert!(motd("Hello there").is_ok());
        assert!(motd("line\nbreak").is_err());
        assert!(motd(&"x".repeat(MAX_MOTD + 1)).is_err());
    }
}
