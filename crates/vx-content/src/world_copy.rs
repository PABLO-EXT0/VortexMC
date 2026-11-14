//! services/world_copy.py: copying a world folder safely: scan, copy with progress, verify, and the volume/space
//! questions around it. A world is untrusted data, so the scan refuses anything that is not a plain file or folder.

use serde_json::json;
use std::collections::{BTreeMap, VecDeque};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::Instant;
use vx_core::{VxError, VxResult};

pub const MAX_FILES: usize = 200_000;
pub const MAX_DEPTH: usize = 64;
pub const MAX_BYTES: u64 = 1 << 42;
pub const CHUNK: usize = 1024 * 1024;
pub const SPACE_MARGIN: u64 = 256 * 1024 * 1024;

pub fn link_error(msg: impl Into<String>) -> VxError {
    VxError::new("world_has_links", msg)
}

#[derive(Debug, Default, Clone)]
pub struct Scan {
    /// posix path inside the world -> size
    pub files: BTreeMap<String, u64>,
    pub dirs: Vec<String>,
    pub bytes: u64,
}

impl Scan {
    pub fn count(&self) -> usize {
        self.files.len()
    }
}

fn leaf(p: &Path) -> String {
    p.file_name()
        .map(|n| n.to_string_lossy().to_string())
        .unwrap_or_default()
}

/// Every file and folder under root. A link or special file is `world_has_links`; the caps are validation errors.
pub fn scan(root: &Path, max_files: usize) -> VxResult<Scan> {
    match std::fs::symlink_metadata(root) {
        Ok(m) if m.is_dir() && !m.file_type().is_symlink() => {}
        Ok(_) => {
            return Err(link_error(
                "That world folder is a link. VortexMC only moves real folders.",
            ))
        }
        Err(e) => return Err(VxError::fs(format!("Could not read {}: {e}", leaf(root)))),
    }
    let mut out = Scan::default();
    let mut stack: Vec<(PathBuf, String, usize)> = vec![(root.to_path_buf(), String::new(), 0)];
    while let Some((folder, rel, depth)) = stack.pop() {
        if depth > MAX_DEPTH {
            return Err(VxError::validation(
                "That world nests folders too deeply to copy safely",
            ));
        }
        let mut entries: Vec<_> = std::fs::read_dir(&folder)
            .and_then(|rd| rd.collect::<Result<Vec<_>, _>>())
            .map_err(|e| {
                VxError::fs(format!(
                    "Could not read a folder inside {}: {e}",
                    leaf(root)
                ))
            })?;
        entries.sort_by_key(|e| e.file_name());
        for e in entries {
            let name = e.file_name().to_string_lossy().to_string();
            let sub = if rel.is_empty() {
                name.clone()
            } else {
                format!("{rel}/{name}")
            };
            let ft = e.file_type().map_err(|e| VxError::fs(e.to_string()))?;
            if ft.is_symlink() {
                let short: String = sub.chars().take(80).collect();
                return Err(link_error(format!(
                    "The world contains a link ({short}). Links are never followed out of a world, so it was not moved."))
                    .with_details(json!({"path": sub.chars().take(200).collect::<String>()})));
            }
            if ft.is_dir() {
                out.dirs.push(sub.clone());
                stack.push((e.path(), sub, depth + 1));
            } else if ft.is_file() {
                if depth == 0 && name == "session.lock" {
                    continue;
                }
                let size = e.metadata().map(|m| m.len()).unwrap_or(0);
                out.files.insert(sub, size);
                out.bytes += size;
                if out.files.len() > max_files {
                    return Err(VxError::validation(format!(
                        "That world has more than {max_files} files, more than VortexMC copies in one go")));
                }
                if out.bytes > MAX_BYTES {
                    return Err(VxError::validation("That world is too large to copy"));
                }
            } else {
                let short: String = sub.chars().take(80).collect();
                return Err(link_error(format!(
                    "The world contains a special file ({short}) that cannot be copied."
                ))
                .with_details(json!({"path": sub.chars().take(200).collect::<String>()})));
            }
        }
    }
    Ok(out)
}

