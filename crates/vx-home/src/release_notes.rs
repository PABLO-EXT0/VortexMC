//! Release notes for the Home "Latest changelog" card, read from the project's GitHub Releases feed (release_notes.py).
//!
//! The card always has bundled text to show, so it works offline, with update checks switched off and in a build with
//! no repository set. What leaves the machine is one GET of `https://github.com/<repo>/releases.atom` through the same
//! Fetcher the updater uses. It is made at most every 6 hours (an hour after a failure) and only when a Home page asks.
//! The feed is text, never run: it is cut down to headings and list items as plain strings.

use crate::fetch::Fetcher;
use crate::manifest::parse_version;
use crate::updater::REPO;
use serde_json::{json, Map, Value};
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use vx_core::release_info::VERSION;

pub const FEED: &str = "https://github.com/{repo}/releases.atom";
pub const MAX_FEED: usize = 512 * 1024;
pub const FRESH: f64 = 6.0 * 3600.0;
pub const RETRY: f64 = 3600.0;
const MAX_SECTIONS: usize = 8;
const MAX_ITEMS: usize = 20;
const MAX_TOTAL: usize = 40;
const MAX_ITEM_CHARS: usize = 700;
const MAX_TITLE_CHARS: usize = 60;
const ATOM: &str = "http://www.w3.org/2005/Atom";

fn clean(parts: &[String], limit: usize) -> String {
    let joined: String = parts.concat();
    let text = joined.split_whitespace().collect::<Vec<_>>().join(" ");
    if text.chars().count() <= limit {
        text
    } else {
        let cut: String = text.chars().take(limit - 1).collect();
        format!("{}\u{2026}", cut.trim_end())
    }
}

/// `html.parser` with `convert_charrefs`: the references a release body uses.
fn unescape(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut rest = s;
    while let Some(i) = rest.find('&') {
        out.push_str(&rest[..i]);
        rest = &rest[i..];
        let end = rest.find(';').filter(|e| *e <= 12);
        let decoded = end.and_then(|e| {
            let name = &rest[1..e];
            let ch = match name {
                "amp" => Some('&'),
                "lt" => Some('<'),
                "gt" => Some('>'),
                "quot" => Some('"'),
                "apos" => Some('\''),
                "nbsp" => Some('\u{a0}'),
                n if n.starts_with("#x") || n.starts_with("#X") => u32::from_str_radix(&n[2..], 16)
                    .ok()
                    .and_then(char::from_u32),
                n if n.starts_with('#') => n[1..].parse().ok().and_then(char::from_u32),
                _ => None,
            };
            ch.map(|c| (c, e + 1))
        });
        match decoded {
            Some((c, used)) => {
                out.push(c);
                rest = &rest[used..];
            }
            None => {
                out.push('&');
                rest = &rest[1..];
            }
        }
    }
    out.push_str(rest);
    out
}

enum Tok {
    Start(String),
    End(String),
    Data(String),
}

/// Byte-wise, ASCII case-insensitive search; returns the offset of the first match.
fn find_ascii_ci(hay: &[u8], needle: &[u8]) -> Option<usize> {
    hay.windows(needle.len())
        .position(|w| w.eq_ignore_ascii_case(needle))
}

