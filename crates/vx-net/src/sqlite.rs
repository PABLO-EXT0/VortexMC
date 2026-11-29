//! sqlite repair (core/sqlitefix.py): a damaged cache or queue is set aside and rebuilt, never fatal.

use std::path::Path;

pub const SIGNS: &[&str] = &["malformed", "not a database", "file is encrypted"];

pub fn is_corrupt(e: &rusqlite::Error) -> bool {
    let t = e.to_string().to_lowercase();
    SIGNS.iter().any(|s| t.contains(s))
}

/// Move a damaged database (with its journal files) out of the way so the next connection starts empty.
pub fn set_aside(db: &Path) {
    tracing::warn!(
        "{} is damaged; starting a new one",
        db.file_name().unwrap_or_default().to_string_lossy()
    );
    let stamp = vx_core::now() as i64;
    for suffix in ["", "-journal", "-wal", "-shm"] {
        let p = std::path::PathBuf::from(format!("{}{suffix}", db.display()));
        if p.exists() {
            if let Err(e) = std::fs::rename(&p, format!("{}.bad-{stamp}", p.display())) {
                tracing::warn!("Could not set {} aside: {e}", p.display());
            }
        }
    }
}

pub fn open(db: &Path) -> rusqlite::Result<rusqlite::Connection> {
    if let Some(parent) = db.parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    let con = rusqlite::Connection::open(db)?;
    con.busy_timeout(std::time::Duration::from_secs(5))?;
    Ok(con)
}
