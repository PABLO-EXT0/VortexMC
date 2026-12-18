//! VortexMC content services: worlds, trash, backups, servers and screenshots (phase 5), mods and packs (phase 6).

#![allow(clippy::type_complexity, clippy::too_many_arguments)]

pub mod backups;
pub mod bridge;
pub mod content;
pub mod fsx;
pub mod home_servers;
pub mod instance_media;
pub mod modpack;
pub mod mods;
pub mod notifications;
pub mod packs;
pub mod progress;
pub mod quickplay;
pub mod removal;
pub mod screenshots;
pub mod server_ping;
pub mod servers;
pub mod services;
pub mod storage_usage;
pub mod textconfig;
pub mod trash;
pub mod world_copy;
pub mod world_facts;
pub mod world_transfer;
pub mod world_trash;
pub mod worlds;

/// Python's `str.isprintable()` for the characters worlds and servers can carry.
pub fn printable(c: char) -> bool {
    if c == ' ' {
        return true;
    }
    !(c.is_control()
        || c.is_whitespace()
        || matches!(c, '\u{ad}' | '\u{200b}'..='\u{200f}' | '\u{202a}'..='\u{202e}' | '\u{2060}'..='\u{2064}' | '\u{feff}')
        || ('\u{e000}'..='\u{f8ff}').contains(&c))
}

/// `"".join(c for c in value if c.isprintable())[:limit]` for text read from untrusted files.
pub fn clean_text(value: &str, limit: usize) -> String {
    value
        .chars()
        .filter(|c| printable(*c))
        .take(limit)
        .collect()
}

/// Free bytes on the disk holding `path` (unknown platforms report no limit).
pub fn free_bytes(path: &std::path::Path) -> u64 {
    #[cfg(unix)]
    {
        use std::os::unix::ffi::OsStrExt;
        if let Ok(c) = std::ffi::CString::new(path.as_os_str().as_bytes()) {
            let mut s: libc::statvfs = unsafe { std::mem::zeroed() };
            if unsafe { libc::statvfs(c.as_ptr(), &mut s) } == 0 {
                return (s.f_bavail as u64).saturating_mul(s.f_frsize as u64);
            }
        }
    }
    let _ = path;
    u64::MAX
}

/// (free, total) bytes of the disk holding `path`, like `shutil.disk_usage` (None where unknown).
pub fn disk_usage(path: &std::path::Path) -> Option<(u64, u64)> {
    #[cfg(unix)]
    {
        use std::os::unix::ffi::OsStrExt;
        let c = std::ffi::CString::new(path.as_os_str().as_bytes()).ok()?;
        let mut s: libc::statvfs = unsafe { std::mem::zeroed() };
        if unsafe { libc::statvfs(c.as_ptr(), &mut s) } == 0 {
            let fr = s.f_frsize as u64;
            return Some((
                (s.f_bavail as u64).saturating_mul(fr),
                (s.f_blocks as u64).saturating_mul(fr),
            ));
        }
    }
    let _ = path;
    None
}

/// `time.strftime("%Y%m%d-%H%M%S")` in local time.
pub fn local_stamp() -> String {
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

/// Python's `str(value)` for the few places a message prints whatever a site or page sent.
pub fn pystr(v: &serde_json::Value) -> String {
    match v {
        serde_json::Value::String(s) => s.clone(),
        serde_json::Value::Null => "None".into(),
        serde_json::Value::Bool(true) => "True".into(),
        serde_json::Value::Bool(false) => "False".into(),
        other => other.to_string(),
    }
}
