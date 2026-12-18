//! crash.py: crash history and the crash analyzer. When a game exits badly, the newest crash report (or the end of the
//! console) is read for a one-line summary, the mods it blames and a signature that stays the same when the same thing
//! crashes again. History lives in `instances/<id>/crashes.json` (newest 20). Everything read from a report is
//! untrusted text: lengths are capped and home folders are replaced before anything is stored or shown.

use crate::crash_reason::{explain, ReasonCtx};
use regex::Regex;
use serde_json::{json, Value};
use sha1::{Digest, Sha1};
use std::path::{Path, PathBuf};
use std::sync::{Arc, LazyLock, Mutex};
use vx_content::textconfig::splitlines;
use vx_core::fsutil::{read_json, write_json};
use vx_core::VxResult;
use vx_game::instances::Instances;

pub const KEEP: usize = 20;
pub const GOOD_RUN_SECONDS: f64 = 60.0; // a run this long that ends cleanly clears the crash streak
pub const MAX_REPORT: usize = 512 * 1024;
const MODID: &str = r"[A-Za-z0-9_.\-]{1,100}";
static SUSPECT: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(&format!(
        r"^\s*(?P<name>[^\n(]{{1,80}}?) \((?P<id>{MODID})\)(?:, Version: [^\n]{{0,60}})?\s*$"
    ))
    .unwrap()
});
static QUOTED: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(&format!(r"Mod '[^']{{1,80}}' \((?P<id>{MODID})\)")).unwrap());
static MIXIN: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(&format!(r"(?:for mod|from mod) (?P<id>{MODID})\b")).unwrap());
static CLASS_VERSION: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"class file version (\d+)\.").unwrap());
static EXCEPTION: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"^(?:Caused by: )?((?:[a-zA-Z_$][\w$]*\.)+[A-Z][\w$]*(?:Error|Exception))(?::\s*(.{0,200}))?$").unwrap()
});
static HOME: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(?:[A-Za-z]:\\Users\\|/home/|/Users/)[^\\/\s]+").unwrap());
static NUMBERS: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"0x[0-9a-fA-F]+|\d+").unwrap());

fn clean(text: &str, limit: usize) -> String {
    HOME.replace_all(text, "<home>")
        .trim()
        .chars()
        .take(limit)
        .collect()
}

/// `{summary, signature, culprits [mod id], hint}` from a crash report or console text.
pub fn parse_text(text: &str, exit_code: Option<i64>) -> Value {
    let text: String = text.chars().take(MAX_REPORT).collect();
    let lines = splitlines(&text, false);
    let mut culprits: Vec<String> = vec![];
    let mut suspects = false;
    for line in &lines {
        if line.contains("Suspected Mod") {
            suspects = true;
            let rest = line.split_once(':').map(|x| x.1).unwrap_or("");
            if let Some(m) = SUSPECT.captures(rest) {
                culprits.push(m["id"].to_string());
            }
            continue;
        }
        if suspects {
            if let Some(m) = SUSPECT.captures(line) {
                culprits.push(m["id"].to_string());
            } else if line.trim().is_empty() || !line.starts_with([' ', '\t']) {
                suspects = false;
            }
        }
        for rx in [&*QUOTED, &*MIXIN] {
            for m in rx.captures_iter(line) {
                culprits.push(m["id"].to_string());
            }
        }
    }
    let mut seen = std::collections::HashSet::new();
    let culprits: Vec<String> = culprits
        .into_iter()
        .filter(|c| seen.insert(c.clone()))
        .filter(|c| {
            ![
                "minecraft",
                "java",
                "fabricloader",
                "forge",
                "neoforge",
                "quilt_loader",
            ]
            .contains(&c.as_str())
        })
        .take(6)
        .collect();
    let description = lines
        .iter()
        .find(|l| l.starts_with("Description:"))
        .map(|l| l.split_once(':').unwrap().1.trim().to_string())
        .unwrap_or_default();
    let exception = lines.iter().find_map(|l| {
        EXCEPTION.captures(l.trim()).map(|m| {
            (
                m[1].to_string(),
                m.get(2).map(|x| x.as_str().to_string()).unwrap_or_default(),
            )
        })
    });
    let hint = if let Some(v) = CLASS_VERSION.captures(&text) {
        format!(
            "Something was built for Java {}; this instance runs an older Java.",
            v[1].parse::<i64>().unwrap_or(0) - 44
        )
    } else if text.contains("OutOfMemoryError") {
        "The game ran out of memory. Give it more in the instance settings.".into()
    } else if text.contains("Could not reserve enough space")
        || text.contains("Invalid maximum heap size")
    {
        "Java could not reserve that much memory. Lower the Memory setting.".into()
    } else if text.contains("Incompatible mods found")
        || (text.contains("requires version") && text.contains("of mod"))
    {
        "The loader reports mods that need other mods or versions.".into()
    } else {
        String::new()
    };
    let first = if !description.is_empty() {
        description.clone()
    } else if let Some((c, m)) = &exception {
        format!("{}: {m}", c.rsplit('.').next().unwrap_or(""))
    } else if let Some(c) = exit_code {
        format!("exit code {c}")
    } else {
        "unknown error".into()
    };
    let summary = clean(&first, 200);
    let basis = match &exception {
        Some((c, m)) => format!("{c}:{}", NUMBERS.replace_all(m, "#")),
        None => {
            let b = if !description.is_empty() {
                description.clone()
            } else if !hint.is_empty() {
                hint.clone()
            } else {
                format!(
                    "exit {}",
                    exit_code
                        .map(|c| c.to_string())
                        .unwrap_or_else(|| "None".into())
                )
            };
            NUMBERS.replace_all(&b, "#").into_owned()
        }
    };
    let sig = hex::encode(Sha1::digest(basis.as_bytes()));
    json!({"summary": summary, "signature": &sig[..12], "culprits": culprits, "hint": hint})
}

