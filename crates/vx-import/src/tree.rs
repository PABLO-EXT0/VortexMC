//! core/sourcetree.py + services/import_tree.py: reading a folder that belongs to another launcher.
//!
//! Everything here is read-only except `remove_source_file`, which only the explicit "move" option reaches, after the
//! copy has been committed. A link or junction is never followed; only regular files are opened (a FIFO would hang the
//! read); names go through `safe_relative`; the scan stops at its caps; a credential file is never opened. A file is
//! checked again when it is copied, because the folder can change between the review and the copy.

use serde_json::{json, Value};
use std::fs::{self, File, Metadata, OpenOptions};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use vx_core::security::{is_executable_name, safe_join, safe_relative};
use vx_core::{VxError, VxResult};

pub const MAX_SOURCE_FILES: usize = 100_000;
pub const MAX_SOURCE_BYTES: u64 = 64 * 1024 * 1024 * 1024;
pub const MAX_SOURCE_MEMBER: u64 = 4 * 1024 * 1024 * 1024;
pub const MAX_DEPTH: usize = 24;
pub const MAX_LISTED: usize = 200;
pub const MAX_LEFT_OUT: usize = 30;

/// Exact file names of launcher sign-in data (matched case-insensitively, files only).
const CREDENTIAL_NAMES: [&str; 12] = [
    "tokens.json",
    "session.json",
    "accounts.json",
    "launcher_accounts.json",
    "launcher_accounts_microsoft_store.json",
    "launcher_msa_credentials.bin",
    "launcher_msa_credentials.json",
    "launcher_msa_credentials_microsoft_store.bin",
    "launcher_entitlements.json",
    "microsoft_accounts.json",
    "clientid.txt",
    "ias.json",
];
/// Credential file extensions (files only).
const CREDENTIAL_EXTS: [&str; 4] = [".pem", ".p12", ".pfx", ".key"];
/// Words that only count as a credential in a plain file directly in the instance root or in config/.
/// Anywhere else (worlds, mods, datapacks, folders) a name that merely contains one of these is not a secret.
const SECRET_HINTS: [&str; 6] = [
    "token",
    "secret",
    "password",
    "apikey",
    "api_key",
    "credential",
];

/// (id, top-level entries, on by default)
pub const CATEGORIES: [(&str, &[&str], bool); 8] = [
    ("mods", &["mods"], true),
    ("config", &["config", "defaultconfigs", "kubejs"], true),
    ("saves", &["saves"], true),
    ("resourcepacks", &["resourcepacks"], true),
    ("shaderpacks", &["shaderpacks"], true),
    (
        "options",
        &["options.txt", "optionsof.txt", "optionsshaders.txt"],
        true,
    ),
    ("servers", &["servers.dat", "servers.dat_old"], true),
    ("screenshots", &["screenshots"], false),
];
const REBUILT: [&str; 11] = [
    "assets",
    "libraries",
    "versions",
    "bin",
    "runtime",
    "webcache",
    "webcache2",
    "logs",
    "crash-reports",
    ".mixin.out",
    "natives",
];

/// True for a file name that is a known sign-in file: exact names, launcher_msa_* / launcher_accounts* and
/// credential extensions. Says nothing about folders; use `is_credential_file` for a path inside a scan.
pub fn is_credential_name(name: &str) -> bool {
    let low = name.to_lowercase();
    CREDENTIAL_NAMES.contains(&low.as_str())
        || low.starts_with("launcher_msa_")
        || low.starts_with("launcher_accounts")
        || CREDENTIAL_EXTS.iter().any(|e| low.ends_with(e))
}

/// A regular file at `rel` (a '/'-separated path under the source root) that must not be copied.
/// Keys and launcher-specific names are skipped at any depth. Generic names (`tokens.json`, `accounts.json`, ...)
/// only count directly in the source root, since a mod's or a world's own file may share them. Substring hints
/// apply only to files directly in the root or under config/.
pub fn is_credential_file(rel: &str, name: &str) -> bool {
    let low = name.to_lowercase();
    if CREDENTIAL_EXTS.iter().any(|e| low.ends_with(e))
        || low.starts_with("launcher_msa_")
        || low.starts_with("launcher_accounts")
    {
        return true;
    }
    let root_file = !rel.contains('/');
    if root_file && CREDENTIAL_NAMES.contains(&low.as_str()) {
        return true;
    }
    let hint_place = root_file || rel.starts_with("config/");
    hint_place && SECRET_HINTS.iter().any(|h| low.contains(h))
}