/// A forgiving tokenizer: tags, comments and declarations; script and style bodies are skipped whole.
fn tokens(html: &str) -> Vec<Tok> {
    let mut out = Vec::new();
    let mut i = 0;
    let b = html.as_bytes();
    let mut data_from = 0;
    let flush = |out: &mut Vec<Tok>, from: usize, to: usize| {
        if to > from {
            out.push(Tok::Data(unescape(&html[from..to])));
        }
    };
    while i < b.len() {
        if b[i] != b'<' {
            i += 1;
            continue;
        }
        let rest = &html[i..];
        if rest.starts_with("<!--") {
            flush(&mut out, data_from, i);
            i = rest.find("-->").map_or(b.len(), |e| i + e + 3);
        } else if rest.starts_with("<!") || rest.starts_with("<?") {
            flush(&mut out, data_from, i);
            i = rest.find('>').map_or(b.len(), |e| i + e + 1);
        } else {
            let closing = rest.starts_with("</");
            let name_at = i + if closing { 2 } else { 1 };
            let name: String = html[name_at..]
                .chars()
                .take_while(|c| c.is_ascii_alphanumeric() || *c == '-' || *c == ':')
                .collect();
            if name.is_empty() || !name.chars().next().unwrap().is_ascii_alphabetic() {
                i += 1; // a bare "<" is just text
                continue;
            }
            flush(&mut out, data_from, i);
            let (mut j, mut quote) = (name_at + name.len(), None::<u8>);
            while j < b.len() {
                match (quote, b[j]) {
                    (Some(q), c) if c == q => quote = None,
                    (None, b'"' | b'\'') => quote = Some(b[j]),
                    (None, b'>') => break,
                    _ => {}
                }
                j += 1;
            }
            i = (j + 1).min(b.len());
            let name = name.to_lowercase();
            if closing {
                out.push(Tok::End(name));
            } else if name == "script" || name == "style" {
                out.push(Tok::Start(name.clone()));
                // ASCII-only, case-insensitive search: keeps byte offsets valid in `html`.
                let close = format!("</{name}");
                let at = find_ascii_ci(&b[i..], close.as_bytes()).map_or(b.len(), |e| i + e);
                i = at;
            } else {
                out.push(Tok::Start(name));
            }
        }
        data_from = i;
    }
    flush(&mut out, data_from, b.len());
    out
}

struct Section {
    title: String,
    items: Vec<String>,
}

/// A release body (HTML, as GitHub renders it) as [{"title", "items"}]: headings start a section, list items fill it.
pub fn notes_from_html(html: &str) -> Vec<Value> {
    let (mut sections, mut paragraphs): (Vec<Section>, Vec<String>) = (vec![], vec![]);
    let (mut heading, mut para) = (None::<Vec<String>>, None::<Vec<String>>);
    let (mut items, mut skip): (Vec<Vec<String>>, usize) = (vec![], 0);
    for t in tokens(html) {
        match t {
            Tok::Start(n) if n == "script" || n == "style" => skip += 1,
            Tok::Start(n) if matches!(n.as_str(), "h1" | "h2" | "h3" | "h4" | "h5" | "h6") => {
                heading = Some(vec![])
            }
            Tok::Start(n) if n == "li" => items.push(vec![]),
            Tok::Start(n) if n == "p" && items.is_empty() && heading.is_none() => {
                para = Some(vec![])
            }
            Tok::End(n) if n == "script" || n == "style" => skip = skip.saturating_sub(1),
            Tok::End(n) if matches!(n.as_str(), "h1" | "h2" | "h3" | "h4" | "h5" | "h6") => {
                if let Some(h) = heading.take() {
                    sections.push(Section {
                        title: clean(&h, MAX_TITLE_CHARS),
                        items: vec![],
                    });
                }
            }
            Tok::End(n) if n == "li" => {
                if let Some(buf) = items.pop() {
                    let text = clean(&buf, MAX_ITEM_CHARS);
                    if !text.is_empty() {
                        if sections.is_empty() {
                            sections.push(Section {
                                title: String::new(),
                                items: vec![],
                            });
                        }
                        sections.last_mut().unwrap().items.push(text);
                    }
                }
            }
            Tok::End(n) if n == "p" => {
                if let Some(p) = para.take() {
                    let text = clean(&p, MAX_ITEM_CHARS);
                    if !text.is_empty() {
                        paragraphs.push(text);
                    }
                }
            }
            Tok::Data(d) if skip == 0 => {
                if let Some(h) = heading.as_mut() {
                    h.push(d);
                } else if let Some(i) = items.last_mut() {
                    i.push(d);
                } else if let Some(p) = para.as_mut() {
                    p.push(d);
                }
            }
            _ => {}
        }
    }
    let mut kept: Vec<Section> = sections
        .into_iter()
        .filter(|s| !s.items.is_empty())
        .collect();
    if kept.is_empty() && !paragraphs.is_empty() {
        kept = vec![Section {
            title: String::new(),
            items: paragraphs.into_iter().take(3).collect(),
        }];
    }
    let (mut out, mut total) = (vec![], 0usize);
    for s in kept.into_iter().take(MAX_SECTIONS) {
        let items: Vec<String> = s
            .items
            .into_iter()
            .take(MAX_ITEMS.min(MAX_TOTAL - total))
            .collect();
        if !items.is_empty() {
            total += items.len();
            out.push(json!({"title": s.title, "items": items}));
        }
    }
    out
}

