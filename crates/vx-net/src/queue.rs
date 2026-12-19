//! The persistent download queue (services/download_queue.py): same sqlite file and schema as Python. The database
//! is not trusted: every row is re-checked before it becomes a download again.

use crate::hosts::url_allowed;
use crate::sqlite::{is_corrupt, open, set_aside};
use rusqlite::types::Value as Sql;
use serde_json::{json, Value};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use vx_core::audit::AuditLog;
use vx_core::security::{safe_join, safe_relative};

pub const RESUME_BASES: &[&str] = &["shared", "runtimes"];
pub const MAX_SIZE: i64 = 40 * 1024 * 1024 * 1024;
pub const STATES: &[&str] = &["queued", "active", "paused", "error", "interrupted"];
pub const KEEP_SECONDS: f64 = 14.0 * 86400.0;
pub const SCHEMA: &str = "CREATE TABLE IF NOT EXISTS downloads (
    dest TEXT PRIMARY KEY, url TEXT NOT NULL, size INTEGER, algo TEXT, digest TEXT, state TEXT NOT NULL,
    bytes_done INTEGER NOT NULL DEFAULT 0, etag TEXT, owner TEXT, grp TEXT, error TEXT,
    created REAL NOT NULL, updated REAL NOT NULL, mirrors TEXT)";

/// Most backup links kept per download.
pub const MAX_MIRRORS: usize = 8;

fn hash_len(algo: &str) -> Option<usize> {
    match algo {
        "sha1" => Some(40),
        "sha256" => Some(64),
        "sha512" => Some(128),
        "md5" => Some(32),
        _ => None,
    }
}

/// One download as the queue sees it (the downloader's Item fields).
#[derive(Debug, Clone)]
pub struct Tracked {
    pub url: String,
    pub dest: PathBuf,
    pub size: Option<u64>,
    pub algo: Option<&'static str>,
    pub digest: Option<String>,
    /// backup links, tried in order after `url` (stored as a JSON array)
    pub mirrors: Vec<String>,
}

/// A checked row.
#[derive(Debug, Clone)]
pub struct Row {
    pub dest: String,
    pub path: PathBuf,
    pub url: String,
    pub size: Option<i64>,
    pub algo: Option<String>,
    pub digest: Option<String>,
    pub state: String,
    pub bytes_done: i64,
    pub etag: Option<String>,
    pub owner: String,
    pub group: String,
    pub error: String,
    pub resumable: bool,
    pub mirrors: Vec<String>,
}

pub type HostOk = Arc<dyn Fn(&str) -> bool + Send + Sync>;

pub struct DownloadQueue {
    pub db: PathBuf,
    pub root: PathBuf,
    audit: Option<Arc<AuditLog>>,
    host_ok: HostOk,
    lock: Mutex<bool>,
}

impl DownloadQueue {
    pub fn new(
        db: impl Into<PathBuf>,
        root: impl Into<PathBuf>,
        audit: Option<Arc<AuditLog>>,
        host_ok: Option<HostOk>,
    ) -> Self {
        let q = Self {
            db: db.into(),
            root: root.into(),
            audit,
            host_ok: host_ok.unwrap_or_else(|| Arc::new(url_allowed)),
            lock: Mutex::new(true),
        };
        q.exec(SCHEMA, vec![]);
        q.add_mirrors_column();
        q.exec(
            "DELETE FROM downloads WHERE updated < ?",
            vec![Sql::Real(vx_core::now() - KEEP_SECONDS)],
        );
        q
    }

    /// Databases written before backup links existed lack the `mirrors` column: add it, only when it is missing.
    fn add_mirrors_column(&self) {
        let names = self.query("PRAGMA table_info(downloads)", vec![]);
        let has = names
            .iter()
            .any(|c| matches!(c.get(1), Some(Sql::Text(n)) if n == "mirrors"));
        if !has {
            self.exec("ALTER TABLE downloads ADD COLUMN mirrors TEXT", vec![]);
        }
    }