/// A symlink or (Windows) any reparse point.
pub fn is_link(md: &Metadata) -> bool {
    #[cfg(windows)]
    {
        use std::os::windows::fs::MetadataExt;
        if md.file_attributes() & 0x400 != 0 {
            return true;
        }
    }
    md.file_type().is_symlink()
}

pub fn mtime_ns(md: &Metadata) -> i64 {
    #[cfg(unix)]
    {
        use std::os::unix::fs::MetadataExt;
        md.mtime() * 1_000_000_000 + md.mtime_nsec()
    }
    #[cfg(not(unix))]
    {
        md.modified()
            .ok()
            .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
            .map(|d| d.as_nanos() as i64)
            .unwrap_or(0)
    }
}

/// `open(2)` flags that refuse a link and never block on a pipe.
fn open_read(path: &Path) -> std::io::Result<File> {
    let mut o = OpenOptions::new();
    o.read(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        o.custom_flags(libc::O_NOFOLLOW | libc::O_NONBLOCK);
    }
    o.open(path)
}

/// A small regular file as text, without following a link. Anything else is None, never an error.
pub fn read_small(path: &Path, limit: u64) -> Option<String> {
    let md = fs::symlink_metadata(path).ok()?;
    if is_link(&md) || !md.is_file() || md.len() > limit {
        return None;
    }
    let mut f = open_read(path).ok()?;
    let mut buf = Vec::new();
    (&mut f).take(limit + 1).read_to_end(&mut buf).ok()?;
    Some(String::from_utf8_lossy(&buf).into_owned())
}

pub fn is_real_dir(path: &Path) -> bool {
    fs::symlink_metadata(path).is_ok_and(|m| m.is_dir() && !is_link(&m))
}

#[derive(Debug, Default)]
pub struct Walk {
    pub files: Vec<SrcFile>,
    pub links: Vec<String>,
    pub odd: Vec<String>,
    pub secrets: usize,
    pub bytes: u64,
}

/// One file of a scan. `category` is set by `scan`.
#[derive(Debug, Clone, PartialEq)]
pub struct SrcFile {
    pub path: String,
    pub size: u64,
    pub mtime: i64,
    pub category: String,
}

impl SrcFile {
    pub fn to_value(&self) -> Value {
        json!({"path": self.path, "size": self.size, "mtime": self.mtime, "category": self.category})
    }
}

fn thousands(n: usize) -> String {
    let s = n.to_string();
    let mut out = String::new();
    for (i, c) in s.chars().enumerate() {
        if i > 0 && (s.len() - i).is_multiple_of(3) {
            out.push(',');
        }
        out.push(c);
    }
    out
}

fn head(s: &str, n: usize) -> String {
    s.chars().take(n).collect()
}

/// Scan the named top-level entries of `root` without following anything. `skip(rel)` leaves a path out silently.
pub fn walk_source(
    root: &Path,
    tops: &[&str],
    skip: &dyn Fn(&str) -> bool,
    max_files: usize,
    max_bytes: u64,
    max_member: u64,
) -> VxResult<Walk> {
    let mut walk = Walk::default();
    for top in tops {
        let mut stack = vec![(safe_relative(top)?, 0usize)];
        while let Some((rel, depth)) = stack.pop() {
            let path = rel
                .split('/')
                .fold(root.to_path_buf(), |p, part| p.join(part));
            let Ok(md) = fs::symlink_metadata(&path) else {
                continue;
            };
            if is_link(&md) {
                if walk.links.len() < MAX_LISTED {
                    walk.links.push(rel);
                }
            } else if md.is_dir() {
                if depth >= MAX_DEPTH {
                    add_odd(&mut walk, &rel);
                    continue;
                }
                let Ok(rd) = fs::read_dir(&path) else {
                    add_odd(&mut walk, &rel);
                    continue;
                };
                let mut names: Vec<String> = rd
                    .flatten()
                    .filter_map(|e| e.file_name().into_string().ok())
                    .collect();
                names.sort();
                names.reverse();
                for name in names {
                    let child = format!("{rel}/{name}");
                    if skip(&child) {
                        continue;
                    }
                    match safe_relative(&child) {
                        Ok(c) => stack.push((c, depth + 1)),
                        Err(_) => add_odd(&mut walk, &child),
                    }
                }
            } else if !md.is_file() {
                add_odd(&mut walk, &rel);
            } else if is_credential_file(
                &rel,
                path.file_name().and_then(|n| n.to_str()).unwrap_or(""),
            ) {
                walk.secrets += 1;
            } else {
                if walk.files.len() >= max_files {
                    return Err(VxError::validation(format!(
                        "This folder has more than {} files, which is too many to import.",
                        thousands(max_files)
                    )));
                }
                if md.len() > max_member {
                    return Err(VxError::validation(format!(
                        "{} is too large to import.",
                        head(&rel, 80)
                    )));
                }
                walk.bytes += md.len();
                if walk.bytes > max_bytes {
                    return Err(VxError::validation(
                        "This folder holds too much data to import.",
                    ));
                }
                walk.files.push(SrcFile {
                    path: rel,
                    size: md.len(),
                    mtime: mtime_ns(&md),
                    category: String::new(),
                });
            }
        }
    }
    Ok(walk)
}

