//! Game stdout to console lines (services/logparse.py): log4j XML events and plain text.

use regex::Regex;
use std::collections::HashMap;
use std::sync::LazyLock;

static EVENT_OPEN: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"<log4j:Event\b([^>]*)>").unwrap());
static ATTR: LazyLock<Regex> = LazyLock::new(|| Regex::new(r#"(\w+)="([^"]*)""#).unwrap());
static PLAIN_LEVEL: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"\[[^\]]*/(TRACE|DEBUG|INFO|WARN|ERROR|FATAL)\]").unwrap());
static STACK: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"^\s+at |^Caused by: |^Exception in thread |^\s+\.\.\. \d+ more").unwrap()
});
const CDATA_OPEN: &str = "<![CDATA[";
const CDATA_CLOSE: &str = "]]>";
/// Most bytes one unfinished event may hold before its raw lines are shown as plain text.
pub const MAX_PENDING: usize = 1 << 20;

#[derive(Debug, Clone, PartialEq)]
pub struct Line {
    pub level: String,
    pub text: String,
}

fn unescape(t: &str) -> String {
    t.replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&quot;", "\"")
        .replace("&apos;", "'")
        .replace("&amp;", "&")
}

#[derive(Default)]
pub struct LogParser {
    attrs: Option<HashMap<String, String>>,
    buffer: Option<Vec<String>>,
    parts: Vec<String>,
    /// every raw line of the open event, shown as plain text if the event never closes
    raw: Vec<String>,
    raw_bytes: usize,
}

impl LogParser {
    pub fn feed(&mut self, raw: &str) -> Vec<Line> {
        let line = raw.trim_end_matches(['\r', '\n']);
        if self.attrs.is_some() {
            if EVENT_OPEN.is_match(line) || self.raw_bytes + line.len() > MAX_PENDING {
                // the open event never closed (a JVM died mid-event): show what it held, then read this line afresh
                let mut out = self.flush();
                out.extend(self.feed(line));
                return out;
            }
            self.push_raw(line);
            return self.inside(line);
        }
        let Some(m) = EVENT_OPEN.captures(line) else {
            return if line.trim().is_empty() {
                vec![]
            } else {
                vec![Self::plain(line)]
            };
        };
        self.attrs = Some(
            ATTR.captures_iter(&m[1])
                .map(|c| (c[1].to_string(), c[2].to_string()))
                .collect(),
        );
        self.parts.clear();
        self.raw.clear();
        self.raw_bytes = 0;
        self.push_raw(line);
        let end = m.get(0).unwrap().end();
        self.inside(&line[end..])
    }

    /// End of the stream: an event that never closed is shown as the plain text it was.
    pub fn flush(&mut self) -> Vec<Line> {
        if self.attrs.is_none() {
            return vec![];
        }
        self.attrs = None;
        self.buffer = None;
        self.parts.clear();
        self.raw_bytes = 0;
        std::mem::take(&mut self.raw)
            .iter()
            .filter(|l| !l.trim().is_empty())
            .map(|l| Self::plain(l))
            .collect()
    }

    fn push_raw(&mut self, line: &str) {
        self.raw.push(line.to_string());
        self.raw_bytes += line.len();
    }

    fn inside(&mut self, line: &str) -> Vec<Line> {
        let mut line = line.to_string();
        if self.buffer.is_none() {
            let Some(start) = line.find(CDATA_OPEN) else {
                return if line.contains("</log4j:Event>") {
                    self.finish()
                } else {
                    vec![]
                };
            };
            self.buffer = Some(vec![]);
            line = line[start + CDATA_OPEN.len()..].to_string();
        }
        match line.find(CDATA_CLOSE) {
            None => {
                self.buffer.as_mut().unwrap().push(line);
                vec![]
            }
            Some(end) => {
                let mut buf = self.buffer.take().unwrap();
                buf.push(line[..end].to_string());
                self.parts.push(buf.join("\n"));
                let rest = line[end + CDATA_CLOSE.len()..].to_string();
                self.inside(&rest)
            }
        }
    }

