//! Safety checks for data from outside (core/security.py): archives, metadata paths, hosts, JVM arguments, redaction
//! and the page's content security policy. Messages are Python's, word for word.

use crate::error::{VxError, VxResult};
use crate::longpath::long_path;
use fancy_regex::Regex as FRegex;
use regex::Regex;
use std::fs::File;
use std::io::{Read, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};
use std::sync::{Arc, LazyLock, Mutex};

pub const MAX_ARCHIVE_FILES: usize = 20_000;
pub const MAX_ARCHIVE_BYTES: u64 = 2 * 1024 * 1024 * 1024;
pub const MAX_MEMBER_BYTES: u64 = 512 * 1024 * 1024;
pub const MAX_RATIO: u64 = 1000;
pub const MAX_PATH_LEN: usize = 240;
pub const EXECUTABLE_EXT: &[&str] = &[
    ".exe", ".dll", ".bat", ".cmd", ".com", ".scr", ".msi", ".ps1", ".vbs", ".sh", ".command",
    ".app", ".so", ".dylib", ".lnk", ".py",
];

fn reserved(stem: &str) -> bool {
    let s = stem.to_lowercase();
    matches!(s.as_str(), "con" | "prn" | "aux" | "nul")
        || ((s.starts_with("com") || s.starts_with("lpt"))
            && s.len() == 4
            && matches!(s.as_bytes()[3], b'1'..=b'9'))
}

fn bad_char(c: char) -> bool {
    "<>:\"|?*".contains(c) || (c as u32) < 32
}

fn head(s: &str, n: usize) -> String {
    s.chars().take(n).collect()
}

/// A relative path from pack metadata, normalised to forward slashes, or a validation error.
pub fn safe_relative(path: &str) -> VxResult<String> {
    if path.is_empty() || path.chars().count() > MAX_PATH_LEN || path.contains('\0') {
        return Err(VxError::validation(
            "The pack contains an invalid file path",
        ));
    }
    let rel = path.replace('\\', "/");
    let parts: Vec<&str> = rel.split('/').collect();
    if rel.starts_with('/')
        || parts[0].contains(':')
        || parts.iter().any(|p| matches!(*p, "" | "." | ".."))
    {
        return Err(VxError::validation(format!(
            "The pack contains an unsafe path: {}",
            head(path, 80)
        )));
    }
    for p in &parts {
        if *p != p.trim_end_matches([' ', '.'])
            || p.chars().any(bad_char)
            || reserved(p.split('.').next().unwrap_or(""))
            || p.chars().count() > 200
        {
            return Err(VxError::validation(format!(
                "The pack contains an unusable file name: {}",
                head(path, 80)
            )));
        }
    }
    Ok(parts.join("/"))
}

/// HTTPS only, and the host (or a subdomain of it) must be on the list.
pub fn host_in(url: &str, hosts: &[&str]) -> bool {
    let Ok(u) = url::Url::parse(url) else {
        return false;
    };
    let host = u.host_str().unwrap_or("").to_lowercase();
    u.scheme() == "https"
        && hosts
            .iter()
            .any(|h| host == *h || host.ends_with(&format!(".{h}")))
}

static HOST_LABEL: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"^[a-z0-9](?:[a-z0-9-]{0,61}[a-z0-9])?(?:\.[a-z0-9](?:[a-z0-9-]{0,61}[a-z0-9])?)+$")
        .unwrap()
});

/// The host of an https address a person may open in their browser (no logins, no IPs, no punycode look-alikes).
pub fn external_host(url: &str) -> VxResult<String> {
    let refuse = || VxError::validation("Only plain https addresses can be opened from here");
    // urlsplit-like: scheme, netloc, hostname without parsing IDNA (url::Url would punycode-encode look-alikes)
    let (scheme, rest) = url.split_once("://").ok_or_else(refuse)?;
    let netloc = rest.split(['/', '?', '#']).next().unwrap_or("");
    let hostport = netloc.rsplit('@').next().unwrap_or("");
    let host = if hostport.starts_with('[') {
        hostport
            .split(']')
            .next()
            .unwrap_or("")
            .trim_start_matches('[')
            .to_string()
    } else {
        hostport.split(':').next().unwrap_or("").to_lowercase()
    };
    let labels: Vec<&str> = host.split('.').collect();
    let plain = HOST_LABEL.is_match(&host)
        && labels.len() >= 2
        && !labels.last().unwrap().chars().all(|c| c.is_ascii_digit())
        && !labels.iter().any(|l| l.starts_with("xn--"));
    if !scheme.eq_ignore_ascii_case("https") || host.is_empty() || netloc.contains('@') || !plain {
        return Err(refuse());
    }
    Ok(host)
}