fn add_odd(walk: &mut Walk, rel: &str) {
    if walk.odd.len() < MAX_LISTED {
        walk.odd.push(head(rel, 200));
    }
}

pub enum CopyError {
    /// the file is gone since the review: skipped, not fatal
    Missing,
    Fail(VxError),
    Io(std::io::Error),
}

impl From<VxError> for CopyError {
    fn from(e: VxError) -> Self {
        CopyError::Fail(e)
    }
}

fn changed(rel: &str) -> CopyError {
    CopyError::Fail(VxError::validation(format!(
        "{} changed into something that is not a file, so the import stopped.",
        head(rel, 80)
    )))
}

/// Stream one regular file to `dest` (a new file) and return the sha1 of what was written. The source is opened
/// read-only, without following a link, and checked again here: the review may be minutes old.
pub fn copy_source_file(
    root: &Path,
    rel: &str,
    dest: &Path,
    limit: u64,
    tick: &mut dyn FnMut(u64),
) -> Result<String, CopyError> {
    use sha1::Digest;
    let src = safe_join(root, rel)?; // refuses a parent folder that has become a link out of the source
    let before = match fs::symlink_metadata(&src) {
        Ok(m) => m,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Err(CopyError::Missing),
        Err(e) => return Err(CopyError::Io(e)),
    };
    if is_link(&before) || !before.is_file() {
        return Err(changed(rel));
    }
    if let Some(p) = dest.parent() {
        fs::create_dir_all(p).map_err(CopyError::Io)?;
    }
    let mut f = match open_read(&src) {
        Ok(f) => f,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Err(CopyError::Missing),
        Err(e) => return Err(CopyError::Io(e)),
    };
    let result = (|| -> Result<(String, i64), CopyError> {
        let md = f.metadata().map_err(CopyError::Io)?;
        if !md.is_file() {
            return Err(changed(rel));
        }
        let mut out = OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(dest)
            .map_err(CopyError::Io)?;
        let (mut digest, mut written) = (sha1::Sha1::new(), 0u64);
        let mut buf = vec![0u8; 256 * 1024];
        loop {
            let n = f.read(&mut buf).map_err(CopyError::Io)?;
            if n == 0 {
                break;
            }
            written += n as u64;
            if written > limit {
                return Err(CopyError::Fail(VxError::validation(format!(
                    "{} is too large to import.",
                    head(rel, 80)
                ))));
            }
            digest.update(&buf[..n]);
            out.write_all(&buf[..n]).map_err(CopyError::Io)?;
            tick(n as u64);
        }
        let ns = mtime_ns(&md);
        let t = std::time::UNIX_EPOCH + std::time::Duration::from_nanos(ns.max(0) as u64);
        let _ = out.set_modified(t); // worlds and screenshots sort by date
        Ok((hex::encode(digest.finalize()), ns))
    })();
    match result {
        Ok((sha, _)) => Ok(sha),
        Err(e) => {
            let _ = fs::remove_file(dest);
            Err(e)
        }
    }
}