/// The copy must have exactly the source's files with the same sizes.
pub fn verify(source: &Scan, dest: &Path) -> VxResult<()> {
    let got = scan(dest, MAX_FILES.max(source.count() + 1))?;
    if got.files != source.files {
        let take = |mut v: Vec<String>| {
            v.sort();
            v.truncate(3);
            v
        };
        let missing = take(
            source
                .files
                .keys()
                .filter(|k| !got.files.contains_key(*k))
                .cloned()
                .collect(),
        );
        let changed = take(
            source
                .files
                .iter()
                .filter(|(k, v)| got.files.get(*k).is_some_and(|g| g != *v))
                .map(|(k, _)| k.clone())
                .collect(),
        );
        let extra = take(
            got.files
                .keys()
                .filter(|k| !source.files.contains_key(*k))
                .cloned()
                .collect(),
        );
        return Err(VxError::fs("The copy does not match the original, so nothing was replaced. Check the free space and try again.")
            .with_details(json!({"missing": missing, "changed": changed, "extra": extra})));
    }
    Ok(())
}

/// Bytes moved across a whole transfer, with a speed over the last seconds.
pub struct Meter<'a> {
    pub total: u64,
    inner: Mutex<MeterState>,
    report: Option<Box<dyn Fn(u64, f64) + Send + Sync + 'a>>,
    clock: Box<dyn Fn() -> f64 + Send + Sync>,
}

struct MeterState {
    done: u64,
    samples: VecDeque<(f64, u64)>,
    last: f64,
}

pub const WINDOW: f64 = 4.0;

impl<'a> Meter<'a> {
    pub fn new(total: u64, report: Option<Box<dyn Fn(u64, f64) + Send + Sync + 'a>>) -> Self {
        let start = Instant::now();
        Self::with_clock(
            total,
            report,
            Box::new(move || start.elapsed().as_secs_f64() + 1.0),
        )
    }

    pub fn with_clock(
        total: u64,
        report: Option<Box<dyn Fn(u64, f64) + Send + Sync + 'a>>,
        clock: Box<dyn Fn() -> f64 + Send + Sync>,
    ) -> Self {
        Self {
            total,
            inner: Mutex::new(MeterState {
                done: 0,
                samples: VecDeque::new(),
                last: 0.0,
            }),
            report,
            clock,
        }
    }

    pub fn done(&self) -> u64 {
        self.inner.lock().unwrap().done
    }

    pub fn add(&self, n: u64) {
        let now = (self.clock)();
        let mut s = self.inner.lock().unwrap();
        s.done += n;
        if let Some(report) = &self.report {
            if now - s.last >= 0.1 {
                s.last = now;
                let (done, speed) = (s.done, Self::speed_in(&mut s, now));
                drop(s);
                report(done, speed);
            }
        }
    }

    fn speed_in(s: &mut MeterState, now: f64) -> f64 {
        let done = s.done;
        s.samples.push_back((now, done));
        while s.samples.len() > 2 && now - s.samples[0].0 > WINDOW {
            s.samples.pop_front();
        }
        let (t0, b0) = s.samples[0];
        if now > t0 {
            ((done - b0) as f64 / (now - t0)).max(0.0)
        } else {
            0.0
        }
    }

    pub fn speed(&self) -> f64 {
        let now = (self.clock)();
        Self::speed_in(&mut self.inner.lock().unwrap(), now)
    }
}