/// Modification time in seconds since the epoch.
fn mtime(p: &Path) -> Option<f64> {
    std::fs::metadata(p)
        .and_then(|m| m.modified())
        .ok()
        .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
        .map(|d| d.as_secs_f64())
}

/// The first `MAX_REPORT` bytes of a file, decoded leniently.
fn read_capped(p: &Path) -> Option<String> {
    use std::io::Read;
    let mut buf = vec![];
    std::fs::File::open(p)
        .and_then(|f| f.take(MAX_REPORT as u64).read_to_end(&mut buf))
        .ok()?;
    Some(String::from_utf8_lossy(&buf).into_owned())
}

pub type OnCrash = Box<dyn Fn(&str, &str, &Value) + Send + Sync>;

pub struct Crashes {
    pub instances: Arc<Instances>,
    /// (instance id, name, parsed) -> notification
    pub on_crash: Mutex<Option<OnCrash>>,
    lock: Mutex<()>,
}

impl Crashes {
    pub fn new(instances: Arc<Instances>) -> Self {
        Self {
            instances,
            on_crash: Mutex::new(None),
            lock: Mutex::new(()),
        }
    }

    fn file(&self, id: &str) -> VxResult<PathBuf> {
        Ok(self
            .instances
            .game_dir(id)?
            .parent()
            .unwrap()
            .join("crashes.json"))
    }

    pub fn history(&self, id: &str) -> Vec<Value> {
        let Ok(f) = self.file(id) else { return vec![] };
        read_json(&f)
            .and_then(|d| d["entries"].as_array().cloned())
            .map(|r| r.into_iter().filter(Value::is_object).collect())
            .unwrap_or_default()
    }

    fn save(&self, id: &str, rows: &[Value]) -> VxResult<()> {
        let keep = &rows[rows.len().saturating_sub(KEEP)..];
        write_json(
            &self.file(id)?,
            &json!({"version": 1, "entries": keep}),
            false,
        )
    }

    fn report(&self, id: &str, since: f64) -> (String, Option<String>) {
        let Ok(game) = self.instances.game_dir(id) else {
            return (String::new(), None);
        };
        let Ok(rd) = std::fs::read_dir(game.join("crash-reports")) else {
            return (String::new(), None);
        };
        let mut reports: Vec<(f64, PathBuf)> = rd
            .flatten()
            .map(|e| e.path())
            .filter(|p| {
                p.is_file()
                    && p.file_name().is_some_and(|n| {
                        let n = n.to_string_lossy();
                        n.starts_with("crash-") && n.ends_with(".txt")
                    })
            })
            .filter_map(|p| mtime(&p).filter(|t| *t >= since - 5.0).map(|t| (t, p)))
            .collect();
        reports.sort_by(|a, b| a.0.total_cmp(&b.0));
        let Some((_, last)) = reports.last() else {
            return (String::new(), None);
        };
        let mut buf = vec![];
        use std::io::Read;
        if std::fs::File::open(last)
            .and_then(|f| f.take(MAX_REPORT as u64).read_to_end(&mut buf))
            .is_err()
        {
            return (String::new(), None);
        }
        (
            String::from_utf8_lossy(&buf).into_owned(),
            last.file_name().map(|n| n.to_string_lossy().into_owned()),
        )
    }