/// The "move" option's last step: delete one file that was copied, only if it is still exactly what was copied.
pub fn remove_source_file(root: &Path, rel: &str, size: u64, mtime: i64) -> bool {
    let Ok(path) = safe_join(root, rel) else {
        return false;
    };
    let Ok(md) = fs::symlink_metadata(&path) else {
        return false;
    };
    if is_link(&md) || !md.is_file() || md.len() != size || mtime_ns(&md) != mtime {
        return false;
    }
    fs::remove_file(path).is_ok()
}

/// Remove folders that the move left empty, deepest first. rmdir refuses anything with content; never `root`.
pub fn prune_empty(root: &Path, rels: &[String]) {
    let mut every = std::collections::BTreeSet::new();
    for r in rels {
        let folder = Path::new(r)
            .parent()
            .map(|p| p.to_string_lossy().replace('\\', "/"))
            .unwrap_or_default();
        if folder.is_empty() || folder == "." {
            continue;
        }
        let parts: Vec<&str> = folder.split('/').collect();
        for n in 1..=parts.len() {
            every.insert(parts[..n].join("/"));
        }
    }
    let mut every: Vec<String> = every.into_iter().collect();
    every.sort_by_key(|f| std::cmp::Reverse(f.matches('/').count()));
    for rel in every {
        if let Ok(path) = safe_join(root, &rel) {
            if fs::symlink_metadata(&path).is_ok_and(|m| !is_link(&m)) {
                let _ = fs::remove_dir(path);
            }
        }
    }
}

// --- import_tree.py ----------------------------------------------------------------------------------------------------

pub fn category_of(top: &str) -> Option<&'static str> {
    CATEGORIES
        .iter()
        .find(|(_, tops, _)| tops.contains(&top))
        .map(|(id, _, _)| *id)
}

/// Launcher bookkeeping inside folders that are otherwise taken: Prism's mod index and a world's lock.
fn skip_rel(rel: &str) -> bool {
    rel == "mods/.index" || rel.starts_with("mods/.index/") || rel.ends_with("/session.lock")
}

pub fn is_program(path: &str) -> bool {
    is_executable_name(path)
        || (path.to_lowercase().ends_with(".jar") && !path.starts_with("mods/"))
}

pub fn is_mod_jar(path: &str) -> bool {
    let low = path.to_lowercase();
    path.starts_with("mods/")
        && path.matches('/').count() == 1
        && (low.ends_with(".jar") || low.ends_with(".jar.disabled"))
}

/// Other top-level names, shown so nothing vanishes silently. Launcher files and sign-in files are not named.
pub fn left_out(root: &Path) -> Vec<String> {
    let Ok(rd) = fs::read_dir(root) else {
        return vec![];
    };
    let mut names: Vec<String> = rd
        .flatten()
        .filter_map(|e| e.file_name().into_string().ok())
        .collect();
    names.sort();
    names
        .into_iter()
        .filter(|n| {
            let low = n.to_lowercase();
            category_of(n).is_none()
                && !REBUILT.contains(&low.as_str())
                && low != ".fabric"
                && !low.starts_with("launcher_")
                && !low.starts_with('.')
                && !is_credential_name(n)
                && !n.ends_with(".log")
                && !n.ends_with(".lock")
        })
        .map(|n| head(&n, 80))
        .take(MAX_LEFT_OUT)
        .collect()
}

pub struct Tree {
    pub files: Vec<SrcFile>,
    pub categories: Vec<Value>,
    pub links: Vec<String>,
    pub odd: Vec<String>,
    pub secrets: usize,
    pub left_out: Vec<String>,
}