/// {version: {version, date, sections, source}} for every release in the Atom feed that has notes.
pub fn parse_feed(data: &[u8]) -> Result<Map<String, Value>, String> {
    static UNSAFE: std::sync::LazyLock<regex::bytes::Regex> = std::sync::LazyLock::new(|| {
        regex::bytes::Regex::new(r"(?i)<!\s*(DOCTYPE|ENTITY)").unwrap()
    });
    if data.len() > MAX_FEED || UNSAFE.is_match(data) {
        return Err("unexpected feed".into()); // no DTDs and no entities: nothing to expand
    }
    let text = std::str::from_utf8(data).map_err(|_| "unreadable feed")?;
    let doc = roxmltree::Document::parse(text).map_err(|_| "unreadable feed")?;
    let mut found = Map::new();
    for entry in doc.descendants().filter(|n| {
        n.is_element() && n.tag_name().namespace() == Some(ATOM) && n.tag_name().name() == "entry"
    }) {
        let href = entry
            .children()
            .filter(|c| {
                c.is_element()
                    && c.tag_name().namespace() == Some(ATOM)
                    && c.tag_name().name() == "link"
            })
            .filter_map(|l| l.attribute("href"))
            .find(|h| h.contains("/releases/tag/"))
            .unwrap_or("");
        let last = href.trim_end_matches('/').rsplit('/').next().unwrap_or("");
        let tag = url::form_urlencoded::parse(format!("x={}", last.replace('+', "%2B")).as_bytes())
            .next()
            .map(|(_, v)| v.into_owned())
            .unwrap_or_default();
        let version = tag.strip_prefix(['v', 'V']).unwrap_or(&tag).to_string();
        if parse_version(&version).is_none() || found.contains_key(&version) {
            continue;
        }
        let content = child(entry, "content").and_then(|c| c.text()).unwrap_or("");
        let sections = notes_from_html(content);
        if sections.is_empty() {
            continue;
        }
        let day: String = child(entry, "updated")
            .and_then(|c| c.text())
            .unwrap_or("")
            .chars()
            .take(10)
            .collect();
        let dated = day.len() == 10
            && day.char_indices().all(|(i, c)| {
                if i == 4 || i == 7 {
                    c == '-'
                } else {
                    c.is_ascii_digit()
                }
            });
        found.insert(
            version.clone(),
            json!({"version": version, "date": if dated { day } else { String::new() },
                "sections": sections, "source": "github"}),
        );
    }
    Ok(found)
}

fn child<'a, 'b>(n: roxmltree::Node<'a, 'b>, name: &str) -> Option<roxmltree::Node<'a, 'b>> {
    n.children().find(|c| {
        c.is_element() && c.tag_name().namespace() == Some(ATOM) && c.tag_name().name() == name
    })
}

pub struct ReleaseNotes {
    file: PathBuf,
    pub enabled: Box<dyn Fn() -> bool + Send + Sync>,
    pub identity: Box<dyn Fn() -> (String, String) + Send + Sync>,
    pub fetch: Fetcher,
    pub now: Box<dyn Fn() -> f64 + Send + Sync>,
    lock: Mutex<()>,
}

struct Data {
    fetched_at: f64,
    ok: bool,
    entries: Map<String, Value>,
}

impl ReleaseNotes {
    pub fn new(dir: &Path) -> Self {
        Self {
            file: dir.join("release_notes.json"),
            enabled: Box::new(|| true),
            identity: Box::new(crate::updater::default_identity),
            fetch: Fetcher::default(),
            now: Box::new(vx_core::now),
            lock: Mutex::new(()),
        }
    }

