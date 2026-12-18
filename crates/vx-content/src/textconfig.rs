//! core/textconfig.py: small, careful edits to the game's plain-text settings: options.txt (`key:value`) and Java
//! .properties (`key=value`). Only the lines being changed are touched; comments, unknown keys, spacing, line endings
//! and undecodable bytes survive a round trip. Every write makes a timestamped backup first, then replaces atomically.
//! Undecodable bytes are carried through as U+DC80.. surrogate-escapes in Python; here as U+10FF80.. (see `ESCAPE`), so
//! a changed pack list in a file with Latin-1 bytes keeps those bytes exactly.

use serde_json::Value;
use std::path::{Path, PathBuf};
use vx_core::{VxError, VxResult};

pub const MAX_FILE: u64 = 4 * 1024 * 1024;
pub const MAX_LIST: usize = 2000;
pub const KEEP_BACKUPS: usize = 10;

#[derive(Clone, Copy, PartialEq)]
pub enum Enc {
    Utf8,
    Latin1,
}

/// Python decodes options.txt as UTF-8 with `surrogateescape`: a byte that is not valid UTF-8 becomes U+DC80+byte and goes
/// back out unchanged. A Rust `String` cannot hold a lone surrogate, so such a byte is carried as the private-use
/// character U+10FF00+byte instead (the same round trip; text that really contains those characters is not expected).
const ESCAPE: u32 = 0x10FF00;

fn decode(b: &[u8], e: Enc) -> String {
    match e {
        Enc::Latin1 => b.iter().map(|c| *c as char).collect(),
        Enc::Utf8 => {
            let mut out = String::with_capacity(b.len());
            let mut rest = b;
            while !rest.is_empty() {
                match std::str::from_utf8(rest) {
                    Ok(s) => {
                        out.push_str(s);
                        break;
                    }
                    Err(err) => {
                        let (good, bad) = rest.split_at(err.valid_up_to());
                        out.push_str(std::str::from_utf8(good).unwrap());
                        let n = err.error_len().unwrap_or(bad.len());
                        out.extend(
                            bad[..n]
                                .iter()
                                .map(|c| char::from_u32(ESCAPE + *c as u32).unwrap()),
                        );
                        rest = &bad[n..];
                    }
                }
            }
            out
        }
    }
}

fn encode(s: &str, e: Enc) -> Vec<u8> {
    match e {
        Enc::Latin1 => s
            .chars()
            .map(|c| if (c as u32) < 256 { c as u8 } else { b'?' })
            .collect(),
        Enc::Utf8 => {
            let mut out = Vec::with_capacity(s.len());
            for c in s.chars() {
                let u = c as u32;
                if (ESCAPE + 0x80..=ESCAPE + 0xFF).contains(&u) {
                    out.push((u - ESCAPE) as u8);
                } else {
                    let mut buf = [0u8; 4];
                    out.extend_from_slice(c.encode_utf8(&mut buf).as_bytes());
                }
            }
            out
        }
    }
}

/// The file's text, or "" when it does not exist yet.
pub fn read_text(path: &Path, enc: Enc) -> VxResult<String> {
    let name = path
        .file_name()
        .map(|n| n.to_string_lossy().to_string())
        .unwrap_or_default();
    match std::fs::metadata(path) {
        Ok(m) if m.len() > MAX_FILE => Err(VxError::validation(format!(
            "{name} is too large to edit safely"
        ))),
        Ok(_) => std::fs::read(path)
            .map(|b| decode(&b, enc))
            .map_err(|e| VxError::validation(format!("Could not read {name}: {e}"))),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(String::new()),
        Err(e) => Err(VxError::validation(format!("Could not read {name}: {e}"))),
    }
}