pub fn is_executable_name(name: &str) -> bool {
    let low = name.to_lowercase();
    let file = low.rsplit('/').next().unwrap_or("");
    match file.rfind('.') {
        Some(i) if i > 0 => EXECUTABLE_EXT.contains(&&file[i..]),
        _ => false,
    }
}

/// A name that is safe in any archive or folder: no paths, no controls, no leading dots.
pub fn clean_file_name(name: &str, fallback: &str) -> String {
    let normalized = name.replace('\\', "/");
    let last = normalized.rsplit('/').next().unwrap_or("");
    let replaced: String = last
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || "._ ()+-".contains(c) {
                c
            } else {
                '_'
            }
        })
        .collect();
    let clean: String = replaced
        .trim_matches([' ', '.'])
        .chars()
        .take(120)
        .collect();
    if clean.is_empty() {
        fallback.to_string()
    } else {
        clean
    }
}

pub fn hash_file(path: &Path, algo: &str) -> std::io::Result<String> {
    let mut f = File::open(path)?;
    let mut buf = vec![0u8; 1024 * 1024];
    macro_rules! run {
        ($h:expr) => {{
            let mut h = $h;
            loop {
                let n = f.read(&mut buf)?;
                if n == 0 {
                    break;
                }
                h.update(&buf[..n]);
            }
            hex::encode(h.finalize())
        }};
    }
    Ok(match algo {
        "sha1" => {
            use sha1::Digest as _;
            run!(sha1::Sha1::new())
        }
        "sha256" => {
            use sha2::Digest as _;
            run!(sha2::Sha256::new())
        }
        "sha512" => {
            use sha2::Digest as _;
            run!(sha2::Sha512::new())
        }
        other => {
            return Err(std::io::Error::new(
                std::io::ErrorKind::InvalidInput,
                format!("unsupported hash type {other}"),
            ))
        }
    })
}

/// `Path.resolve()` (non-strict): follows the links that exist, keeps the rest as written.
pub fn resolve(path: &Path) -> PathBuf {
    use std::path::Component;
    let abs = if path.is_absolute() {
        path.to_path_buf()
    } else {
        std::env::current_dir().unwrap_or_default().join(path)
    };
    let comps: Vec<Component> = abs.components().collect();
    for split in (1..=comps.len()).rev() {
        let head: PathBuf = comps[..split].iter().collect();
        if let Ok(mut out) = head.canonicalize() {
            for c in &comps[split..] {
                match c {
                    Component::ParentDir => {
                        out.pop();
                    }
                    Component::Normal(n) => out.push(n),
                    _ => {}
                }
            }
            if cfg!(windows) {
                if let Some(text) = out.to_str() {
                    return crate::longpath::simplified(text).into();
                }
            }
            return out;
        }
    }
    abs
}

pub fn is_inside(path: &Path, root: &Path) -> bool {
    resolve(path).starts_with(resolve(root))
}

/// `relative` joined under `root`; refuses traversal and any link that leaves root.
pub fn safe_join(root: &Path, relative: &str) -> VxResult<PathBuf> {
    let rel = safe_relative(relative)?;
    let path = rel
        .split('/')
        .fold(root.to_path_buf(), |p, part| p.join(part));
    if !is_inside(&path, root) {
        return Err(VxError::validation(format!(
            "That path leaves its folder: {}",
            head(relative, 80)
        )));
    }
    Ok(path)
}

// --- zip archives ----------------------------------------------------------------------------------------------------
#[derive(Debug, Clone)]
pub struct ZipEntry {
    pub index: usize,
    /// normalised by `safe_relative`
    pub name: String,
    /// as the archive wrote it (Python's `info.filename`)
    pub raw_name: String,
    pub size: u64,
}

pub struct ZipLimits {
    pub max_files: usize,
    pub max_total: u64,
    pub max_member: u64,
    pub max_ratio: u64,
}

impl Default for ZipLimits {
    fn default() -> Self {
        Self {
            max_files: MAX_ARCHIVE_FILES,
            max_total: MAX_ARCHIVE_BYTES,
            max_member: MAX_MEMBER_BYTES,
            max_ratio: MAX_RATIO,
        }
    }
}

/// code points 0x80..=0xFF of Python's `cp437` codec (names without the UTF-8 flag are decoded with it)
const CP437_HIGH: &str = "ÇüéâäàåçêëèïîìÄÅÉæÆôöòûùÿÖÜ¢£¥₧ƒáíóúñÑªº¿⌐¬½¼¡«»░▒▓│┤╡╢╖╕╣║╗╝╜╛┐└┴┬├─┼╞╟╚╔╩╦╠═╬╧╨╤╥╙╘╒╓╫╪┘┌█▄▌▐▀αßΓπΣσµτΦΘΩδ∞φε∩≡±≥≤⌠⌡÷≈°∙·√ⁿ²■\u{a0}";