    /// One short connection per call: a broken database must never break a download.
    fn run(&self, sql: &str, args: Vec<Vec<Sql>>, fetch: bool) -> Vec<Vec<Sql>> {
        let mut ok = self.lock.lock().unwrap();
        let attempt = || -> rusqlite::Result<Vec<Vec<Sql>>> {
            let mut con = open(&self.db)?;
            let tx = con.transaction()?;
            let mut rows = Vec::new();
            {
                let mut st = tx.prepare(sql)?;
                let n = st.column_count();
                for a in &args {
                    if fetch {
                        let mut q = st.query(rusqlite::params_from_iter(a.iter()))?;
                        while let Some(r) = q.next()? {
                            rows.push(
                                (0..n)
                                    .map(|i| r.get::<_, Sql>(i).unwrap_or(Sql::Null))
                                    .collect(),
                            );
                        }
                    } else {
                        st.execute(rusqlite::params_from_iter(a.iter()))?;
                    }
                }
            }
            tx.commit()?;
            Ok(rows)
        };
        match attempt() {
            Ok(r) => {
                *ok = true; // a later outage is logged again
                r
            }
            Err(e) => {
                if is_corrupt(&e) {
                    set_aside(&self.db);
                    if let Ok(con) = open(&self.db) {
                        let _ = con.execute(SCHEMA, []);
                    }
                    return vec![];
                }
                if *ok {
                    tracing::warn!("The download queue is unavailable: {e}");
                }
                *ok = false;
                vec![]
            }
        }
    }

    fn exec(&self, sql: &str, args: Vec<Sql>) {
        self.run(sql, vec![args], false);
    }

    fn query(&self, sql: &str, args: Vec<Sql>) -> Vec<Vec<Sql>> {
        self.run(sql, vec![args], true)
    }

    /// `dest` relative to the data folder, or None when it lies outside.
    pub fn rel(&self, dest: &Path) -> Option<String> {
        let d = vx_core::security::resolve(dest);
        let r = vx_core::security::resolve(&self.root);
        d.strip_prefix(&r)
            .ok()
            .map(|p| p.to_string_lossy().replace('\\', "/"))
    }

    /// Remember items as queued. Returns the group id.
    pub fn track(&self, items: &[Tracked], owner: &str, group: Option<&str>) -> String {
        let group = group
            .map(String::from)
            .unwrap_or_else(|| uuid::Uuid::new_v4().simple().to_string()[..10].to_string());
        let now = vx_core::now();
        let owner: String = owner.chars().take(80).collect();
        let rows: Vec<Vec<Sql>> = items
            .iter()
            .filter_map(|i| {
                let rel = self.rel(&i.dest)?;
                let mirrors = if i.mirrors.is_empty() {
                    Sql::Null
                } else {
                    let kept: Vec<&String> = i.mirrors.iter().take(MAX_MIRRORS).collect();
                    Sql::Text(serde_json::to_string(&kept).unwrap_or_default())
                };
                Some(vec![
                    Sql::Text(rel),
                    Sql::Text(i.url.clone()),
                    i.size.map(|s| Sql::Integer(s as i64)).unwrap_or(Sql::Null),
                    i.algo.map(|a| Sql::Text(a.into())).unwrap_or(Sql::Null),
                    i.digest.clone().map(Sql::Text).unwrap_or(Sql::Null),
                    Sql::Text("queued".into()),
                    Sql::Integer(0),
                    Sql::Null,
                    Sql::Text(owner.clone()),
                    Sql::Text(group.clone()),
                    Sql::Null,
                    Sql::Real(now),
                    Sql::Real(now),
                    mirrors,
                ])
            })
            .collect();
        if !rows.is_empty() {
            self.run(
                "INSERT INTO downloads (dest,url,size,algo,digest,state,bytes_done,etag,owner,grp,error,created,updated,mirrors)
                VALUES (?,?,?,?,?,?,?,?,?,?,?,?,?,?) ON CONFLICT(dest) DO UPDATE SET
                url=excluded.url, size=excluded.size, algo=excluded.algo, digest=excluded.digest, state='queued',
                owner=excluded.owner, grp=excluded.grp, error=NULL, updated=excluded.updated, mirrors=excluded.mirrors,
                etag=CASE WHEN downloads.url = excluded.url THEN downloads.etag ELSE NULL END",
                rows,
                false,
            );
        }
        group
    }

    pub fn etag(&self, dest: &Path) -> Option<String> {
        let rel = self.rel(dest)?;
        match self
            .query(
                "SELECT etag FROM downloads WHERE dest=?",
                vec![Sql::Text(rel)],
            )
            .first()
            .map(|r| r[0].clone())
        {
            Some(Sql::Text(t)) if !t.is_empty() => Some(t),
            _ => None,
        }
    }

    pub fn progress(&self, dest: &Path, done: u64, etag: Option<&str>, state: &str) {
        if let Some(rel) = self.rel(dest) {
            self.exec(
                "UPDATE downloads SET bytes_done=?, state=?, etag=COALESCE(?, etag), updated=? WHERE dest=?",
                vec![Sql::Integer(done as i64), Sql::Text(state.into()), etag.map(|e| Sql::Text(e.into())).unwrap_or(Sql::Null), Sql::Real(vx_core::now()), Sql::Text(rel)],
            );
        }
    }

