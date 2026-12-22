//! The log lines the launcher acts on: the "Done" line that means the server is up, and players joining and leaving.
//! Best effort: a line that does not match is just console output.

use regex::Regex;
use std::sync::LazyLock;

/// The start of a server log line: an optional `[time] ` part, then the level bracket, then Forge's extra
/// `[minecraft/DedicatedServer]`-style tags, then `: `. The level bracket is `[thread/INFO]` (vanilla, Forge),
/// `[12:34:56 INFO]` (Paper, Spigot, Purpur) or a bare `[INFO]`. The name must come straight after it, so chat
/// (which always follows `<name> ` or `[Server] `) cannot pose as a join or a leave.
const LOG_PREFIX: &str = r"^(?:\[[^\]]*\] )*\[(?:[^\]]*[/ ])?INFO\](?: \[[^\]]*\])*: ";

static JOINED: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(&format!(
        r"{LOG_PREFIX}([A-Za-z0-9_]{{1,16}}) joined the game\s*$"
    ))
    .unwrap()
});
static LEFT: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(&format!(
        r"{LOG_PREFIX}([A-Za-z0-9_]{{1,16}}) left the game\s*$"
    ))
    .unwrap()
});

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
    fn forge_style_prefixes_still_work() {
        let line =
            "[12:00:05] [Server thread/INFO] [minecraft/DedicatedServer]: Alex joined the game";
        assert_eq!(parse(line), Some(Event::Joined("Alex".into())));
        let bare = "[Server thread/INFO] [minecraft/DedicatedServer]: Alex left the game";
        assert_eq!(parse(bare), Some(Event::Left("Alex".into())));
    }

    #[test]
    fn paper_style_prefixes_work() {
        let join = "[12:34:56 INFO]: Steve joined the game";
        assert_eq!(parse(join), Some(Event::Joined("Steve".into())));
        let leave = "[12:34:56 INFO]: Steve left the game";
        assert_eq!(parse(leave), Some(Event::Left("Steve".into())));
        let bare = "[INFO]: Steve joined the game";
        assert_eq!(parse(bare), Some(Event::Joined("Steve".into())));
    }

    #[test]
    fn paper_chat_cannot_spoof_a_join() {
        let spoof = "[12:34:56 INFO]: <Bob> ]: Steve joined the game";
        assert_eq!(parse(spoof), None, "a chat line is not a join");
        let bracket = "[12:34:56 INFO]: <Bob> hi [x/INFO]: Steve joined the game";
        assert_eq!(parse(bracket), None);
    }

    #[test]
    fn chat_cannot_spoof_a_join_or_a_leave() {
        let spoof = "[12:34:56] [Server thread/INFO]: <Bob> ]: Steve joined the game";
        assert_eq!(parse(spoof), None, "a chat line is not a join");
        let leave = "[12:34:56] [Server thread/INFO]: <Bob> Bob left the game";
        assert_eq!(parse(leave), None, "a chat line is not a leave");
        let bracket = "[12:34:56] [Server thread/INFO]: <Bob> hi [x/INFO]: Steve joined the game";
        assert_eq!(parse(bracket), None);
        let says = "[12:34:56] [Server thread/INFO]: [Server] Steve joined the game";
        assert_eq!(parse(says), None, "a /say line is not a join");
        let too_long = "[12:34:56] [Server thread/INFO]: Abcdefghijklmnopq joined the game";
        assert_eq!(parse(too_long), None, "a name is at most 16 characters");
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