/// An entry name the way Python's zipfile reads it: UTF-8 when the archive says so, otherwise cp437, and cut at the
/// first NUL byte (so `a\0b` is the name `a`, never a name that C code would read differently).
fn decode_name(raw: &[u8], flags: u16) -> String {
    let raw = raw.split(|b| *b == 0).next().unwrap_or(&[]);
    if flags & 0x800 != 0 {
        return String::from_utf8_lossy(raw).into_owned();
    }
    let high: Vec<char> = CP437_HIGH.chars().collect();
    raw.iter()
        .map(|&b| {
            if b < 0x80 {
                b as char
            } else {
                high[(b - 0x80) as usize]
            }
        })
        .collect()
}

/// One record of the central directory, as written.
#[derive(Debug, Clone)]
pub struct Central {
    pub name: String,
    pub flags: u16,
    pub size: u64,
    pub csize: u64,
    pub ext_attr: u32,
    /// compression method (0 stored, 8 deflated)
    pub method: u16,
    /// high byte of "version made by" (Python's `create_system`, 3 = Unix)
    pub system: u8,
}

/// Every central directory record, in order. The zip crate keeps entries in a map keyed by name, so a second entry with
/// the same name silently disappears from it; validation must see what the archive actually says, as Python does.
pub fn walk_central(zip: &mut Zip) -> VxResult<Vec<Central>> {
    let bad = |e: std::io::Error| VxError::validation(format!("The archive is damaged: {e}"));
    let mut f = std::io::BufReader::new(
        File::open(&zip.path)
            .map_err(|e| VxError::validation(format!("Could not read the file: {e}")))?,
    );
    f.seek(SeekFrom::Start(zip.archive.central_directory_start()))
        .map_err(bad)?;
    let mut out = Vec::new();
    loop {
        let mut h = [0u8; 46];
        if f.read_exact(&mut h).is_err() || h[..4] != [0x50, 0x4b, 0x01, 0x02] {
            break;
        }
        if out.len() >= MAX_WALKED {
            return Err(VxError::validation(format!(
                "The archive has too many files ({})",
                out.len()
            )));
        }
        let u16_at = |o: usize| u16::from_le_bytes([h[o], h[o + 1]]) as usize;
        let u32_at = |o: usize| u32::from_le_bytes([h[o], h[o + 1], h[o + 2], h[o + 3]]);
        let (name_len, extra_len, comment_len) = (u16_at(28), u16_at(30), u16_at(32));
        let mut name = vec![0u8; name_len];
        let mut extra = vec![0u8; extra_len];
        f.read_exact(&mut name).map_err(bad)?;
        f.read_exact(&mut extra).map_err(bad)?;
        f.seek_relative(comment_len as i64).map_err(bad)?;
        let (mut size, mut csize) = (u32_at(24) as u64, u32_at(20) as u64);
        let need = (size == 0xFFFF_FFFF, csize == 0xFFFF_FFFF);
        let mut at = 0;
        while at + 4 <= extra.len() {
            let (id, len) = (
                u16::from_le_bytes([extra[at], extra[at + 1]]),
                u16::from_le_bytes([extra[at + 2], extra[at + 3]]) as usize,
            );
            let body = &extra[(at + 4).min(extra.len())..(at + 4 + len).min(extra.len())];
            if id == 1 {
                let mut p = 0;
                let mut take = |want: bool, into: &mut u64| {
                    if want && p + 8 <= body.len() {
                        *into = u64::from_le_bytes(body[p..p + 8].try_into().unwrap());
                        p += 8;
                    }
                };
                take(need.0, &mut size);
                take(need.1, &mut csize);
            }
            at += 4 + len;
        }
        out.push(Central {
            name: decode_name(&name, u16_at(8) as u16),
            flags: u16_at(8) as u16,
            size,
            csize,
            ext_attr: u32_at(38),
            method: u16_at(10) as u16,
            system: h[5],
        });
    }
    Ok(out)
}

const MAX_WALKED: usize = 5_000_000;

/// An opened zip and the path it came from (`check_zip` reads raw central-directory bytes through it).
pub struct Zip {
    pub path: PathBuf,
    pub archive: zip::ZipArchive<File>,
    /// Archive-wide cap on real bytes written, set by `check_zip` to its `max_total`.
    budget: u64,
    /// Real bytes written so far by `extract_member`, counted against `budget`.
    extracted: u64,
}

/// Open a zip file for `check_zip` / `extract_member`.
pub fn open_zip(path: &Path) -> VxResult<Zip> {
    let f = File::open(path)
        .map_err(|e| VxError::validation(format!("Could not read the file: {e}")))?;
    let archive = zip::ZipArchive::new(f)
        .map_err(|e| VxError::validation(format!("The file is not a readable archive: {e}")))?;
    Ok(Zip {
        path: path.to_path_buf(),
        archive,
        budget: u64::MAX,
        extracted: 0,
    })
}

