//! diagnostics.py: redacted diagnostics: a zip the person can attach to a bug report. Built in memory, previewed, then
//! saved on request. Nothing is uploaded. Every text goes through `redact_counted` (tokens, keys, e-mails, user names in
//! paths and the names of the player profiles); the preview lists each file with how many things were masked and shows the
//! system text in full, so what is saved is what was looked at.

use serde_json::{json, Value};
use std::collections::HashMap;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use vx_core::audit::AuditLog;
use vx_core::config::microsoft_login_enabled;
use vx_core::context::AppContext;
use vx_core::release_info::{APP_NAME, VERSION};
use vx_core::security::redact_counted;
use vx_core::{VxError, VxResult};
use vx_game::accounts::store::Accounts;
use vx_game::instances::Instances;
use vx_game::launch::java::JavaManager;
use vx_net::hosts::ALLOWED_HOSTS;

const MAX_LOG: u64 = 1_000_000;
const MAX_CRASH: u64 = 200_000;
const CRASH_FILES: usize = 3;
const TTL: f64 = 600.0;

struct Held {
    files: Vec<(String, Vec<u8>)>,
    time: f64,
}

pub struct Diagnostics {
    pub ctx: Arc<AppContext>,
    pub accounts: Arc<Accounts>,
    pub instances: Arc<Instances>,
    pub java: Arc<JavaManager>,
    pub audit: Arc<AuditLog>,
    held: Mutex<HashMap<String, Held>>,
}

impl Diagnostics {
    pub fn new(
        ctx: Arc<AppContext>,
        accounts: Arc<Accounts>,
        instances: Arc<Instances>,
        java: Arc<JavaManager>,
        audit: Arc<AuditLog>,
    ) -> Self {
        Self {
            ctx,
            accounts,
            instances,
            java,
            audit,
            held: Mutex::new(HashMap::new()),
        }
    }

    fn names(&self) -> Vec<String> {
        let list = self.accounts.list();
        let mut out = vec![];
        for a in list["accounts"].as_array().into_iter().flatten() {
            for k in ["name", "uuid", "id"] {
                if let Some(s) = a[k].as_str().filter(|s| s.chars().count() >= 3) {
                    out.push(s.to_string())
                }
            }
        }
        out
    }

    fn system(&self) -> String {
        let c = &self.ctx;
        let found = self.instances.list().0;
        let status = c.secrets.status();
        let keys: Vec<String> = status
            .as_object()
            .into_iter()
            .flatten()
            .filter(|(_, v)| vx_core::bridge::truthy(v))
            .map(|(k, _)| k.clone())
            .collect();
        let mut lines = vec![
            format!("{APP_NAME} {VERSION}"),
            format!("Platform: {}", std::env::consts::OS),
            format!("Backend: Rust {}", env!("CARGO_PKG_VERSION")),
            format!(
                "Memory: {} MB",
                vx_core::osutil::total_memory_mb()
                    .map(|m| m.to_string())
                    .unwrap_or_else(|| "None".into())
            ),
            format!("Time: {}", chrono_like_now()),
            String::new(),
            format!(
                "Features: microsoft_login={}",
                if microsoft_login_enabled() {
                    "on"
                } else {
                    "off"
                }
            ),
            format!(
                "Keys configured: {}",
                if keys.is_empty() {
                    "none".into()
                } else {
                    keys.join(", ")
                }
            ),
            format!("Trusted download sites: {}", ALLOWED_HOSTS.join(", ")),
            String::new(),
            "Java runtimes:".into(),
        ];
        for j in self.java.list() {
            lines.push(format!(
                "  Java {} ({}, {}) {}",
                vx_content::pystr(&j["major"]),
                j["arch"].as_str().unwrap_or(""),
                if vx_core::bridge::truthy(&j["managed"]) {
                    "managed"
                } else {
                    "system"
                },
                j["path"].as_str().unwrap_or("")
            ));
        }
        lines.push(String::new());
        lines.push(format!("Instances: {}", found.len()));
        for (n, i) in found.iter().enumerate() {
            let id = i["id"].as_str().unwrap_or("");
            let mods = self
                .instances
                .game_dir(id)
                .ok()
                .and_then(|g| std::fs::read_dir(g.join("mods")).ok())
                .map(|rd| {
                    rd.flatten()
                        .filter(|e| e.file_name().to_string_lossy().ends_with(".jar"))
                        .count()
                })
                .unwrap_or(0);
            let s = |k: &str| i[k].as_str().unwrap_or("").to_string();
            lines.push(format!(
                "  #{}: {} Minecraft {} loader={} {} memory={}MB mods={mods} jvm_args={} java={}",
                n + 1,
                if s("type").is_empty() {
                    "vanilla".into()
                } else {
                    s("type")
                },
                s("mc_version"),
                if s("loader").is_empty() {
                    "none".into()
                } else {
                    s("loader")
                },
                s("loader_version"),
                vx_content::pystr(&i["memory_mb"]),
                if s("jvm_args").is_empty() {
                    "default"
                } else {
                    "custom"
                },
                if s("java_path").is_empty() {
                    "managed"
                } else {
                    "custom"
                }
            ));
        }
        lines.push(String::new());
        lines.push("Settings:".into());
        lines.push(
            vx_core::pyjson::dumps(&sorted(&c.config.get()), vx_core::pyjson::Style::Default)
                .chars()
                .take(6000)
                .collect(),
        );
        lines.join("\n")
    }