    pub fn finish(&self, dest: &Path) {
        if let Some(rel) = self.rel(dest) {
            self.exec("DELETE FROM downloads WHERE dest=?", vec![Sql::Text(rel)]);
        }
    }

    pub fn fail(&self, dest: &Path, message: &str) {
        if let Some(rel) = self.rel(dest) {
            self.exec(
                "UPDATE downloads SET state='error', error=?, updated=? WHERE dest=?",
                vec![
                    Sql::Text(message.chars().take(200).collect()),
                    Sql::Real(vx_core::now()),
                    Sql::Text(rel),
                ],
            );
        }
    }

    /// A run ended early: unfinished rows become `paused` (kept) or are removed (`gone`, a real cancel).
    pub fn settle_group(&self, group: &str, state: &str) {
        if state == "gone" {
            self.exec(
                "DELETE FROM downloads WHERE grp=? AND state != 'error'",
                vec![Sql::Text(group.into())],
            );
        } else {
            self.exec(
                "UPDATE downloads SET state=?, updated=? WHERE grp=? AND state IN ('queued','active')",
                vec![Sql::Text(state.into()), Sql::Real(vx_core::now()), Sql::Text(group.into())],
            );
        }
    }

    /// At startup: whatever was still queued or active belonged to a process that is gone.
    pub fn interrupt_all(&self) -> i64 {
        let before = self.query(
            "SELECT COUNT(*) FROM downloads WHERE state IN ('queued','active')",
            vec![],
        );
        self.exec("UPDATE downloads SET state='interrupted', updated=? WHERE state IN ('queued','active')", vec![Sql::Real(vx_core::now())]);
        match before.first().map(|r| &r[0]) {
            Some(Sql::Integer(n)) => *n,
            _ => 0,
        }
    }

    pub fn forget(&self, group: Option<&str>) {
        match group {
            Some(g) if !g.is_empty() => self.exec(
                "DELETE FROM downloads WHERE grp=?",
                vec![Sql::Text(g.into())],
            ),
            _ => self.exec("DELETE FROM downloads", vec![]),
        }
    }

    fn text(v: &Sql) -> Option<String> {
        match v {
            Sql::Text(t) => Some(t.clone()),
            Sql::Integer(i) => Some(i.to_string()),
            Sql::Real(f) => Some(vx_core::pyjson::float_repr(*f)),
            _ => None,
        }
    }

    fn validate(&self, r: &[Sql]) -> Option<Row> {
        let dest = Self::text(&r[0])?;
        let rel = safe_relative(&dest).ok()?;
        let path = safe_join(&self.root, &rel).ok()?;
        let url = match &r[1] {
            Sql::Text(t) => t.clone(),
            _ => return None,
        };
        let state = Self::text(&r[5]).unwrap_or_default();
        if !(self.host_ok)(&url) || !STATES.contains(&state.as_str()) || url.chars().count() > 2048
        {
            return None;
        }
        let size = match &r[2] {
            Sql::Null => None,
            Sql::Integer(i) if (0..=MAX_SIZE).contains(i) => Some(*i),
            _ => return None,
        };
        let algo = Self::text(&r[3]).filter(|s| !s.is_empty());
        // Hex digests are case-insensitive; store and check them in lower case.
        let digest = match &r[4] {
            Sql::Null => None,
            other => Self::text(other)
                .filter(|s| !s.is_empty())
                .map(|s| s.to_ascii_lowercase()),
        };
        if algo.is_some() || digest.is_some() {
            let ok = match (&algo, &digest) {
                (Some(a), Some(d)) => {
                    hash_len(a) == Some(d.len())
                        && d.chars().all(|c| "0123456789abcdef".contains(c))
                }
                _ => false,
            };
            if !ok {
                return None;
            }
        }
        let auto = RESUME_BASES.contains(&rel.split('/').next().unwrap_or("")) && digest.is_some();
        Some(Row {
            dest: rel,
            path,
            url,
            size,
            algo,
            digest,
            state,
            bytes_done: match &r[6] {
                Sql::Integer(i) => *i,
                _ => 0,
            },
            etag: Self::text(&r[7]),
            owner: Self::text(&r[8]).unwrap_or_default(),
            group: Self::text(&r[9]).unwrap_or_default(),
            error: Self::text(&r[10]).unwrap_or_default(),
            resumable: auto,
            mirrors: Self::mirrors_of(r.get(13), &*self.host_ok),
        })
    }