/// {files, categories, links, odd, secrets, left_out}
pub fn scan(root: &Path) -> VxResult<Tree> {
    let tops: Vec<&str> = CATEGORIES
        .iter()
        .flat_map(|(_, t, _)| t.iter().copied())
        .collect();
    let mut walk = walk_source(
        root,
        &tops,
        &skip_rel,
        MAX_SOURCE_FILES,
        MAX_SOURCE_BYTES,
        MAX_SOURCE_MEMBER,
    )?;
    let mut counts: Vec<(&str, u64, u64, bool)> = CATEGORIES
        .iter()
        .map(|(id, _, on)| (*id, 0, 0, *on))
        .collect();
    for f in walk.files.iter_mut() {
        let top = f.path.split('/').next().unwrap_or("");
        let id = category_of(top).expect("walk only starts at known tops");
        f.category = id.into();
        let c = counts.iter_mut().find(|c| c.0 == id).unwrap();
        c.1 += 1;
        c.2 += f.size;
    }
    let categories = counts
        .into_iter()
        .filter(|c| c.1 > 0)
        .map(|(id, files, bytes, on)| json!({"id": id, "files": files, "bytes": bytes, "on": on}))
        .collect();
    Ok(Tree {
        files: walk.files,
        categories,
        links: walk.links,
        odd: walk.odd,
        secrets: walk.secrets,
        left_out: left_out(root),
    })
}

pub fn join_rel(root: &Path, rel: &str) -> PathBuf {
    rel.split('/')
        .fold(root.to_path_buf(), |p, part| p.join(part))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_that_only_contain_a_secret_word_are_kept() {
        // worlds, mods and their files, whatever the folder is called
        for (rel, name) in [
            ("saves/Secret Base/level.dat", "level.dat"),
            ("saves/Password Puzzle/level.dat", "level.dat"),
            (
                "saves/W/generated/minecraft/structures/secret_room.nbt",
                "secret_room.nbt",
            ),
            (
                "mods/SecretRoomsMod-1.12.2.jar",
                "SecretRoomsMod-1.12.2.jar",
            ),
            ("mods/TokenEnchant-1.0.jar", "TokenEnchant-1.0.jar"),
            ("mods/tokens/data/tokens.dat", "tokens.dat"),
            ("saves/W/tokens.json", "tokens.json"),
            ("config/somemod/accounts.json", "accounts.json"),
            ("mods/data/session.json", "session.json"),
            ("mods/some-token-mod.cfg", "some-token-mod.cfg"),
            (
                "saves/W/datapacks/x/data/x/functions/secret.mcfunction",
                "secret.mcfunction",
            ),
        ] {
            assert!(!is_credential_file(rel, name), "{rel} must not be skipped");
        }
    }

    #[test]
    fn real_sign_in_files_are_skipped() {
        for (rel, name) in [
            ("accounts.json", "accounts.json"),
            ("launcher_accounts.json", "launcher_accounts.json"),
            (
                "Launcher_Accounts_Microsoft_Store.json",
                "Launcher_Accounts_Microsoft_Store.json",
            ),
            (
                "launcher_msa_credentials.bin",
                "launcher_msa_credentials.bin",
            ),
            ("tokens.json", "tokens.json"),
            ("config/server.key", "server.key"),
            ("saves/W/keys/cert.pem", "cert.pem"),
            ("config/discord-token.toml", "discord-token.toml"),
            ("config/secret.cfg", "secret.cfg"),
            ("discord-token.txt", "discord-token.txt"),
        ] {
            assert!(is_credential_file(rel, name), "{rel} must be skipped");
        }
    }

    #[test]
    fn folders_are_never_skipped_by_name_in_a_scan() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();
        for f in [
            "saves/Secret Base/level.dat",
            "saves/Password Puzzle/region/r.0.0.mca",
            "mods/SecretRoomsMod-1.12.2.jar",
            "mods/tokens/TokenEnchant.jar",
            "saves/W/tokens.json",
            "accounts.json",
        ] {
            let p = root.join(f);
            fs::create_dir_all(p.parent().unwrap()).unwrap();
            fs::write(&p, b"x").unwrap();
        }
        let w = walk_source(
            root,
            &["saves", "mods", "accounts.json"],
            &|_| false,
            1000,
            1 << 30,
            1 << 30,
        )
        .unwrap();
        let mut paths: Vec<_> = w.files.iter().map(|f| f.path.clone()).collect();
        paths.sort();
        assert_eq!(
            paths,
            vec![
                "mods/SecretRoomsMod-1.12.2.jar",
                "mods/tokens/TokenEnchant.jar",
                "saves/Password Puzzle/region/r.0.0.mca",
                "saves/Secret Base/level.dat",
                "saves/W/tokens.json",
            ]
        );
        // only the root accounts.json is skipped: a world's own tokens.json is data
        assert_eq!(w.secrets, 1);
    }
}
