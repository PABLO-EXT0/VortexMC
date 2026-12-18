//! The log lines the launcher acts on: the "Done" line that means the server is up, and players joining and leaving.
//! Best effort: a line that does not match is just console output.

use regex::Regex;
use std::sync::LazyLock;

static JOINED: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"\]: (\S+) joined the game\s*$").unwrap());
static LEFT: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"\]: (\S+) left the game\s*$").unwrap());

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Event {
    /// `[Server thread/INFO]: Done (3.2s)! For help, type "help"`
    Ready,
    Joined(String),
    Left(String),
}

pub fn parse(line: &str) -> Option<Event> {
    if line.contains("Done (") && line.contains("For help, type") {
        return Some(Event::Ready);
    }
    if let Some(c) = JOINED.captures(line) {
        return Some(Event::Joined(c[1].to_string()));
    }
    LEFT.captures(line).map(|c| Event::Left(c[1].to_string()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_done_line_means_ready() {
        let line = r#"[12:00:01] [Server thread/INFO]: Done (3.214s)! For help, type "help""#;
        assert_eq!(parse(line), Some(Event::Ready));
        assert_eq!(parse("Done (1s)!"), None, "both parts are needed");
        assert_eq!(parse("For help, type \"help\""), None);
    }

    #[test]
    fn joins_and_leaves_are_read() {
        let join = "[12:00:05] [Server thread/INFO]: Alex joined the game";
        let leave = "[12:09:00] [Server thread/INFO]: Alex left the game";
        assert_eq!(parse(join), Some(Event::Joined("Alex".into())));
        assert_eq!(parse(leave), Some(Event::Left("Alex".into())));
        assert_eq!(
            parse("[Server thread/INFO]: Sam_99 joined the game\r"),
            Some(Event::Joined("Sam_99".into())),
            "a trailing carriage return is fine"
        );
    }

    #[test]
    fn other_lines_are_not_events() {
        assert_eq!(
            parse("[Server thread/INFO]: Starting minecraft server"),
            None
        );
        assert_eq!(parse("Alex joined the game"), None, "needs the log prefix");
        assert_eq!(
            parse("[Server thread/INFO]: Alex joined the game again now"),
            None
        );
    }
}
