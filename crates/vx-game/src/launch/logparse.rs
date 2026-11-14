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
}

impl LogParser {
    pub fn feed(&mut self, raw: &str) -> Vec<Line> {
        let line = raw.trim_end_matches(['\r', '\n']);
        if self.attrs.is_none() {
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
            let end = m.get(0).unwrap().end();
            return self.inside(&line[end..]);
        }
        self.inside(line)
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
