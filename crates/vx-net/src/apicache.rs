//! Small sqlite cache for web API answers (services/apicache.py): fresh within a TTL, a stale copy offline. Same file
//! and table as Python. The cache can never break a feature: every error is logged and treated as a miss.

use crate::sqlite::{is_corrupt, open, set_aside};
use rusqlite::{params, OptionalExtension};
use serde_json::Value;
use std::path::PathBuf;
use std::sync::Mutex;

pub const KEEP_SECONDS: f64 = 30.0 * 24.0 * 3600.0;
const CREATE: &str = "CREATE TABLE IF NOT EXISTS api_cache (key TEXT PRIMARY KEY, body TEXT NOT NULL, fetched REAL NOT NULL, etag TEXT)";

pub struct ApiCache {
    pub db: PathBuf,
    lock: Mutex<()>,
}

impl ApiCache {
    pub fn new(db: impl Into<PathBuf>) -> Self {
        let c = Self {
            db: db.into(),
            lock: Mutex::new(()),
        };
        c.create();
        // older databases have no ETag column
        let has = c.with(|con| {
            con.query_row(
                "SELECT COUNT(*) FROM pragma_table_info('api_cache') WHERE name='etag'",
                [],
                |r| r.get::<_, i64>(0),
            )
        });
        if has == Some(0) {
            c.with(|con| con.execute("ALTER TABLE api_cache ADD COLUMN etag TEXT", []));
        }
        c.with(|con| {
            con.execute(
                "DELETE FROM api_cache WHERE fetched < ?",
                params![vx_core::now() - KEEP_SECONDS],
            )
        });
        c
    }

    fn create(&self) {
        match open(&self.db).and_then(|con| con.execute(CREATE, [])) {
            Ok(_) => {}
            Err(e) if is_corrupt(&e) => {
                set_aside(&self.db);
                if let Err(e) = open(&self.db).and_then(|con| con.execute(CREATE, [])) {
                    tracing::warn!("API cache unavailable: {e}");
                }
            }
            Err(e) => tracing::warn!("API cache unavailable: {e}"),
        }
    }

    fn with<T>(&self, f: impl FnOnce(&rusqlite::Connection) -> rusqlite::Result<T>) -> Option<T> {
        let _g = self.lock.lock().unwrap();
        match open(&self.db).and_then(|con| f(&con)) {
            Ok(v) => Some(v),
            Err(e) => {
                tracing::warn!("API cache unavailable: {e}");
                if is_corrupt(&e) {
                    set_aside(&self.db);
                    drop(_g);
                    self.create();
                }
                None
            }
        }
    }

    /// (value, fresh) or None. A stale value is still returned so callers can use it offline.
    pub fn get(&self, key: &str, ttl: f64) -> Option<(Value, bool)> {
        let row = self
            .with(|con| {
                con.query_row(
                    "SELECT body, fetched FROM api_cache WHERE key = ?",
                    params![key],
                    |r| Ok((r.get::<_, String>(0)?, r.get::<_, f64>(1)?)),
                )
                .optional()
            })
            .flatten()?;
        let v = serde_json::from_str(&row.0).ok()?;
        Some((v, vx_core::now() - row.1 <= ttl))
    }

    pub fn put(&self, key: &str, value: &Value, etag: Option<&str>) {
        let body = vx_core::pyjson::dumps(value, vx_core::pyjson::Style::Default);
        self.with(|con| {
            con.execute(
                "INSERT OR REPLACE INTO api_cache (key, body, fetched, etag) VALUES (?, ?, ?, ?)",
                params![key, body, vx_core::now(), etag],
            )
        });
    }

    pub fn etag(&self, key: &str) -> Option<String> {
        self.with(|con| {
            con.query_row(
                "SELECT etag FROM api_cache WHERE key = ?",
                params![key],
                |r| r.get::<_, Option<String>>(0),
            )
            .optional()
        })
        .flatten()
        .flatten()
        .filter(|s| !s.is_empty())
    }

    /// The server said the cached copy is still current (304): it is fresh again.
    pub fn touch(&self, key: &str) {
        self.with(|con| {
            con.execute(
                "UPDATE api_cache SET fetched = ? WHERE key = ?",
                params![vx_core::now(), key],
            )
        });
    }
}