    fn tail(path: &std::path::Path, limit: u64) -> String {
        use std::io::{Read, Seek, SeekFrom};
        let Ok(mut f) = std::fs::File::open(path) else {
            return String::new();
        };
        let size = f.metadata().map(|m| m.len()).unwrap_or(0);
        let _ = f.seek(SeekFrom::Start(size.saturating_sub(limit)));
        let mut b = vec![];
        let _ = f.read_to_end(&mut b);
        String::from_utf8_lossy(&b).into_owned()
    }

    pub fn preview(&self) -> Value {
        let names = self.names();
        let name_refs: Vec<&str> = names.iter().map(String::as_str).collect();
        let mut raw: Vec<(String, String)> = vec![("system.txt".into(), self.system())];
        let logs = self.ctx.paths.logs_dir();
        for n in ["launcher.log", "launcher.log.1"] {
            let t = Self::tail(&logs.join(n), MAX_LOG);
            if !t.is_empty() {
                raw.push((n.into(), t))
            }
        }
        for path in newest_crashes(&logs, CRASH_FILES) {
            let t = Self::tail(&path, MAX_CRASH);
            if let Some(name) = path.file_name().map(|n| n.to_string_lossy().into_owned()) {
                if !t.is_empty() {
                    raw.push((name, t))
                }
            }
        }
        let audit: Vec<String> = self
            .audit
            .tail(500)
            .iter()
            .rev()
            .map(|e| e.to_string())
            .collect();
        if !audit.is_empty() {
            raw.push(("audit.log".into(), audit.join("\n")))
        }
        let startup = Self::tail(&self.ctx.paths.root.join("startup.json"), 64_000);
        if !startup.is_empty() {
            raw.push(("startup.json".into(), startup))
        }
        let (mut files, mut listing, mut total) = (vec![], vec![], 0usize);
        for (name, text) in raw {
            let (clean, n) = redact_counted(&text, &name_refs);
            let bytes = clean.into_bytes();
            listing.push(json!({"name": name, "size": bytes.len(), "redactions": n}));
            total += n;
            files.push((name, bytes));
        }
        let handle = uuid::Uuid::new_v4().simple().to_string()[..16].to_string();
        let system: String = String::from_utf8_lossy(&files[0].1)
            .chars()
            .take(12000)
            .collect();
        let now = vx_core::now();
        let mut held = self.held.lock().unwrap();
        held.retain(|_, v| now - v.time < TTL);
        held.clear(); // one preview at a time
        held.insert(handle.clone(), Held { files, time: now });
        json!({"handle": handle, "files": listing, "redactions": total, "system": system,
            "notes": ["Player profile names are replaced, and so are tokens, keys, e-mail addresses and your user name inside paths.",
                "Instance names and mod names are kept, because they help to find a problem. Check the text above before you share the file."]})
    }