/// Every file entry of an archive, after refusing hostile ones. Directories are dropped from the result.
pub fn check_zip(zip: &mut Zip, lim: &ZipLimits) -> VxResult<Vec<ZipEntry>> {
    let records = walk_central(zip)?;
    if records.len() > lim.max_files {
        return Err(VxError::validation(format!(
            "The archive has too many files ({})",
            records.len()
        )));
    }
    let mut files = Vec::new();
    let mut seen = std::collections::HashSet::new();
    let mut total = 0u64;
    for (index, c) in records.iter().enumerate() {
        // Some Windows tools write directory entries with a backslash ("config\\").
        if c.name.ends_with(['/', '\\']) {
            safe_relative(c.name.trim_end_matches(['/', '\\']))?;
            continue;
        }
        let name = safe_relative(&c.name)?;
        if !seen.insert(name.to_lowercase()) {
            return Err(VxError::validation(format!(
                "The archive lists {name} twice"
            )));
        }
        if c.flags & 0x1 != 0 {
            return Err(VxError::validation("The archive is password protected"));
        }
        if (c.ext_attr >> 16) & 0o170000 == 0o120000 {
            return Err(VxError::validation(format!(
                "The archive contains a link ({name}), which is not allowed"
            )));
        }
        if c.size > lim.max_member {
            return Err(VxError::validation(format!("{name} is too large")));
        }
        if c.size > lim.max_ratio.saturating_mul(c.csize.max(1)) {
            return Err(VxError::validation(format!(
                "{name} is compressed suspiciously well, so it was not unpacked"
            )));
        }
        total = total.saturating_add(c.size);
        if total > lim.max_total {
            return Err(VxError::validation("The archive unpacks to too much data"));
        }
        files.push(ZipEntry {
            index,
            name,
            raw_name: c.name.clone(),
            size: c.size,
        });
    }
    // what the reader will unpack from must be the list that was just vetted
    if zip.archive.len() != records.len() {
        return Err(VxError::validation(
            "The archive is damaged: its file list is inconsistent",
        ));
    }
    zip.budget = lim.max_total;
    zip.extracted = 0;
    Ok(files)
}

/// One small member's bytes, never reading past `limit` whatever the header claims.
pub fn read_member(z: &mut Zip, name: &str, limit: u64) -> VxResult<Vec<u8>> {
    let mut f = z
        .archive
        .by_name(name)
        .map_err(|_| VxError::validation(format!("The archive has no readable {name}")))?;
    let mut data = Vec::new();
    (&mut f)
        .take(limit + 1)
        .read_to_end(&mut data)
        .map_err(|_| VxError::validation(format!("The archive has no readable {name}")))?;
    if data.len() as u64 > limit {
        return Err(VxError::validation(format!("{name} is too large")));
    }
    Ok(data)
}

/// Stream one member to `dest` (parents made), returning its sha1. The real bytes are capped at the member's declared
/// size and at `limit`, and counted against the archive-wide total set by `check_zip`. A member whose data does not
/// match its declared size, either way, is refused.
pub fn extract_member(z: &mut Zip, entry: &ZipEntry, dest: &Path, limit: u64) -> VxResult<String> {
    if let Some(p) = dest.parent() {
        std::fs::create_dir_all(p)
            .map_err(|e| VxError::validation(format!("Could not unpack {}: {e}", entry.name)))?;
    }
    let budget_left = z.budget.saturating_sub(z.extracted);
    let result = (|| -> VxResult<(String, u64)> {
        let mut src = z
            .archive
            .by_index(entry.index)
            .map_err(|e| VxError::validation(format!("Could not unpack {}: {e}", entry.name)))?;
        let mut out = File::create(dest)
            .map_err(|e| VxError::validation(format!("Could not unpack {}: {e}", entry.name)))?;
        use sha1::Digest as _;
        let mut digest = sha1::Sha1::new();
        let mut written = 0u64;
        let mut buf = vec![0u8; 256 * 1024];
        loop {
            let n = src.read(&mut buf).map_err(|e| {
                // zip 9 enforces the declared size while reading: report it as the check below does
                if e.to_string().contains("larger than its declared") {
                    VxError::validation(format!(
                        "{} is larger than it claims, so it was not unpacked",
                        entry.name
                    ))
                } else {
                    VxError::validation(format!("Could not unpack {}: {e}", entry.name))
                }
            })?;
            if n == 0 {
                break;
            }
            written += n as u64;
            if written > entry.size {
                return Err(VxError::validation(format!(
                    "{} is larger than it claims, so it was not unpacked",
                    entry.name
                )));
            }
            if written > limit {
                return Err(VxError::validation(format!("{} is too large", entry.name)));
            }
            if written > budget_left {
                return Err(VxError::validation("The archive unpacks to too much data"));
            }
            digest.update(&buf[..n]);
            out.write_all(&buf[..n]).map_err(|e| {
                VxError::validation(format!("Could not unpack {}: {e}", entry.name))
            })?;
        }
        if written != entry.size {
            return Err(VxError::validation(format!(
                "{} is smaller than it claims, so it was not unpacked",
                entry.name
            )));
        }
        Ok((hex::encode(digest.finalize()), written))
    })();
    match result {
        Ok((digest, written)) => {
            z.extracted = z.extracted.saturating_add(written);
            Ok(digest)
        }
        Err(e) => {
            let _ = std::fs::remove_file(dest);
            Err(e)
        }
    }
}