/// A copy named with the time, in `folder`; the oldest copies of the same file go past `keep`.
pub fn backup(path: &Path, folder: &Path, keep: usize) -> VxResult<Option<PathBuf>> {
    if !path.is_file() {
        return Ok(None);
    }
    std::fs::create_dir_all(folder)?;
    let t = time::OffsetDateTime::now_local().unwrap_or_else(|_| time::OffsetDateTime::now_utc());
    let name = path.file_name().unwrap().to_string_lossy().to_string();
    let stamp = format!(
        "{:04}{:02}{:02}-{:02}{:02}{:02}-{:06}",
        t.year(),
        u8::from(t.month()),
        t.day(),
        t.hour(),
        t.minute(),
        t.second(),
        t.microsecond()
    );
    let target = folder.join(format!("{name}.{stamp}.bak"));
    std::fs::copy(path, &target)?;
    let mut olds: Vec<PathBuf> = std::fs::read_dir(folder)?
        .flatten()
        .map(|e| e.path())
        .filter(|p| {
            p.file_name().is_some_and(|n| {
                let n = n.to_string_lossy();
                n.starts_with(&format!("{name}.")) && n.ends_with(".bak")
            })
        })
        .collect();
    olds.sort();
    let n = olds.len().saturating_sub(keep);
    for o in olds.into_iter().take(n) {
        let _ = std::fs::remove_file(o);
    }
    Ok(Some(target))
}

/// Backup, then atomic replace. Nothing happens when the text is unchanged.
pub fn write_text(path: &Path, text: &str, folder: &Path, enc: Enc) -> VxResult<()> {
    if path.is_file() && read_text(path, enc)? == text {
        return Ok(());
    }
    backup(path, folder, KEEP_BACKUPS)?;
    if let Some(p) = path.parent() {
        std::fs::create_dir_all(p)?
    }
    vx_core::fsutil::write_bytes(path, &encode(text, enc))
}

fn newline(text: &str) -> &'static str {
    if text.contains("\r\n") {
        "\r\n"
    } else {
        "\n"
    }
}

/// Lines split on `\n` and `\r\n` only, as the game reads them. Unicode separators (U+2028, U+0085, ...) and
/// other control characters are ordinary text, so an edit never merges two lines.
pub fn splitlines(text: &str, keepends: bool) -> Vec<String> {
    let (mut out, mut cur) = (Vec::new(), String::new());
    let mut it = text.chars().peekable();
    while let Some(c) = it.next() {
        if c != '\n' && c != '\r' {
            cur.push(c);
            continue;
        }
        if keepends {
            cur.push(c)
        }
        if c == '\r' && it.peek() == Some(&'\n') {
            it.next();
            if keepends {
                cur.push('\n')
            }
        }
        out.push(std::mem::take(&mut cur));
    }
    if !cur.is_empty() {
        out.push(cur)
    }
    out
}

fn split_end(line: &str) -> (&str, &str) {
    let body = line.trim_end_matches(['\r', '\n']);
    (body, &line[body.len()..])
}

// --- options.txt ---
/// The value of `key`. A repeated key: the last one wins, as the game reads them.
pub fn get_option(text: &str, key: &str) -> Option<String> {
    let mut found = None;
    for line in splitlines(text, false) {
        if let Some((name, value)) = line.split_once(':') {
            if name == key {
                found = Some(value.to_string())
            }
        }
    }
    found
}

/// `text` with `key` set; a key not there yet is added at the end. Every other line stays as it was.
pub fn set_option(text: &str, key: &str, value: &str) -> VxResult<String> {
    if value.contains('\n') || value.contains('\r') {
        return Err(VxError::validation("A setting cannot hold a line break"));
    }
    let (mut out, mut seen) = (String::new(), false);
    for line in splitlines(text, true) {
        let (body, end) = split_end(&line);
        if body.contains(':') && body.split(':').next() == Some(key) {
            out.push_str(&format!("{key}:{value}{end}"));
            seen = true;
        } else {
            out.push_str(&line);
        }
    }
    if seen {
        return Ok(out);
    }
    let nl = newline(text);
    let glue = if text.is_empty() || text.ends_with(['\n', '\r']) {
        ""
    } else {
        nl
    };
    Ok(format!("{text}{glue}{key}:{value}{nl}"))
}

/// A JSON list of strings, the form of resourcePacks. A line that is not one is refused, never guessed at.
pub fn parse_list(value: Option<&str>) -> VxResult<Vec<String>> {
    let Some(v) = value.filter(|v| !v.trim().is_empty()) else {
        return Ok(vec![]);
    };
    let refuse = || {
        VxError::validation(
            "options.txt has a pack list VortexMC cannot read, so it was left alone",
        )
    };
    let data: Value = serde_json::from_str(v).map_err(|_| refuse())?;
    match data.as_array() {
        Some(a) if a.len() <= MAX_LIST && a.iter().all(Value::is_string) => {
            Ok(a.iter().map(|x| x.as_str().unwrap().to_string()).collect())
        }
        _ => Err(refuse()),
    }
}