    /// The stored backup links that pass the host check (anything else is dropped, as the row is not trusted).
    fn mirrors_of(v: Option<&Sql>, host_ok: &dyn Fn(&str) -> bool) -> Vec<String> {
        let text = v.and_then(Self::text).unwrap_or_default();
        serde_json::from_str::<Vec<String>>(&text)
            .unwrap_or_default()
            .into_iter()
            .filter(|m| m.chars().count() <= 2048 && host_ok(m))
            .take(MAX_MIRRORS)
            .collect()
    }

    /// Every remembered download that passes the checks. Rows that fail are deleted (and audited).
    pub fn rows(&self) -> Vec<Row> {
        let mut out = Vec::new();
        for r in self.query("SELECT * FROM downloads ORDER BY created", vec![]) {
            if let Some(ok) = self.validate(&r) {
                out.push(ok);
                continue;
            }
            self.exec("DELETE FROM downloads WHERE dest=?", vec![r[0].clone()]);
            tracing::warn!("Dropped a download queue entry that failed its checks");
            if let Some(a) = &self.audit {
                a.record(
                    "queue_reject",
                    &[
                        ("reason", json!("entry failed validation")),
                        ("owner", json!(Self::text(&r[8]).unwrap_or_default())),
                    ],
                );
            }
        }
        out
    }

    /// Rows grouped for the Downloads panel (Python's key order).
    pub fn groups(&self) -> Vec<Value> {
        let mut order: Vec<String> = Vec::new();
        let mut by: std::collections::HashMap<String, (Value, std::collections::BTreeSet<String>)> =
            Default::default();
        for r in self.rows() {
            let entry = by.entry(r.group.clone()).or_insert_with(|| {
                order.push(r.group.clone());
                (json!({"group": r.group, "owner": r.owner, "files": 0, "bytes_done": 0, "bytes_total": 0, "errors": [], "resumable": true}), Default::default())
            });
            let g = &mut entry.0;
            g["files"] = json!(g["files"].as_i64().unwrap() + 1);
            g["bytes_done"] = json!(g["bytes_done"].as_i64().unwrap() + r.bytes_done);
            g["bytes_total"] = json!(g["bytes_total"].as_i64().unwrap() + r.size.unwrap_or(0));
            entry.1.insert(r.state.clone());
            g["resumable"] = json!(g["resumable"].as_bool().unwrap() && r.resumable);
            if r.state == "error" && g["errors"].as_array().unwrap().len() < 20 {
                let name = Path::new(&r.dest)
                    .file_name()
                    .unwrap_or_default()
                    .to_string_lossy()
                    .into_owned();
                g["errors"]
                    .as_array_mut()
                    .unwrap()
                    .push(json!({"name": name, "error": r.error}));
            }
        }
        order
            .into_iter()
            .map(|k| {
                let (mut g, s) = by.remove(&k).unwrap();
                let state = if s.contains("active") || s.contains("queued") {
                    "active"
                } else if s.contains("error") {
                    "error"
                } else if s.contains("paused") {
                    "paused"
                } else {
                    "interrupted"
                };
                g["state"] = json!(state);
                g
            })
            .collect()
    }

    pub fn resumable(&self, group: Option<&str>, include: &[&str]) -> Vec<Row> {
        self.rows()
            .into_iter()
            .filter(|r| {
                r.resumable
                    && include.contains(&r.state.as_str())
                    && group.is_none_or(|g| r.group == g)
            })
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn upper_case_digest_is_accepted_and_stored_lower_case() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path().join("root");
        std::fs::create_dir_all(&root).unwrap();
        let host_ok: HostOk = Arc::new(|_: &str| true);
        let q = DownloadQueue::new(
            dir.path().join("downloads.sqlite"),
            &root,
            None,
            Some(host_ok),
        );
        let upper = "AB".repeat(32);
        q.track(
            &[Tracked {
                url: "https://example.com/a.jar".into(),
                dest: root.join("libraries/a.jar"),
                size: Some(3),
                algo: Some("sha256"),
                digest: Some(upper),
                mirrors: Vec::new(),
            }],
            "test",
            None,
        );
        let rows = q.rows();
        assert_eq!(rows.len(), 1, "an upper-case digest must not drop the row");
        assert_eq!(rows[0].digest.as_deref(), Some("ab".repeat(32).as_str()));
    }
}