pub const MAX_RUNTIME_FILES: usize = 50_000;
pub const MAX_RUNTIME_BYTES: u64 = 6 * 1024 * 1024 * 1024;
pub const MAX_RUNTIME_MEMBER: u64 = 2 * 1024 * 1024 * 1024;

fn decompressor(archive: &Path) -> std::io::Result<Box<dyn Read>> {
    let mut f = File::open(archive)?;
    let mut magic = [0u8; 6];
    let n = f.read(&mut magic)?;
    f.seek(SeekFrom::Start(0))?;
    Ok(if n >= 2 && magic[..2] == [0x1f, 0x8b] {
        Box::new(flate2::read::GzDecoder::new(f))
    } else if n >= 6 && magic == [0xfd, b'7', b'z', b'X', b'Z', 0] {
        Box::new(xz2::read::XzDecoder::new(f))
    } else {
        Box::new(f)
    })
}

/// Unpack a .zip or .tar(.gz/.xz) into `dest`: traversal, escaping links, device files and bombs are refused first.
pub fn safe_extract(archive: &Path, dest: &Path) -> VxResult<()> {
    safe_extract_limited(
        archive,
        dest,
        MAX_RUNTIME_FILES,
        MAX_RUNTIME_BYTES,
        MAX_RUNTIME_MEMBER,
    )
}

/// `safe_extract` with explicit caps (Python's tests monkeypatch the module constants instead).
pub fn safe_extract_limited(
    archive: &Path,
    dest: &Path,
    max_files: usize,
    max_bytes: u64,
    max_member: u64,
) -> VxResult<()> {
    let name = archive
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default();
    let fail = |e: String| VxError::validation(format!("Could not unpack {name}: {e}"));
    std::fs::create_dir_all(dest).map_err(|e| fail(e.to_string()))?;
    let root = long_path(&resolve(dest));
    if name.ends_with(".zip") {
        let mut z = open_zip(archive)?;
        let lim = ZipLimits {
            max_files,
            max_total: max_bytes,
            max_member,
            max_ratio: MAX_RATIO,
        };
        for e in check_zip(&mut z, &lim)? {
            let target = safe_join(&root, &e.name)?;
            extract_member(&mut z, &e, &target, max_member)?;
        }
        return Ok(());
    }
    // Pass 1: check every member (as Python's _tar_members), pass 2: extract.
    let mut t = tar::Archive::new(decompressor(archive).map_err(|e| fail(e.to_string()))?);
    let mut total = 0u64;
    let mut count = 0usize;
    let mut links = crate::tar_links::LinkMap::default();
    for entry in t.entries().map_err(|e| fail(e.to_string()))? {
        let entry = entry.map_err(|e| fail(e.to_string()))?;
        if is_pax_meta(entry.header().entry_type()) {
            continue; // metadata (git archive writes the commit here), never a member, as in Python's tarfile
        }
        count += 1;
        if count > max_files {
            return Err(VxError::validation("The archive has too many files"));
        }
        let mname = entry
            .path()
            .map_err(|e| fail(e.to_string()))?
            .to_string_lossy()
            .into_owned();
        let kind = entry.header().entry_type();
        // long_path again: `root` carries the Windows prefix and `resolve` drops it
        let target = long_path(&resolve(&root.join(&mname)));
        let ok_kind = kind.is_file()
            || kind.is_dir()
            || kind.is_symlink()
            || kind.is_hard_link()
            || kind == tar::EntryType::Continuous;
        if !target.starts_with(&root) || !ok_kind {
            return Err(VxError::validation(format!(
                "The archive holds an unsafe entry: {}",
                head(&mname, 80)
            )));
        }
        if kind.is_symlink() || kind.is_hard_link() {
            let link = entry
                .link_name()
                .ok()
                .flatten()
                .map(|l| l.to_string_lossy().into_owned())
                .unwrap_or_default();
            if !links.check(&mname, kind.is_hard_link(), &link) {
                return Err(VxError::validation(format!(
                    "The archive holds a link that leaves its folder: {}",
                    head(&mname, 80)
                )));
            }
        } else if !links.plain(&mname) {
            return Err(VxError::validation(format!(
                "The archive replaces a link with a file: {}",
                head(&mname, 80)
            )));
        }
        let size = entry.header().size().unwrap_or(0);
        total += size;
        if size > max_member || total > max_bytes {
            return Err(VxError::validation("The archive unpacks to too much data"));
        }
    }
    let mut t = tar::Archive::new(decompressor(archive).map_err(|e| fail(e.to_string()))?);
    t.set_preserve_permissions(false); // the "data" filter: no setuid/setgid/sticky, no foreign owners
    t.set_unpack_xattrs(false);
    t.set_overwrite(true);
    for entry in t.entries().map_err(|e| fail(e.to_string()))? {
        let mut entry = entry.map_err(|e| fail(e.to_string()))?;
        if is_pax_meta(entry.header().entry_type()) {
            continue;
        }
        let shown = entry
            .path()
            .map(|p| p.to_string_lossy().into_owned())
            .unwrap_or_default();
        if !entry.unpack_in(&root).map_err(|e| fail(e.to_string()))? {
            return Err(VxError::validation(format!(
                "The archive holds an unsafe entry: {}",
                head(&shown, 80)
            )));
        }
    }
    Ok(())
}