pub fn render_list(items: &[String]) -> String {
    serde_json::to_string(items).unwrap()
}

// --- .properties ---
fn unescape(value: &str) -> String {
    let c: Vec<char> = value.chars().collect();
    let (mut out, mut i) = (String::new(), 0);
    while i < c.len() {
        if c[i] != '\\' || i + 1 >= c.len() {
            out.push(c[i]);
            i += 1;
            continue;
        }
        let d = c[i + 1];
        if d == 'u' && i + 6 <= c.len() {
            let hex: String = c[i + 2..i + 6].iter().collect();
            if let Some(ch) = u32::from_str_radix(&hex, 16).ok().and_then(char::from_u32) {
                out.push(ch);
                i += 6;
                continue;
            }
        }
        out.push(match d {
            't' => '\t',
            'n' => '\n',
            'r' => '\r',
            'f' => '\x0c',
            o => o,
        });
        i += 2;
    }
    out
}

fn escape(value: &str) -> String {
    let mut out = String::new();
    for (n, c) in value.chars().enumerate() {
        if (c == ' ' && n == 0) || "\\#!=:".contains(c) {
            out.push('\\');
            out.push(c)
        } else if c == '\t' {
            out.push_str("\\t")
        } else if c == '\n' {
            out.push_str("\\n")
        } else if c == '\r' {
            out.push_str("\\r")
        } else if c == '\x0c' {
            out.push_str("\\f")
        } else if !(' '..='~').contains(&c) {
            let mut b = [0u16; 2];
            for u in c.encode_utf16(&mut b) {
                out.push_str(&format!("\\u{u:04X}"))
            }
        } else {
            out.push(c)
        }
    }
    out
}

/// (key, raw value) of a line, or None for a comment or a blank line.
fn prop_key(body: &str) -> Option<(String, String)> {
    let line = body.trim_start();
    let first = line.chars().next()?;
    if first == '#' || first == '!' {
        return None;
    }
    let c: Vec<char> = line.chars().collect();
    let mut i = 0;
    while i < c.len() && !"=: \t".contains(c[i]) {
        i += if c[i] == '\\' { 2 } else { 1 }
    }
    let i = i.min(c.len());
    let key: String = c[..i].iter().collect();
    let mut rest: String = c[i..]
        .iter()
        .collect::<String>()
        .trim_start_matches([' ', '\t'])
        .to_string();
    if rest.starts_with(['=', ':']) {
        rest = rest[1..].trim_start_matches([' ', '\t']).to_string()
    }
    Some((unescape(&key), rest))
}

pub fn get_prop(text: &str, key: &str) -> Option<String> {
    let mut found = None;
    for line in splitlines(text, false) {
        if let Some((k, v)) = prop_key(&line) {
            if k == key {
                found = Some(unescape(&v))
            }
        }
    }
    found
}

pub fn set_prop(text: &str, key: &str, value: &str) -> String {
    let (mut out, mut seen) = (String::new(), false);
    let written = format!("{key}={}", escape(value));
    for line in splitlines(text, true) {
        let (body, end) = split_end(&line);
        if prop_key(body).is_some_and(|(k, _)| k == key) {
            out.push_str(&format!("{written}{end}"));
            seen = true
        } else {
            out.push_str(&line)
        }
    }
    if seen {
        return out;
    }
    let nl = newline(text);
    let glue = if text.is_empty() || text.ends_with(['\n', '\r']) {
        ""
    } else {
        nl
    };
    format!("{text}{glue}{written}{nl}")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn unicode_separators_are_not_line_ends() {
        let text = "a\u{2028}b\u{85}c\x0bd\ne:1\r\nf\rg";
        assert_eq!(
            splitlines(text, false),
            vec!["a\u{2028}b\u{85}c\x0bd", "e:1", "f", "g"]
        );
        assert_eq!(splitlines("x\u{2028}y\r\n", true), vec!["x\u{2028}y\r\n"]);
    }

    #[test]
    fn set_option_keeps_a_line_with_a_unicode_separator() {
        let text = "pauseOnLostFocus:true\nlang:en_us\u{2028}x\n";
        let out = set_option(text, "lang", "de_de").unwrap();
        assert_eq!(out, "pauseOnLostFocus:true\nlang:de_de\n");
        let out = set_option("note:a\u{2028}b\nkey:1\n", "key", "2").unwrap();
        assert_eq!(out, "note:a\u{2028}b\nkey:2\n");
    }
}