    /// The published notes for exactly this version, or None (the page then shows its bundled text). Never fails.
    /// `"latest"` answers the newest published release instead (Home's changelog card and the News carousel).
    pub fn get(&self, version: &str) -> Option<Value> {
        let latest = version == "latest";
        if (!latest && parse_version(version).is_none()) || !(self.enabled)() {
            return None;
        }
        let repo = (self.identity)().0.trim().to_string();
        if !REPO.is_match(&repo) {
            return None;
        }
        let data = {
            let _g = self.lock.lock().unwrap_or_else(|e| e.into_inner());
            let mut data = self.load(&repo);
            let age = (self.now)() - data.fetched_at;
            let limit = if data.ok { FRESH } else { RETRY };
            if !(0.0..limit).contains(&age) {
                data = self.refresh(&repo, data);
            }
            data
        };
        let entry = if latest {
            data.entries
                .iter()
                .filter_map(|(v, e)| Some((parse_version(v)?, e)))
                .max_by(|a, b| a.0.cmp(&b.0))
                .map(|(_, e)| e)
        } else {
            data.entries.get(version)
        };
        entry
            .filter(|e| e["sections"].as_array().is_some_and(|s| !s.is_empty()))
            .cloned()
    }

    fn load(&self, repo: &str) -> Data {
        let empty = Data {
            fetched_at: 0.0,
            ok: false,
            entries: Map::new(),
        };
        // a damaged or missing file only means the next read fetches again
        let Some(v) = std::fs::read_to_string(&self.file)
            .ok()
            .and_then(|t| serde_json::from_str::<Value>(&t).ok())
        else {
            return empty;
        };
        // saved by another app version: stale at once (this version's notes may be new), still there when offline
        let same_app = v["app"] == VERSION;
        match (
            v["repo"].as_str(),
            v["entries"].as_object(),
            v["fetched_at"].as_f64(),
        ) {
            (Some(r), Some(e), Some(f)) if r == repo => Data {
                fetched_at: if same_app { f } else { 0.0 },
                ok: v["ok"] == json!(true),
                entries: e.clone(),
            },
            _ => empty,
        }
    }

    fn refresh(&self, repo: &str, old: Data) -> Data {
        let fetched = self
            .fetch
            .get(&FEED.replace("{repo}", repo), MAX_FEED as u64, None, None)
            .map_err(|e| e.message)
            .and_then(|b| parse_feed(&b));
        let data = match fetched {
            Ok(fetched) => {
                // the feed lists only the newest releases: an older installed version keeps its saved notes
                let mut entries = old.entries;
                entries.extend(fetched);
                Data {
                    fetched_at: (self.now)(),
                    ok: true,
                    entries,
                }
            }
            Err(e) => {
                // offline, rate limited, no release yet: keep what we had and try again later
                tracing::info!("Release notes not refreshed: {e}");
                Data {
                    fetched_at: (self.now)(),
                    ok: false,
                    entries: old.entries,
                }
            }
        };
        let doc = json!({"app": VERSION, "repo": repo, "fetched_at": data.fetched_at, "ok": data.ok, "entries": data.entries});
        let save = || -> std::io::Result<()> {
            if let Some(p) = self.file.parent() {
                std::fs::create_dir_all(p)?;
            }
            let tmp = self.file.with_extension("tmp");
            std::fs::write(&tmp, doc.to_string())?;
            vx_core::fsutil::replace_file(&tmp, &self.file)
        };
        if save().is_err() {
            tracing::warn!("Could not save the release notes");
        }
        data
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn script_body_with_non_ascii_uppercase_does_not_panic() {
        // "İ" lowercases to a longer byte sequence, which used to shift offsets.
        let html = "<h2>Fixed</h2><ul><li>One</li></ul><script>İİİİ</SCRIPT><p>After</p>";
        let notes = notes_from_html(html);
        assert!(!notes.is_empty());
        assert!(serde_json::to_string(&notes).unwrap().contains("One"));
        let text = serde_json::to_string(&notes).unwrap();
        assert!(!text.contains("SCRIPT") && !text.contains('İ'));
    }
}