/// Copy the scanned files into dest (which must not exist). The caller removes dest on any failure.
pub fn copy_world(
    src: &Path,
    dest: &Path,
    plan: &Scan,
    meter: Option<&Meter>,
    check: &dyn Fn() -> VxResult<()>,
) -> VxResult<()> {
    std::fs::create_dir(dest)
        .map_err(|e| VxError::fs(format!("Could not copy {}: {e}", leaf(src))))?;
    let mut dirs = plan.dirs.clone();
    dirs.sort_by_key(|d| d.matches('/').count());
    for d in &dirs {
        let p = d.split('/').fold(dest.to_path_buf(), |p, s| p.join(s));
        if let Err(e) = std::fs::create_dir(&p) {
            if e.kind() != std::io::ErrorKind::AlreadyExists {
                return Err(VxError::fs(format!(
                    "Could not copy {}: {e}",
                    d.chars().take(80).collect::<String>()
                )));
            }
        }
    }
    for rel in plan.files.keys() {
        check()?;
        let short: String = rel.chars().take(80).collect();
        let join = |base: &Path| rel.split('/').fold(base.to_path_buf(), |p, s| p.join(s));
        let (a, b) = (join(src), join(dest));
        if std::fs::symlink_metadata(&a).is_ok_and(|m| m.file_type().is_symlink()) {
            return Err(link_error(format!(
                "{short} turned into a link during the copy"
            )));
        }
        let io = |e: std::io::Error| VxError::fs(format!("Could not copy {short}: {e}"));
        let mut fin = std::fs::File::open(&a).map_err(io)?;
        let mut fout = std::fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&b)
            .map_err(io)?;
        let mut buf = vec![0u8; CHUNK];
        loop {
            let n = fin.read(&mut buf).map_err(io)?;
            if n == 0 {
                break;
            }
            fout.write_all(&buf[..n]).map_err(io)?;
            if let Some(m) = meter {
                m.add(n as u64);
            }
            check()?;
        }
        if let Ok(md) = fin.metadata() {
            let _ = fout.set_modified(md.modified().unwrap_or(std::time::SystemTime::now()));
            let _ = std::fs::set_permissions(&b, md.permissions());
        }
    }
    Ok(())
}

fn existing(path: &Path) -> PathBuf {
    let mut p = path.to_path_buf();
    while !p.exists() {
        match p.parent() {
            Some(q) if q != p => p = q.to_path_buf(),
            _ => break,
        }
    }
    p
}

/// True when a rename between the two folders is atomic (same device).
pub fn same_volume(a: &Path, b: &Path) -> bool {
    #[cfg(unix)]
    {
        use std::os::unix::fs::MetadataExt;
        match (
            std::fs::metadata(existing(a)),
            std::fs::metadata(existing(b)),
        ) {
            (Ok(x), Ok(y)) => x.dev() == y.dev(),
            _ => false,
        }
    }
    #[cfg(not(unix))]
    {
        let root = |p: &Path| {
            std::fs::canonicalize(existing(p))
                .ok()
                .and_then(|c| c.components().next().map(|c| c.as_os_str().to_owned()))
        };
        matches!((root(a), root(b)), (Some(x), Some(y)) if x == y)
    }
}

pub fn free_space(path: &Path) -> u64 {
    let p = existing(path);
    if !p.exists() {
        0
    } else {
        crate::free_bytes(&p)
    }
}

pub fn human(mut n: f64) -> String {
    for unit in ["B", "KB", "MB", "GB"] {
        if n < 1024.0 || unit == "GB" {
            return if unit == "B" {
                format!("{n:.0} {unit}")
            } else {
                format!("{n:.1} {unit}")
            };
        }
        n /= 1024.0;
    }
    format!("{n:.1} GB")
}

/// The tasks panel splits this at the part ending in /s: step on the left, speed and ETA on the right.
pub fn rate_message(label: &str, done: u64, total: u64, speed: f64) -> String {
    let mut msg = format!("{label}: {} of {}", human(done as f64), human(total as f64));
    if speed > 0.0 {
        msg += &format!(
            " · {}/s · {}s left",
            human(speed),
            (total.saturating_sub(done) as f64 / speed) as i64 + 1
        );
    }
    msg
}