/// pax extended headers: per-entry (`x`) and global (`g`)
fn is_pax_meta(kind: tar::EntryType) -> bool {
    matches!(
        kind,
        tar::EntryType::XGlobalHeader | tar::EntryType::XHeader
    )
}

pub const MAX_JAR_ENTRIES: u32 = 50_000;
pub const MAX_JAR_DIRECTORY: u32 = 16 * 1024 * 1024;
pub const MAX_JAR_BYTES: u64 = 1024 * 1024 * 1024;

/// Open an untrusted .jar for reading members, after checking its table of contents is a sane size.
pub fn open_jar(path: &Path) -> VxResult<Zip> {
    let read_err = |e: std::io::Error| VxError::validation(format!("Could not read the file: {e}"));
    let size = std::fs::metadata(path).map_err(read_err)?.len();
    if size > MAX_JAR_BYTES {
        return Err(VxError::validation("The file is too large to be a mod"));
    }
    let mut f = File::open(path).map_err(read_err)?;
    f.seek(SeekFrom::Start(size.saturating_sub(65_557)))
        .map_err(read_err)?;
    let mut tail = Vec::new();
    f.read_to_end(&mut tail).map_err(read_err)?;
    let at = tail.windows(4).rposition(|w| w == b"PK\x05\x06");
    let Some(at) = at.filter(|a| tail.len() - a >= 22) else {
        return Err(VxError::validation("This file is not a readable .jar"));
    };
    let entries = u16::from_le_bytes([tail[at + 10], tail[at + 11]]);
    let directory = u32::from_le_bytes(tail[at + 12..at + 16].try_into().unwrap());
    if entries == 0xFFFF
        || directory == 0xFFFF_FFFF
        || u32::from(entries) > MAX_JAR_ENTRIES
        || directory > MAX_JAR_DIRECTORY
    {
        return Err(VxError::validation(
            "The file lists too many entries to be a mod",
        ));
    }
    open_zip(path).map_err(|_| VxError::validation("This file is not a readable .jar"))
}

// --- JVM arguments that need a person's confirmation ------------------------------------------------------------------
const JVM_RISKS: &[(&str, &str, &str)] = &[
    (
        "-javaagent:",
        "loads an agent that can rewrite any code in the game",
        "red",
    ),
    ("-agentpath:", "loads native code into the game", "red"),
    (
        "-agentlib:",
        "loads an agent library (often used for remote debugging)",
        "red",
    ),
    ("-xbootclasspath", "replaces core Java classes", "red"),
    (
        "-xx:onerror=",
        "runs a program when the game crashes",
        "red",
    ),
    (
        "-xx:onoutofmemoryerror=",
        "runs a program when the game runs out of memory",
        "red",
    ),
    (
        "-xx:vmoptionsfile",
        "reads more options from a file that is not shown here",
        "amber",
    ),
    (
        "-xx:flags=",
        "reads more options from a file that is not shown here",
        "amber",
    ),
    (
        "-djava.security.manager",
        "changes the Java security rules",
        "red",
    ),
    (
        "-djava.security.policy",
        "changes the Java security rules",
        "red",
    ),
    (
        "-dlog4j.configurationfile=http",
        "downloads its logging setup from a web address",
        "red",
    ),
    (
        "-dlog4j2.configurationfile=http",
        "downloads its logging setup from a web address",
        "red",
    ),
    (
        "-dlog4j2.formatmsglookups=true",
        "turns on message lookups (the Log4Shell weakness)",
        "red",
    ),
    (
        "-dlog4j2.formatmsgnolookups=false",
        "turns on message lookups (the Log4Shell weakness)",
        "red",
    ),
    (
        "-dcom.sun.jndi",
        "changes how remote names are looked up",
        "red",
    ),
    (
        "-dcom.sun.management.jmxremote",
        "opens the game to remote management",
        "amber",
    ),
    ("-xrunjdwp", "opens a remote debugging port", "amber"),
    ("-xdebug", "turns on remote debugging", "amber"),
    (
        "@",
        "reads more options from a file that is not shown here",
        "amber",
    ),
];