    pub fn save(&self, handle: &Value) -> VxResult<Value> {
        let Some(h) = handle.as_str() else {
            return Err(VxError::validation("Bad preview handle"));
        };
        let held = self.held.lock().unwrap();
        let Some(held) = held.get(h) else {
            return Err(VxError::not_found(
                "That preview has expired. Preview the diagnostics again.",
            ));
        };
        let name = format!("vortexmc-diagnostics-{}.zip", stamp());
        let mut z = zip::ZipWriter::new(std::io::Cursor::new(vec![]));
        let o = zip::write::SimpleFileOptions::default()
            .compression_method(zip::CompressionMethod::Deflated);
        for (f, data) in &held.files {
            z.start_file(f, o)
                .and_then(|_| z.write_all(data).map_err(Into::into))
                .map_err(|e| VxError::fs(format!("Could not save the diagnostics: {e}")))?;
        }
        let buf = z
            .finish()
            .map_err(|e| VxError::fs(e.to_string()))?
            .into_inner();
        let out = self.ctx.paths.exports_dir();
        std::fs::create_dir_all(&out)
            .and_then(|_| std::fs::write(out.join(&name), &buf))
            .map_err(|e| VxError::fs(format!("Could not save the diagnostics: {e}")))?;
        self.audit.record(
            "export_diagnostics",
            &[("name", json!(name)), ("size", json!(buf.len()))],
        );
        Ok(json!({"name": name, "size": buf.len(), "folder": "exports"}))
    }
}

/// The newest `crash-<millis>.txt` files in the logs folder (written by `vx-shell::crash`), newest first.
fn newest_crashes(logs: &Path, keep: usize) -> Vec<PathBuf> {
    let Ok(entries) = std::fs::read_dir(logs) else {
        return vec![];
    };
    let mut found: Vec<(u128, PathBuf)> = entries
        .flatten()
        .filter_map(|e| {
            let name = e.file_name().to_string_lossy().into_owned();
            let stamp = name
                .strip_prefix("crash-")?
                .strip_suffix(".txt")?
                .parse::<u128>()
                .ok()?;
            Some((stamp, e.path()))
        })
        .collect();
    found.sort_by_key(|f| std::cmp::Reverse(f.0));
    found.into_iter().take(keep).map(|(_, p)| p).collect()
}

fn sorted(v: &Value) -> Value {
    match v {
        Value::Object(m) => {
            let mut k: Vec<_> = m.iter().collect();
            k.sort_by(|a, b| a.0.cmp(b.0));
            Value::Object(k.into_iter().map(|(k, v)| (k.clone(), sorted(v))).collect())
        }
        Value::Array(a) => Value::Array(a.iter().map(sorted).collect()),
        o => o.clone(),
    }
}

fn stamp() -> String {
    let t = time::OffsetDateTime::now_local().unwrap_or_else(|_| time::OffsetDateTime::now_utc());
    format!(
        "{:04}{:02}{:02}-{:02}{:02}{:02}",
        t.year(),
        u8::from(t.month()),
        t.day(),
        t.hour(),
        t.minute(),
        t.second()
    )
}

fn chrono_like_now() -> String {
    let t = time::OffsetDateTime::now_local().unwrap_or_else(|_| time::OffsetDateTime::now_utc());
    format!(
        "{:04}-{:02}-{:02} {:02}:{:02}:{:02} {:+03}{:02}",
        t.year(),
        u8::from(t.month()),
        t.day(),
        t.hour(),
        t.minute(),
        t.second(),
        t.offset().whole_hours(),
        t.offset().minutes_past_hour().abs()
    )
}