    fn finish(&mut self) -> Vec<Line> {
        let attrs = self.attrs.take().unwrap_or_default();
        self.raw.clear();
        self.raw_bytes = 0;
        let level = attrs.get("level").cloned().unwrap_or("INFO".into());
        let thread = unescape(attrs.get("thread").map(String::as_str).unwrap_or(""));
        let prefix = if thread.is_empty() {
            String::new()
        } else {
            format!("[{thread}/{level}] ")
        };
        let body = std::mem::take(&mut self.parts)
            .iter()
            .map(|p| p.trim_end_matches('\n').to_string())
            .collect::<Vec<_>>()
            .join("\n");
        body.split('\n')
            .enumerate()
            .map(|(i, part)| Line {
                level: level.clone(),
                text: if i == 0 {
                    format!("{prefix}{part}")
                } else {
                    part.to_string()
                },
            })
            .collect()
    }

    fn plain(line: &str) -> Line {
        if let Some(m) = PLAIN_LEVEL.captures(line) {
            return Line {
                level: m[1].to_string(),
                text: line.into(),
            };
        }
        Line {
            level: if STACK.is_match(line) {
                "ERROR"
            } else {
                "INFO"
            }
            .into(),
            text: line.into(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn texts(v: &[Line]) -> Vec<&str> {
        v.iter().map(|l| l.text.as_str()).collect()
    }

    #[test]
    fn complete_event_renders_as_one_line() {
        let mut p = LogParser::default();
        let out = p.feed("<log4j:Event logger=\"a\" level=\"WARN\" thread=\"main\"><log4j:Message><![CDATA[hello]]></log4j:Message></log4j:Event>");
        assert_eq!(texts(&out), vec!["[main/WARN] hello"]);
        assert_eq!(out[0].level, "WARN");
    }

    #[test]
    fn unclosed_event_is_flushed_as_raw_text_by_the_next_event() {
        let mut p = LogParser::default();
        assert!(p
            .feed("<log4j:Event level=\"INFO\" thread=\"t\"><![CDATA[partial")
            .is_empty());
        assert!(p.feed("JVM crashed here").is_empty());
        let out = p.feed("<log4j:Event level=\"WARN\" thread=\"t\"><![CDATA[ok]]></log4j:Event>");
        assert_eq!(
            texts(&out),
            vec![
                "<log4j:Event level=\"INFO\" thread=\"t\"><![CDATA[partial",
                "JVM crashed here",
                "[t/WARN] ok"
            ]
        );
    }

    #[test]
    fn oversized_unclosed_event_is_capped() {
        let mut p = LogParser::default();
        assert!(p
            .feed("<log4j:Event level=\"INFO\" thread=\"t\"><![CDATA[")
            .is_empty());
        let big = "x".repeat(600_000);
        assert!(p.feed(&big).is_empty());
        let out = p.feed(&big);
        assert_eq!(
            out.len(),
            3,
            "header, first big line, then the new big line"
        );
        assert_eq!(out[1].text.len(), 600_000);
        assert_eq!(out[2].text.len(), 600_000);
        let after = p.feed("[12:00:00] [main/INFO]: after");
        assert_eq!(texts(&after), vec!["[12:00:00] [main/INFO]: after"]);
    }

    #[test]
    fn stream_end_flushes_a_pending_event() {
        let mut p = LogParser::default();
        assert!(p
            .feed("<log4j:Event level=\"ERROR\" thread=\"t\"><![CDATA[boom")
            .is_empty());
        assert!(p.feed("last words").is_empty());
        let out = p.flush();
        assert_eq!(
            texts(&out),
            vec![
                "<log4j:Event level=\"ERROR\" thread=\"t\"><![CDATA[boom",
                "last words"
            ]
        );
        assert!(p.flush().is_empty());
    }
}