/// `[{arg, reason, level}]` for JVM arguments that need a person's confirmation. Matching ignores case.
pub fn risky_jvm_args<'a>(args: impl IntoIterator<Item = &'a str>) -> Vec<serde_json::Value> {
    let mut out = Vec::new();
    for arg in args {
        let low = arg.to_lowercase();
        if let Some((_, reason, level)) = JVM_RISKS.iter().find(|(p, _, _)| low.starts_with(p)) {
            out.push(serde_json::json!({"arg": head(arg, 80), "reason": reason, "level": level}));
        }
    }
    out
}

// --- redaction ----------------------------------------------------------------------------------------------------
pub const REDACTED: &str = "<redacted>";
const KEY_NAMES: &str = "access[_-]?token|refresh[_-]?token|id[_-]?token|device[_-]?code|identity[_-]?token|client[_-]?secret|api[_-]?key|x-api-key|authorization|password|passwd|secret|session[_-]?id|xuid|sessionid|bearer|rpsticket|xtoken";

static PATTERNS: LazyLock<Vec<(FRegex, String)>> = LazyLock::new(|| {
    let r = REDACTED;
    let p = |pat: &str, rep: String| (FRegex::new(pat).unwrap(), rep);
    vec![
        p(
            &format!(
                r#"(?i)(\b(?:{KEY_NAMES})\b["']?\s*[:=]\s*["']?)(?:bearer\s+)?[^\s"',&;}}]{{6,}}"#
            ),
            format!("${{1}}{r}"),
        ),
        p(
            r"(--(?:accessToken|session|xuid|clientId|userProperties|uuid|username)[\s,=]+)[^\s,\]]+",
            format!("${{1}}{r}"),
        ),
        p(
            r"(?i)\bbearer\s+[A-Za-z0-9._~+/=\-]{8,}",
            format!("Bearer {r}"),
        ),
        p(
            r"\beyJ[A-Za-z0-9_\-]{8,}(?:\.[A-Za-z0-9_\-]*){2,4}",
            r.to_string(),
        ),
        p(r#"\bXBL3\.0 x=[^\s"']+"#, r.to_string()),
        p(
            r#"(?<![A-Za-z0-9._\-])M\.[A-Z][A-Z0-9_]*\.[^\s"'<>]{16,}"#,
            r.to_string(),
        ),
        p(
            r"(?<![A-Za-z0-9+/_\-])(?:d=)?Ew[A-Za-z0-9+/_\-]{40,}={0,2}",
            r.to_string(),
        ),
        p(
            r#"(?i)([?&](?:key|token|access_token|api_key|code|secret|signature|sig)=)[^&\s"']+"#,
            format!("${{1}}{r}"),
        ),
        p(r"(?i)(https?://)[^/\s:@]+:[^/\s@]+@", format!("${{1}}{r}@")),
        p(r"(Setting user:\s*)\S+", "${1}<player>".into()),
        p(
            r"[A-Za-z0-9._%+\-]{1,64}@[A-Za-z0-9\-]{1,63}(?:\.[A-Za-z0-9\-]{1,63})+",
            "<email>".into(),
        ),
        p(
            r#"(?i)([A-Z]:[\\/]+Users[\\/]+)[^\\/\s"'<>|]+"#,
            "${1}<user>".into(),
        ),
        p(r#"(/home/|/Users/)[^/\s"'<>|]+"#, "${1}<user>".into()),
    ]
});
static LONG_TOKEN: LazyLock<FRegex> = LazyLock::new(|| {
    FRegex::new(r"(?<![A-Za-z0-9_\-])[A-Za-z0-9_\-]{60,}(?![A-Za-z0-9_\-])").unwrap()
});
const MAX_SECRETS: usize = 64;
static SECRETS: Mutex<Vec<String>> = Mutex::new(Vec::new());

/// Remember a secret (a token) so it is masked wherever it shows up. Short values are ignored.
pub fn register_secret(value: &str) {
    if value.chars().count() >= 8 {
        let mut s = SECRETS.lock().unwrap();
        if !s.iter().any(|x| x == value) {
            s.push(value.to_string());
            let extra = s.len().saturating_sub(MAX_SECRETS);
            s.drain(..extra);
        }
    }
}

pub fn forget_secrets() {
    SECRETS.lock().unwrap().clear();
}

/// `getpass.getuser()`: LOGNAME, USER, LNAME, USERNAME, then the password database.
pub fn login_name() -> String {
    for var in ["LOGNAME", "USER", "LNAME", "USERNAME"] {
        if let Ok(v) = std::env::var(var) {
            if !v.is_empty() {
                return v;
            }
        }
    }
    // getpwuid returns shared static memory: ask once (the OnceLock lets only one thread in) and keep the answer
    #[cfg(unix)]
    {
        static PASSWD: std::sync::OnceLock<String> = std::sync::OnceLock::new();
        return PASSWD
            .get_or_init(|| unsafe {
                let pw = libc::getpwuid(libc::geteuid());
                if pw.is_null() || (*pw).pw_name.is_null() {
                    return String::new();
                }
                std::ffi::CStr::from_ptr((*pw).pw_name)
                    .to_string_lossy()
                    .into_owned()
            })
            .clone();
    }
    #[allow(unreachable_code)]
    String::new()
}

fn subn(re: &FRegex, text: &str, rep: &str) -> (String, usize) {
    let n = re.find_iter(text).filter(|m| m.is_ok()).count();
    if n == 0 {
        return (text.to_string(), 0);
    }
    (re.replace_all(text, rep).into_owned(), n)
}

/// (redacted text, how many things were masked).
pub fn redact_counted(text: &str, extra: &[&str]) -> (String, usize) {
    if text.is_empty() {
        return (String::new(), 0);
    }
    let mut text = text.to_string();
    let mut count = 0;
    let known = SECRETS.lock().unwrap().clone();
    for value in known
        .iter()
        .map(String::as_str)
        .chain(extra.iter().copied())
    {
        if value.chars().count() >= 3 && text.contains(value) {
            count += text.matches(value).count();
            text = text.replace(
                value,
                if extra.contains(&value) {
                    "<player>"
                } else {
                    REDACTED
                },
            );
        }
    }
    for (re, rep) in PATTERNS.iter() {
        let (t, n) = subn(re, &text, rep);
        text = t;
        count += n;
    }
    let mut n = 0;
    text = LONG_TOKEN
        .replace_all(&text, |c: &fancy_regex::Captures| {
            let m = c.get(0).unwrap().as_str();
            if m.chars().all(|ch| ch.is_ascii_hexdigit()) {
                m.to_string()
            } else {
                n += 1;
                REDACTED.to_string()
            }
        })
        .into_owned();
    // Python's subn counts every match, hashes included (they are replaced by themselves).
    count += n + hash_matches(&text);
    let user = login_name();
    if user.chars().count() >= 4
        && !["user", "root", "admin", "runner", "claude"].contains(&user.to_lowercase().as_str())
    {
        if let Some(re) = login_pattern(&user) {
            let (t, k) = subn(&re, &text, "<user>");
            text = t;
            count += k;
        }
    }
    (text, count)
}

/// The pattern that masks the login name. Compiled once per login name, not for every log line.
fn login_pattern(user: &str) -> Option<Arc<FRegex>> {
    static CACHE: Mutex<Option<(String, Arc<FRegex>)>> = Mutex::new(None);
    let mut cache = CACHE.lock().unwrap();
    if let Some((name, re)) = cache.as_ref() {
        if name == user {
            return Some(Arc::clone(re));
        }
    }
    let re = Arc::new(
        FRegex::new(&format!(
            r"(?<![A-Za-z0-9]){}(?![A-Za-z0-9])",
            fancy_regex::escape(user)
        ))
        .ok()?,
    );
    *cache = Some((user.to_string(), Arc::clone(&re)));
    Some(re)
}

fn hash_matches(text: &str) -> usize {
    LONG_TOKEN
        .find_iter(text)
        .filter_map(Result::ok)
        .filter(|m| m.as_str().chars().all(|c| c.is_ascii_hexdigit()))
        .count()
}

pub fn redact_text(text: &str, extra: &[&str]) -> String {
    redact_counted(text, extra).0
}

/// The page's content security policy (core/security.py CSP), sent on every UI response.
pub const CSP: &str = "default-src 'none'; script-src 'self' 'unsafe-eval'; style-src 'self'; font-src 'self'; connect-src 'self'; img-src 'self' data: blob: https://cdn.modrinth.com https://media.forgecdn.net https://*.forgecdn.net https://horizon-rust.github.io; media-src 'self' blob:; worker-src 'self' blob:; object-src 'none'; base-uri 'none'; form-action 'none'; frame-ancestors 'none'";