    /// The newest `hs_err_pid*.log` the JVM wrote during this run, next to the game.
    fn hs_err(&self, id: &str, since: f64) -> Option<String> {
        let game = self.instances.game_dir(id).ok()?;
        let newest = std::fs::read_dir(game)
            .ok()?
            .flatten()
            .map(|e| e.path())
            .filter(|p| {
                p.is_file()
                    && p.file_name().is_some_and(|n| {
                        let n = n.to_string_lossy();
                        n.starts_with("hs_err_pid") && n.ends_with(".log")
                    })
            })
            .filter_map(|p| mtime(&p).filter(|t| *t >= since - 5.0).map(|t| (t, p)))
            .max_by(|a, b| a.0.total_cmp(&b.0))?;
        read_capped(&newest.1)
    }

    /// The plain-language reason for a crash: the rules first, then the parser's hint when no rule knew the crash.
    fn reason(
        &self,
        id: &str,
        started: f64,
        text: &str,
        exit_code: i64,
        parsed: &Value,
    ) -> Option<Value> {
        let memory_mb = self
            .instances
            .get(id)
            .ok()
            .and_then(|i| i["memory_mb"].as_i64())
            .unwrap_or(4096);
        let ctx = ReasonCtx {
            memory_mb,
            system_mb: vx_core::osutil::total_memory_mb().map(|m| m as i64),
            java_major: None,
        };
        let culprits: Vec<String> = parsed["culprits"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|c| c.as_str().map(String::from))
            .collect();
        let hs = self.hs_err(id, started);
        explain(text, hs.as_deref(), Some(exit_code), &culprits, &ctx).or_else(|| {
            let hint = parsed["hint"].as_str().unwrap_or("");
            (!hint.is_empty()).then(|| json!({"line": hint, "kind": "hint"}))
        })
    }

    /// Called when a game ends. Never fails: a failure here must not hide the real exit.
    /// Returns the crash's plain-language reason (`{line, kind, fix?}`), or None for a clean run or an unknown crash.
    /// The reason is also stored on the crash row and passed to `on_crash` as `parsed["reason"]`.
    pub fn record_exit(
        &self,
        id: &str,
        started: f64,
        exit_code: i64,
        crashed: bool,
        console: &[String],
    ) -> Option<Value> {
        let parsed = {
            let _g = self.lock.lock().unwrap();
            let mut rows = self.history(id);
            if !crashed {
                if vx_core::now() - started >= GOOD_RUN_SECONDS {
                    rows.push(json!({"time": vx_core::now(), "ok": true}));
                    if let Err(e) = self.save(id, &rows) {
                        tracing::warn!("Could not record the run: {}", e.message);
                    }
                }
                return None;
            }
            let (text, name) = self.report(id, started);
            let text = if text.is_empty() {
                console[console.len().saturating_sub(300)..].join("\n")
            } else {
                text
            };
            let mut parsed = parse_text(&text, Some(exit_code));
            let reason = self.reason(id, started, &text, exit_code, &parsed);
            parsed["reason"] = reason.unwrap_or(Value::Null);
            let mut row = json!({"time": vx_core::now(), "exit_code": exit_code, "report": name});
            for (k, v) in parsed.as_object().unwrap() {
                row[k] = v.clone();
            }
            rows.push(row);
            if let Err(e) = self.save(id, &rows) {
                tracing::warn!("Could not record the crash: {}", e.message);
            }
            parsed
        };
        if let Some(f) = self.on_crash.lock().unwrap().as_ref() {
            let name = self
                .instances
                .get(id)
                .ok()
                .and_then(|i| i["name"].as_str().map(String::from))
                .unwrap_or_default();
            f(id, &name, &parsed);
        }
        let reason = parsed["reason"].clone();
        (!reason.is_null()).then_some(reason)
    }

    /// The newest crash since the last good run, for the Issues panel.
    pub fn last(&self, id: &str) -> Value {
        let mut streak: Vec<Value> = vec![];
        for e in self.history(id) {
            if e["ok"] == true {
                streak.clear()
            } else {
                streak.push(e)
            }
        }
        streak.pop().unwrap_or(Value::Null)
    }
}
