//! health_cache.py: what the compatibility checker remembers between runs, in its own small sqlite file (`health.db`
//! in the data folder: the same file and schema Python writes, so either app opens the other's cache).
//!
//! Four tables, all keyed so a changed file can never be mistaken for an unchanged one: `file_hash`, `mod_meta`,
//! `mod_checks`, `remote`, each `(key TEXT PRIMARY KEY, body TEXT NOT NULL, seen REAL NOT NULL)`; `body` is JSON. The
//! cache can never break a check: every sqlite error is logged and treated as a miss.

use rusqlite::{params, Connection};
use serde_json::Value;
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::Mutex;
use vx_net::sqlite::{is_corrupt, set_aside};

pub const TABLES: [&str; 4] = ["file_hash", "mod_meta", "mod_checks", "remote"];
pub const KEEP_SECONDS: f64 = 90.0 * 24.0 * 3600.0;
const CHUNK: usize = 400;

pub struct HealthCache {
    pub db: PathBuf,
    lock: Mutex<()>,
}

impl HealthCache {
    pub fn new(db: impl Into<PathBuf>) -> Self {
        let me = Self {
            db: db.into(),
            lock: Mutex::new(()),
        };
        me.create(true);
        me
    }

    fn connect(&self) -> Option<Connection> {
        if let Some(p) = self.db.parent() {
            let _ = std::fs::create_dir_all(p);
        }
        match Connection::open(&self.db)
            .and_then(|c| c.busy_timeout(std::time::Duration::from_secs(5)).map(|_| c))
        {
            Ok(c) => Some(c),
            Err(e) => {
                tracing::warn!("Health cache unavailable: {e}");
                None
            }
        }
    }

    /// Tables and expiry. Runs at start-up, so a damaged file is replaced here and never stops the launcher.
    fn create(&self, retry: bool) {
        let Some(con) = self.connect() else { return };
        let r = (|| -> rusqlite::Result<()> {
            for t in TABLES {
                con.execute(&format!("CREATE TABLE IF NOT EXISTS {t} (key TEXT PRIMARY KEY, body TEXT NOT NULL, seen REAL NOT NULL)"), [])?;
            }
            for t in TABLES {
                con.execute(
                    &format!("DELETE FROM {t} WHERE seen < ?1"),
                    params![vx_core::now() - KEEP_SECONDS],
                )?;
            }
            Ok(())
        })();
        if let Err(e) = r {
            tracing::warn!("Health cache unavailable: {e}");
            drop(con);
            if retry && is_corrupt(&e) {
                set_aside(&self.db);
                self.create(false);
            }
        }
    }

    pub fn get_many(&self, table: &str, keys: &[String]) -> HashMap<String, Value> {
        let mut out = HashMap::new();
        if !TABLES.contains(&table) {
            return out;
        }
        let mut uniq: Vec<&String> = vec![];
        for k in keys {
            if !uniq.contains(&k) {
                uniq.push(k);
            }
        }
        let _g = self.lock.lock().unwrap();
        let Some(con) = self.connect() else {
            return out;
        };
        for part in uniq.chunks(CHUNK) {
            let marks = vec!["?"; part.len()].join(",");
            let r = (|| -> rusqlite::Result<()> {
                let mut st = con.prepare(&format!(
                    "SELECT key, body FROM {table} WHERE key IN ({marks})"
                ))?;
                let rows = st.query_map(
                    rusqlite::params_from_iter(part.iter().map(|k| k.as_str())),
                    |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?)),
                )?;
                for row in rows {
                    let (k, body) = row?;
                    if let Ok(v) = serde_json::from_str::<Value>(&body) {
                        out.insert(k, v);
                    }
                }
                Ok(())
            })();
            if let Err(e) = r {
                tracing::warn!("Health cache read failed: {e}");
                if is_corrupt(&e) {
                    drop(con);
                    set_aside(&self.db);
                }
                break;
            }
        }
        out
    }

    pub fn put_many(&self, table: &str, rows: &[(String, Value)]) {
        if rows.is_empty() || !TABLES.contains(&table) {
            return;
        }
        let now = vx_core::now();
        let _g = self.lock.lock().unwrap();
        let Some(mut con) = self.connect() else {
            return;
        };
        let r = (|| -> rusqlite::Result<()> {
            let tx = con.transaction()?;
            for (k, v) in rows {
                tx.execute(
                    &format!(
                        "INSERT OR REPLACE INTO {table} (key, body, seen) VALUES (?1, ?2, ?3)"
                    ),
                    params![k, v.to_string(), now],
                )?;
            }
            tx.commit()
        })();
        if let Err(e) = r {
            tracing::warn!("Health cache write failed: {e}");
        }
    }
}
