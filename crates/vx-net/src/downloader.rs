//! Parallel, resumable, hash-verified downloads with one combined progress report (services/downloader.py).
//!
//! `run` blocks the calling (task) thread while the network runtime does the work, and is serialized, so two
//! launches sharing libraries never write the same partial file at once. With a staging folder, partial files live only
//! there (named by a hash of the destination, the same name Python uses, so either build resumes the other's file).

use crate::hosts::{trusted_url, MAX_REDIRECTS};
use crate::net::{block_on, client, describe};
use crate::queue::{DownloadQueue, Tracked};
use futures_util::StreamExt;
use sha1::Digest as _;
use sha2::Digest as _;
use std::collections::{HashMap, HashSet, VecDeque};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, MutexGuard, TryLockError};
use std::time::{Duration, Instant};
use vx_core::tasks::Task;
use vx_core::{VxError, VxResult};

pub const RETRIES: u32 = 4;
pub const BACKOFF: Duration = Duration::from_millis(500);
pub const MAX_RETRY_AFTER: f64 = 30.0;
pub const PERMANENT: &[u16] = &[400, 401, 403, 404, 410];
pub const SAVE_EVERY: Duration = Duration::from_secs(1);
pub const STAGING_KEEP: f64 = 7.0 * 86400.0;

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Item {
    pub url: String,
    pub dest: PathBuf,
    pub size: Option<u64>,
    pub sha1: Option<String>,
    pub sha256: Option<String>,
    /// the strongest hash given is the one checked
    pub sha512: Option<String>,
    /// weakest hash, checked only when no sha1 or stronger one is given (CurseForge lists md5 for some files)
    pub md5: Option<String>,
    /// backup links for the same file, tried in order after `url` (on a server error, a timeout, or a bad checksum)
    pub mirrors: Vec<String>,
}

impl Item {
    pub fn new(url: impl Into<String>, dest: impl Into<PathBuf>) -> Self {
        Self {
            url: url.into(),
            dest: dest.into(),
            ..Default::default()
        }
    }

    pub fn with_mirrors<S: Into<String>>(mut self, mirrors: impl IntoIterator<Item = S>) -> Self {
        self.mirrors = mirrors.into_iter().map(Into::into).collect();
        self
    }

    fn expected(&self) -> Option<String> {
        self.sha512
            .clone()
            .or(self.sha256.clone())
            .or(self.sha1.clone())
            .or(self.md5.clone())
            .map(|h| h.to_lowercase())
    }

    fn tracked(&self) -> Tracked {
        let (algo, digest) = if let Some(d) = &self.sha512 {
            (Some("sha512"), Some(d.to_lowercase()))
        } else if let Some(d) = &self.sha256 {
            (Some("sha256"), Some(d.to_lowercase()))
        } else if let Some(d) = &self.sha1 {
            (Some("sha1"), Some(d.to_lowercase()))
        } else if let Some(d) = &self.md5 {
            (Some("md5"), Some(d.to_lowercase()))
        } else {
            (None, None)
        };
        Tracked {
            url: self.url.clone(),
            dest: self.dest.clone(),
            size: self.size,
            algo,
            digest,
            mirrors: self.mirrors.clone(),
        }
    }
}

/// Every link to try, in order: the item's own URL, then each mirror that passes the trusted-site check.
/// An untrusted mirror is dropped (logged once); the item's own URL must pass, or the download is refused.
fn candidates(item: &Item) -> VxResult<Vec<String>> {
    let mut urls = vec![trusted_url(&item.url)?];
    let mut dropped = 0usize;
    for m in &item.mirrors {
        match trusted_url(m) {
            Ok(u) if !urls.contains(&u) => urls.push(u),
            Ok(_) => {}
            Err(_) => dropped += 1,
        }
    }
    if dropped > 0 {
        tracing::warn!(
            "Skipped {dropped} backup link(s) that are not on the list of trusted sites"
        );
    }
    Ok(urls)
}

/// Just the host of a URL, for the log ("served from ...").
fn host_name(url: &str) -> String {
    url::Url::parse(url)
        .ok()
        .and_then(|u| u.host_str().map(str::to_string))
        .unwrap_or_else(|| "an unknown site".into())
}

/// The link to try after a failure: the next one, wrapping around. A switch to another host drops the partial file,
/// because ranges and etags belong to the host that sent them.
/// The next link that has not refused the file (a 404 or 403 kills only its own link), wrapping; None when all have.
fn next_live(dead: &[bool], idx: usize) -> Option<usize> {
    (1..=dead.len())
        .map(|step| (idx + step) % dead.len())
        .find(|&i| !dead[i])
}

fn next_url(urls: &[String], dead: &[bool], idx: usize, part: &Path, name: &str) -> usize {
    let next = next_live(dead, idx).unwrap_or(idx);
    if next != idx {
        let _ = std::fs::remove_file(part);
        tracing::info!("Trying {name} from {}", host_name(&urls[next]));
    }
    next
}

pub enum Hasher {
    S1(sha1::Sha1),
    S256(sha2::Sha256),
    S512(sha2::Sha512),
    Md5(md5::Md5),
}

impl Hasher {
    pub fn update(&mut self, b: &[u8]) {
        match self {
            Hasher::S1(h) => h.update(b),
            Hasher::S256(h) => h.update(b),
            Hasher::S512(h) => h.update(b),
            Hasher::Md5(h) => h.update(b),
        }
    }
    pub fn hex(self) -> String {
        match self {
            Hasher::S1(h) => hex::encode(h.finalize()),
            Hasher::S256(h) => hex::encode(h.finalize()),
            Hasher::S512(h) => hex::encode(h.finalize()),
            Hasher::Md5(h) => hex::encode(h.finalize()),
        }
    }
}

pub fn new_hash(item: &Item) -> Option<Hasher> {
    if item.sha512.is_some() {
        Some(Hasher::S512(sha2::Sha512::new()))
    } else if item.sha256.is_some() {
        Some(Hasher::S256(sha2::Sha256::new()))
    } else if item.sha1.is_some() {
        Some(Hasher::S1(sha1::Sha1::new()))
    } else {
        item.md5.as_ref().map(|_| Hasher::Md5(md5::Md5::new()))
    }
}

fn hash_ok(item: &Item, digest: Option<Hasher>) -> bool {
    match digest {
        None => true,
        Some(d) => d.hex() == item.expected().unwrap_or_default(),
    }
}

fn hash_file(path: &Path, digest: &mut Hasher) -> std::io::Result<()> {
    let mut f = std::fs::File::open(path)?;
    let mut buf = vec![0u8; 1024 * 1024];
    loop {
        let n = f.read(&mut buf)?;
        if n == 0 {
            return Ok(());
        }
        digest.update(&buf[..n]);
    }
}

/// Size is enough for a routine launch; a full hash runs when asked or the size is unknown.
pub fn is_valid(item: &Item, thorough: bool) -> bool {
    let Ok(meta) = std::fs::metadata(&item.dest) else {
        return false;
    };
    let size = meta.len();
    if item.size.is_some_and(|s| s != size) {
        return false;
    }
    if item.size.is_some() && !thorough {
        return true;
    }
    let Some(mut digest) = new_hash(item) else {
        return true;
    };
    if hash_file(&item.dest, &mut digest).is_err() {
        return false;
    }
    hash_ok(item, Some(digest))
}

/// Python's `human_size`.
pub fn human_size(mut n: f64) -> String {
    for unit in ["B", "KB", "MB"] {
        if n < 1024.0 {
            return if unit == "B" {
                format!("{n:.0} {unit}")
            } else {
                format!("{n:.1} {unit}")
            };
        }
        n /= 1024.0;
    }
    format!("{n:.2} GB")
}

/// Maps bytes (or files when sizes are unknown) to a task's progress span, with speed and ETA.
pub struct Progress {
    label: String,
    span: (f64, f64),
    count: usize,
    pub finished: usize,
    total: u64,
    exact: bool,
    bytes: i64,
    samples: VecDeque<(Instant, i64)>,
}

const WINDOW: f64 = 4.0;

impl Progress {
    pub fn new(items: &[Item], label: &str, span: (f64, f64)) -> Self {
        Self {
            label: label.into(),
            span,
            count: items.len(),
            finished: 0,
            total: items.iter().map(|i| i.size.unwrap_or(0)).sum(),
            exact: items.iter().all(|i| i.size.is_some_and(|s| s > 0)),
            bytes: 0,
            samples: VecDeque::new(),
        }
    }

    pub fn add(&mut self, n: i64) {
        self.bytes += n;
    }

    fn speed(&mut self) -> f64 {
        let now = Instant::now();
        self.samples.push_back((now, self.bytes));
        while self.samples.len() > 2 && now.duration_since(self.samples[0].0).as_secs_f64() > WINDOW
        {
            self.samples.pop_front();
        }
        let (t0, b0) = self.samples[0];
        let dt = now.duration_since(t0).as_secs_f64();
        if dt > 0.0 {
            ((self.bytes - b0) as f64 / dt).max(0.0)
        } else {
            0.0
        }
    }

    pub fn report(&mut self, task: Option<&Task>) {
        let Some(task) = task else { return };
        let frac = if self.exact && self.total > 0 {
            self.bytes as f64 / self.total as f64
        } else {
            self.finished as f64 / self.count.max(1) as f64
        }
        .min(1.0);
        let speed = self.speed();
        let mut msg = format!("{}: {}/{} files", self.label, self.finished, self.count);
        if speed > 0.0 {
            msg += &format!(" · {}/s", human_size(speed));
            if self.exact {
                let left = ((self.total as i64 - self.bytes).max(0) as f64 / speed) as i64 + 1;
                msg += &format!(" · {left}s left");
            }
        }
        let (lo, hi) = self.span;
        task.merge_public(serde_json::json!({"download":true,"icon":"download","percent":(frac * 100.0).round() as u32,
            "bytes_done":self.bytes.max(0),"bytes_total":self.total,"files_done":self.finished,"files_total":self.count}));
        task.update(Some(lo + (hi - lo) * frac), Some(&msg), None);
    }
}

enum Fail {
    Retry(String, Option<f64>),
    Http(reqwest::Error),
    Vx(VxError),
    Io(std::io::Error),
}

impl From<std::io::Error> for Fail {
    fn from(e: std::io::Error) -> Self {
        Fail::Io(e)
    }
}

pub type Parallel = Arc<dyn Fn() -> usize + Send + Sync>;

/// One file that could not be downloaded: its name, its link and why it failed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FailedFile {
    pub name: String,
    pub url: String,
    pub reason: String,
}

/// What a batch did: how many files were fetched, and which ones failed.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct BatchReport {
    pub downloaded: usize,
    pub failed: Vec<FailedFile>,
}

/// Internal: the report, with each failure's own error (a plain `run` returns the first one).
struct Outcome {
    downloaded: usize,
    failed: Vec<(FailedFile, VxError)>,
}

/// Names a failed file for the report. The reason is the error text without the "Could not download X:" lead-in.
fn failed_file(item: &Item, e: &VxError) -> FailedFile {
    let name = item
        .dest
        .file_name()
        .unwrap_or_default()
        .to_string_lossy()
        .into_owned();
    let reason = e
        .message
        .strip_prefix(&format!("Could not download {name}: "))
        .unwrap_or(&e.message)
        .to_string();
    FailedFile {
        name,
        url: item.url.clone(),
        reason,
    }
}

/// What `run` returns: Ok with the count, or the first failure's error with the batch details added.
fn into_result(o: Outcome) -> VxResult<usize> {
    let Some((_, first)) = o.failed.first() else {
        return Ok(o.downloaded);
    };
    let count = o.failed.len();
    let mut err = if count == 1 {
        first.clone()
    } else {
        let rest = if o.downloaded > 0 {
            " The rest finished."
        } else {
            ""
        };
        VxError::new(
            first.code,
            format!("{count} files could not be downloaded.{rest}"),
        )
    };
    let list: Vec<serde_json::Value> = o
        .failed
        .iter()
        .take(20)
        .map(|(f, _)| serde_json::json!({"name": f.name, "reason": f.reason}))
        .collect();
    err.details.insert("failed".into(), serde_json::json!(list));
    err.details
        .insert("failed_count".into(), serde_json::json!(count));
    err.details
        .insert("downloaded".into(), serde_json::json!(o.downloaded));
    Err(err)
}

/// Releases a batch's claims when the batch ends, however it ends.
struct Claim<'a> {
    dl: &'a Downloader,
    dests: Vec<PathBuf>,
}

impl Drop for Claim<'_> {
    fn drop(&mut self) {
        let mut held = self.dl.claims.lock().unwrap_or_else(|e| e.into_inner());
        for d in &self.dests {
            held.remove(d);
        }
    }
}

pub struct Downloader {
    parallel: Parallel,
    /// held by one background batch at a time (urgent batches skip it)
    busy: Mutex<()>,
    /// destinations a running batch is fetching, so two batches never write one file at once
    claims: Mutex<HashSet<PathBuf>>,
    pub queue: Option<Arc<DownloadQueue>>,
    pub staging: Option<PathBuf>,
    /// first retry pause, doubled each time (tests shorten it)
    pub backoff: Duration,
    /// how often a file's progress is written to the queue
    pub save_every: Duration,
}

pub struct RunOpts<'a> {
    pub label: &'a str,
    pub span: (f64, f64),
    pub thorough: bool,
    pub owner: &'a str,
}

impl Default for RunOpts<'_> {
    fn default() -> Self {
        Self {
            label: "Downloading",
            span: (0.0, 1.0),
            thorough: false,
            owner: "",
        }
    }
}

struct Shared<'a> {
    dl: &'a Downloader,
    progress: Mutex<Progress>,
    client: reqwest::Client,
}

impl Downloader {
    pub fn new(
        parallel: Parallel,
        queue: Option<Arc<DownloadQueue>>,
        staging: Option<PathBuf>,
    ) -> Self {
        Self {
            parallel,
            busy: Mutex::new(()),
            claims: Mutex::new(HashSet::new()),
            queue,
            staging,
            backoff: BACKOFF,
            save_every: SAVE_EVERY,
        }
    }

    /// Room kept free after the downloads, so the disk never fills to the brim.
    pub const DISK_MARGIN: u64 = 256 * 1024 * 1024;

    /// `(required, free)` when `free` bytes can't take `pending` (size, bytes its partial file holds) pairs:
    /// `required` is the bytes still to write plus [`Self::DISK_MARGIN`]. Unknown sizes count as 0.
    pub fn disk_shortfall(free: u64, pending: &[(Option<u64>, u64)]) -> Option<(u64, u64)> {
        let need = pending.iter().fold(0u64, |sum, (size, have)| {
            sum.saturating_add(size.unwrap_or(0).saturating_sub(*have))
        });
        let required = need.saturating_add(Self::DISK_MARGIN);
        (free < required).then_some((required, free))
    }

    /// Refuse before any byte is requested when the disk holding the partial files can't take them.
    /// Items on the same disk share its free space; a disk whose free space can't be read is skipped.
    fn preflight(&self, pending: &[Item]) -> VxResult<()> {
        // one row per disk: (free, total) as read now, the folder checked, and each item's (size, bytes held)
        type Disk = ((u64, u64), PathBuf, Vec<(Option<u64>, u64)>);
        let mut disks: Vec<Disk> = Vec::new();
        for item in pending {
            let part = self.part_path(item);
            let dir = part
                .parent()
                .filter(|p| !p.as_os_str().is_empty())
                .unwrap_or(Path::new("."));
            let Some(usage) = vx_core::fsutil::disk_usage(dir) else {
                continue;
            };
            let held = std::fs::metadata(&part).map(|m| m.len()).unwrap_or(0);
            match disks.iter_mut().find(|d| d.0 == usage) {
                Some(disk) => disk.2.push((item.size, held)),
                None => disks.push((usage, dir.to_path_buf(), vec![(item.size, held)])),
            }
        }
        for ((free, _), dir, sizes) in &disks {
            if let Some((required, free)) = Self::disk_shortfall(*free, sizes) {
                return Err(VxError::fs(format!(
                    "Not enough disk space. This download needs {} but only {} is free.",
                    human_size(required as f64),
                    human_size(free as f64)
                ))
                .with_details(serde_json::json!({
                    "needs": "disk",
                    "required": required,
                    "free": free,
                    "path": dir.display().to_string(),
                })));
            }
        }
        Ok(())
    }

    pub fn part_path(&self, item: &Item) -> PathBuf {
        match &self.staging {
            None => vx_core::fsutil::with_suffix(&item.dest, ".part"),
            Some(dir) => {
                let resolved = vx_core::security::resolve(&item.dest);
                let key = hex::encode(sha1::Sha1::digest(resolved.to_string_lossy().as_bytes()));
                dir.join(format!("{}.part", &key[..32]))
            }
        }
    }

    /// Delete partial files nobody has touched for a week.
    pub fn sweep_staging(&self) -> usize {
        let Some(dir) = &self.staging else { return 0 };
        let Ok(entries) = std::fs::read_dir(dir) else {
            return 0;
        };
        let now = std::time::SystemTime::now();
        let mut gone = 0;
        for e in entries.flatten() {
            let p = e.path();
            if p.extension().is_none_or(|x| x != "part") {
                continue;
            }
            let old = e
                .metadata()
                .and_then(|m| m.modified())
                .ok()
                .and_then(|m| now.duration_since(m).ok())
                .is_some_and(|d| d.as_secs_f64() > STAGING_KEEP);
            if old && std::fs::remove_file(&p).is_ok() {
                gone += 1;
            }
        }
        gone
    }

    /// Fetch whatever is missing. Returns how many files were downloaded. When some files fail, the rest still finish
    /// and this returns the first failure's error, with `failed` (up to 20 names and reasons) and `failed_count` in its
    /// details.
    pub fn run(&self, items: &[Item], task: Option<&Task>, opts: RunOpts) -> VxResult<usize> {
        into_result(self.run_batch(items, task, opts, false)?)
    }

    /// Like [`Self::run`], for a launch: it does not wait behind a background batch. The two may run together, but
    /// never fetch the same file at once.
    pub fn run_urgent(
        &self,
        items: &[Item],
        task: Option<&Task>,
        opts: RunOpts,
    ) -> VxResult<usize> {
        into_result(self.run_batch(items, task, opts, true)?)
    }

    /// Like [`Self::run`], but failed files come back in the report instead of as an error.
    pub fn run_report(
        &self,
        items: &[Item],
        task: Option<&Task>,
        opts: RunOpts,
    ) -> VxResult<BatchReport> {
        let o = self.run_batch(items, task, opts, false)?;
        Ok(BatchReport {
            downloaded: o.downloaded,
            failed: o.failed.into_iter().map(|(f, _)| f).collect(),
        })
    }

    fn run_batch(
        &self,
        items: &[Item],
        task: Option<&Task>,
        opts: RunOpts,
        urgent: bool,
    ) -> VxResult<Outcome> {
        if let Some(task) = task {
            task.merge_public(serde_json::json!({"download":true,"icon":"download","percent":0,"bytes_done":0,"bytes_total":items.iter().map(|i|i.size.unwrap_or(0)).sum::<u64>()}));
        }
        // a background batch takes its turn; an urgent one runs beside it, and per-file claims keep the files apart
        let _turn = if urgent {
            None
        } else {
            Some(self.take_turn(task)?)
        };
        let mut order: Vec<PathBuf> = Vec::new();
        let mut last: HashMap<PathBuf, &Item> = HashMap::new();
        for i in items {
            if last.insert(i.dest.clone(), i).is_none() {
                order.push(i.dest.clone());
            }
        }
        let mut pending = Vec::new();
        let mut refused = Vec::new();
        for (n, dest) in order.iter().enumerate() {
            if n % 256 == 0 {
                if let Some(t) = task {
                    t.check_cancelled()?;
                }
            }
            let item = last[dest];
            if !is_valid(item, opts.thorough) {
                match trusted_url(&item.url) {
                    Ok(url) => pending.push(Item {
                        url,
                        ..item.clone()
                    }),
                    // refused before a byte is requested; this file fails and the rest of the batch goes on
                    Err(e) => refused.push((failed_file(item, &e), e)),
                }
            }
        }
        if pending.is_empty() {
            return Ok(Outcome {
                downloaded: 0,
                failed: refused,
            });
        }
        let (_claim, waited) = self.claim(&pending, task)?;
        if waited {
            // another batch may have finished some of these while this one waited
            pending.retain(|i| !is_valid(i, opts.thorough));
            if pending.is_empty() {
                return Ok(Outcome {
                    downloaded: 0,
                    failed: refused,
                });
            }
        }
        self.preflight(&pending)?;
        let owner = if !opts.owner.is_empty() {
            opts.owner.to_string()
        } else {
            task.map(|t| t.name.clone())
                .filter(|n| !n.is_empty())
                .unwrap_or(opts.label.to_string())
        };
        let group = self.queue.as_ref().map(|q| {
            q.track(
                &pending.iter().map(Item::tracked).collect::<Vec<_>>(),
                &owner,
                None,
            )
        });
        let result = block_on(self.run_all(
            &pending,
            Progress::new(&pending, opts.label, opts.span),
            task,
        ));
        let failures = match result {
            Ok(failures) => failures,
            Err(e) => {
                if let (Some(q), Some(g)) = (&self.queue, &group) {
                    if e.code == "cancelled" {
                        let paused = task.is_some_and(|t| t.cancel_mode() == "pause");
                        q.settle_group(g, if paused { "paused" } else { "gone" });
                        if !paused {
                            for item in &pending {
                                let _ = std::fs::remove_file(self.part_path(item));
                            }
                        }
                    } else {
                        q.settle_group(g, "interrupted");
                    }
                }
                return Err(e);
            }
        };
        let mut failed = refused;
        let downloaded = pending.len() - failures.len();
        failed.extend(failures);
        Ok(Outcome { downloaded, failed })
    }

    /// Wait for the background lane. A panicked download must not wedge every later one; the guard holds no data.
    fn take_turn(&self, task: Option<&Task>) -> VxResult<MutexGuard<'_, ()>> {
        loop {
            match self.busy.try_lock() {
                Ok(g) => return Ok(g),
                Err(TryLockError::Poisoned(e)) => return Ok(e.into_inner()),
                Err(TryLockError::WouldBlock) => {}
            }
            if let Some(t) = task {
                t.update(None, Some("Waiting for another download to finish"), None);
                t.check_cancelled()?;
            }
            std::thread::sleep(Duration::from_millis(200));
        }
    }

    /// Claim these files for one batch. All or nothing: a batch never waits while holding part of its claim, so two
    /// batches cannot deadlock. The bool says whether it had to wait.
    fn claim(&self, pending: &[Item], task: Option<&Task>) -> VxResult<(Claim<'_>, bool)> {
        let dests: Vec<PathBuf> = pending.iter().map(|i| i.dest.clone()).collect();
        let mut waited = false;
        loop {
            {
                let mut held = self.claims.lock().unwrap_or_else(|e| e.into_inner());
                if !dests.iter().any(|d| held.contains(d)) {
                    held.extend(dests.iter().cloned());
                    return Ok((Claim { dl: self, dests }, waited));
                }
            }
            if let Some(t) = task {
                t.update(None, Some("Waiting for another download to finish"), None);
                t.check_cancelled()?;
            }
            waited = true;
            std::thread::sleep(Duration::from_millis(200));
        }
    }

    /// Fetch every item. A file that fails is collected and the rest keep going; cancelling still stops at once.
    async fn run_all(
        &self,
        items: &[Item],
        progress: Progress,
        task: Option<&Task>,
    ) -> VxResult<Vec<(FailedFile, VxError)>> {
        let workers = (self.parallel)().max(1);
        let shared = Shared {
            dl: self,
            progress: Mutex::new(progress),
            client: client(workers),
        };
        let mut jobs = futures_util::stream::iter(items.iter().map(|i| {
            let s = &shared;
            async move {
                match s.dl.fetch(s, i).await {
                    Ok(()) => {
                        s.progress
                            .lock()
                            .unwrap_or_else(|e| e.into_inner())
                            .finished += 1;
                        Ok(())
                    }
                    Err(e) => Err((i, e)),
                }
            }
        }))
        .buffer_unordered(workers);
        let mut failed = Vec::new();
        let mut tick = tokio::time::interval(Duration::from_millis(100));
        loop {
            tokio::select! {
                next = jobs.next() => match next {
                    Some(Ok(())) => {}
                    Some(Err((item, e))) => {
                        if e.code == "cancelled" {
                            return Err(e);
                        }
                        let file = failed_file(item, &e);
                        if let Some(q) = &self.queue {
                            q.fail(&item.dest, &file.reason);
                        }
                        failed.push((file, e));
                    }
                    None => break,
                },
                _ = tick.tick() => {
                    if let Some(t) = task {
                        t.check_cancelled()?;
                    }
                    shared.progress.lock().unwrap_or_else(|e| e.into_inner()).report(task);
                }
            }
        }
        shared
            .progress
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .report(task);
        Ok(failed)
    }

    async fn fetch(&self, s: &Shared<'_>, item: &Item) -> VxResult<()> {
        let name = item
            .dest
            .file_name()
            .unwrap_or_default()
            .to_string_lossy()
            .into_owned();
        let part = self.part_path(item);
        let fs_err = |e: std::io::Error| {
            VxError::fs(format!(
                "Could not write {name}: {}",
                vx_core::fsutil::os_error(&e, &item.dest)
            ))
        };
        for dir in [item.dest.parent(), part.parent()].into_iter().flatten() {
            std::fs::create_dir_all(dir).map_err(fs_err)?;
        }
        let urls = candidates(item)?;
        let mut dead = vec![false; urls.len()];
        let mut idx = 0usize;
        let mut reason = String::from("unknown error");
        let mut attempt = 0u32;
        while attempt < RETRIES {
            let mut credited = 0i64;
            let delay = match self
                .attempt(s, item, &urls[idx], &part, &mut credited)
                .await
            {
                Ok(()) => {
                    vx_core::fsutil::replace_file(&part, &item.dest).map_err(fs_err)?;
                    if let Some(q) = &self.queue {
                        q.finish(&item.dest);
                    }
                    tracing::info!("Downloaded {name} from {}", host_name(&urls[idx]));
                    return Ok(());
                }
                Err(Fail::Retry(why, delay)) => {
                    reason = why;
                    s.progress
                        .lock()
                        .unwrap_or_else(|e| e.into_inner())
                        .add(-credited);
                    tracing::info!("Retrying {name} ({reason})");
                    idx = next_url(&urls, &dead, idx, &part, &name);
                    delay
                        .map(Duration::from_secs_f64)
                        .unwrap_or(self.backoff * 2u32.pow(attempt))
                }
                Err(Fail::Http(e)) => {
                    reason = describe(&e);
                    s.progress
                        .lock()
                        .unwrap_or_else(|e| e.into_inner())
                        .add(-credited);
                    idx = next_url(&urls, &dead, idx, &part, &name);
                    self.backoff * 2u32.pow(attempt)
                }
                Err(Fail::Vx(e)) => {
                    // a permanent refusal (404, 403, ...) from this link: only this link is dead, a live backup may still have the file
                    dead[idx] = true;
                    if next_live(&dead, idx).is_some() {
                        reason = e.message.clone();
                        idx = next_url(&urls, &dead, idx, &part, &name);
                        continue; // not a retry: no pause, no retry used up
                    }
                    if let Some(q) = &self.queue {
                        q.fail(&item.dest, &e.message);
                    }
                    return Err(e);
                }
                Err(Fail::Io(e)) => return Err(fs_err(e)),
            };
            attempt += 1;
            if attempt < RETRIES {
                tokio::time::sleep(delay).await;
            }
        }
        if let Some(q) = &self.queue {
            q.fail(&item.dest, &reason);
        }
        Err(
            VxError::network(format!("Could not download {name}: {reason}"))
                .with_details(serde_json::json!({"url": item.url})),
        )
    }

    async fn attempt(
        &self,
        s: &Shared<'_>,
        item: &Item,
        url: &str,
        part: &Path,
        credited: &mut i64,
    ) -> Result<(), Fail> {
        let credit = |credited: &mut i64, n: i64| {
            *credited += n;
            s.progress.lock().unwrap_or_else(|e| e.into_inner()).add(n);
        };
        let mut have = std::fs::metadata(part).map(|m| m.len()).unwrap_or(0);
        if item.size.is_some_and(|sz| have > sz) {
            std::fs::remove_file(part)?;
            have = 0;
        }
        let mut digest = new_hash(item);
        if have > 0 {
            if let Some(d) = digest.as_mut() {
                hash_file(part, d)?;
            }
        }
        if have > 0 && Some(have) == item.size {
            credit(credited, have as i64);
            return verify(item, part, have, digest);
        }
        let mut headers = reqwest::header::HeaderMap::new();
        if have > 0 {
            headers.insert("Range", format!("bytes={have}-").parse().unwrap());
            if let Some(tag) = self.queue.as_ref().and_then(|q| q.etag(&item.dest)) {
                if let Ok(v) = tag.parse() {
                    headers.insert("If-Range", v); // the file changed on the server: answer 200 and start over
                }
            }
        }
        let mut res = stream(&s.client, url, headers).await?;
        let status = res.status().as_u16();
        if status == 416 {
            let _ = std::fs::remove_file(part);
            return Err(Fail::Retry(
                "server rejected the resume point".into(),
                Some(0.0),
            ));
        }
        if PERMANENT.contains(&status) {
            let name = item.dest.file_name().unwrap_or_default().to_string_lossy();
            return Err(Fail::Vx(
                VxError::network(format!(
                    "Could not download {name}: server replied {status}"
                ))
                .with_details(serde_json::json!({"url": url})),
            ));
        }
        if status == 429 || status >= 500 {
            return Err(Fail::Retry(
                format!("server replied {status}"),
                retry_after(&res),
            ));
        }
        if status != 200 && status != 206 {
            return Err(Fail::Retry(format!("server replied {status}"), None));
        }
        let range = res
            .headers()
            .get("content-range")
            .and_then(|v| v.to_str().ok())
            .unwrap_or("");
        let resumed = status == 206 && range.starts_with(&format!("bytes {have}-"));
        if have > 0 && !resumed {
            have = 0;
            digest = new_hash(item);
        }
        credit(credited, have as i64);
        let tag = res
            .headers()
            .get("etag")
            .and_then(|v| v.to_str().ok())
            .filter(|t| !t.starts_with("W/") && t.len() < 200)
            .map(String::from);
        let mut f = std::fs::OpenOptions::new()
            .create(true)
            .write(true)
            .append(have > 0)
            .truncate(have == 0)
            .open(part)?;
        let mut saved_at: Option<Instant> = None;
        loop {
            let chunk = match res.chunk().await {
                Ok(Some(c)) => c,
                Ok(None) => break,
                Err(e) => {
                    f.flush()?;
                    return Err(Fail::Http(e));
                }
            };
            f.write_all(&chunk)?;
            if let Some(d) = digest.as_mut() {
                d.update(&chunk);
            }
            have += chunk.len() as u64;
            credit(credited, chunk.len() as i64);
            if let Some(q) = &self.queue {
                if saved_at.is_none_or(|t| t.elapsed() >= self.save_every) {
                    saved_at = Some(Instant::now());
                    f.flush()?;
                    q.progress(&item.dest, have, tag.as_deref(), "active");
                }
            }
        }
        f.flush()?;
        drop(f);
        verify(item, part, have, digest)
    }
}

/// GET, following redirects by hand: each hop must be HTTPS and on the trusted list, or the download stops.
async fn stream(
    c: &reqwest::Client,
    start: &str,
    headers: reqwest::header::HeaderMap,
) -> Result<reqwest::Response, Fail> {
    let mut url = start.to_string();
    for _ in 0..=MAX_REDIRECTS {
        let u = trusted_url(&url).map_err(Fail::Vx)?;
        let res = c
            .get(&u)
            .headers(headers.clone())
            .send()
            .await
            .map_err(Fail::Http)?;
        let redirect = matches!(res.status().as_u16(), 301 | 302 | 303 | 307 | 308)
            && res.headers().contains_key("location");
        if !redirect {
            return Ok(res);
        }
        let loc = res
            .headers()
            .get("location")
            .and_then(|v| v.to_str().ok())
            .unwrap_or("")
            .to_string();
        url = url::Url::parse(&u)
            .and_then(|b| b.join(&loc))
            .map(|x| x.to_string())
            .unwrap_or(loc);
    }
    Err(Fail::Retry("too many redirects".into(), None))
}

fn verify(item: &Item, part: &Path, size: u64, digest: Option<Hasher>) -> Result<(), Fail> {
    if item.size.is_some_and(|s| size < s) {
        return Err(Fail::Retry("connection closed early".into(), None)); // keep the partial file and resume
    }
    if item.size.is_some_and(|s| size != s) || !hash_ok(item, digest) {
        let _ = std::fs::remove_file(part);
        return Err(Fail::Retry("checksum mismatch".into(), None));
    }
    Ok(())
}

fn retry_after(res: &reqwest::Response) -> Option<f64> {
    parse_retry_after(res.headers().get("retry-after")?.to_str().ok()?)
}

fn parse_retry_after(v: &str) -> Option<f64> {
    v.trim()
        .parse::<f64>()
        .ok()
        .filter(|v| v.is_finite())
        .map(|v| v.clamp(0.0, MAX_RETRY_AFTER))
}

#[cfg(test)]
mod retry_after_tests {
    use super::*;

    #[test]
    fn bad_retry_after_cannot_panic_or_exceed_the_cap() {
        assert_eq!(parse_retry_after("-1"), Some(0.0));
        assert_eq!(parse_retry_after("NaN"), None);
        assert_eq!(parse_retry_after("inf"), None);
        assert_eq!(parse_retry_after("1e30"), Some(MAX_RETRY_AFTER));
        assert_eq!(parse_retry_after(" 2 "), Some(2.0));
    }
}

#[cfg(test)]
mod disk_preflight_tests {
    use super::*;

    const M: u64 = Downloader::DISK_MARGIN;

    #[test]
    fn shortfall_counts_margin_and_pending_bytes() {
        // plenty of room
        assert_eq!(Downloader::disk_shortfall(10 * M, &[(Some(M), 0)]), None);
        // exactly enough: need + margin == free passes, one byte less fails
        let required = 3 * M;
        assert_eq!(
            Downloader::disk_shortfall(required, &[(Some(2 * M), 0)]),
            None
        );
        assert_eq!(
            Downloader::disk_shortfall(required - 1, &[(Some(2 * M), 0)]),
            Some((required, required - 1))
        );
    }

    #[test]
    fn partial_bytes_already_on_disk_are_not_needed_again() {
        assert_eq!(Downloader::disk_shortfall(M, &[(Some(100), 100)]), None);
        assert_eq!(Downloader::disk_shortfall(M, &[(Some(100), 500)]), None);
        assert_eq!(
            Downloader::disk_shortfall(M - 1, &[(Some(100), 40)]),
            Some((M + 60, M - 1))
        );
    }

    #[test]
    fn unknown_sizes_count_as_zero() {
        assert_eq!(Downloader::disk_shortfall(M, &[(None, 0), (None, 0)]), None);
        assert_eq!(
            Downloader::disk_shortfall(M - 1, &[(None, 0)]),
            Some((M, M - 1))
        );
    }

    #[test]
    fn huge_sizes_saturate_instead_of_wrapping() {
        let items = [(Some(u64::MAX), 0), (Some(u64::MAX), 0)];
        assert_eq!(Downloader::disk_shortfall(u64::MAX, &items), None);
        assert_eq!(Downloader::disk_shortfall(0, &items), Some((u64::MAX, 0)));
    }

    #[test]
    fn preflight_refuses_a_download_larger_than_any_disk() {
        let dir = tempfile::tempdir().unwrap();
        let dl = Downloader::new(Arc::new(|| 1), None, None);
        // 4 EiB cannot fit on any disk this runs on, so this checks the wiring, not the real free space
        let mut item = Item::new(
            "https://example.invalid/a.jar",
            dir.path().join("sub").join("a.jar"),
        );
        item.size = Some(1 << 62);
        let err = dl.preflight(&[item]).unwrap_err();
        assert_eq!(err.code, "fs");
        assert!(err
            .message
            .starts_with("Not enough disk space. This download needs "));
        assert_eq!(err.details["needs"], "disk");
        assert_eq!(err.details["required"], serde_json::json!((1u64 << 62) + M));
        assert!(err.details["free"].is_u64());
        assert!(err.details["path"].as_str().unwrap().ends_with("sub"));
    }
}

#[cfg(test)]
mod mirror_list_tests {
    use super::*;

    #[test]
    fn primary_comes_first_then_trusted_mirrors_without_repeats() {
        let item = Item::new("https://cdn.modrinth.com/a.jar", "/tmp/a.jar").with_mirrors([
            "https://cdn.modrinth.com/a.jar",
            "http://edge.forgecdn.net/a.jar",
            "https://edge.forgecdn.net/a.jar",
        ]);
        assert_eq!(
            candidates(&item).unwrap(),
            vec![
                "https://cdn.modrinth.com/a.jar".to_string(),
                "https://edge.forgecdn.net/a.jar".to_string(),
            ]
        );
    }

    #[test]
    fn untrusted_mirrors_are_dropped_and_an_untrusted_primary_is_refused() {
        let item = Item::new("https://cdn.modrinth.com/a.jar", "/tmp/a.jar")
            .with_mirrors(["https://evil.example/a.jar"]);
        assert_eq!(candidates(&item).unwrap().len(), 1);
        let bad = Item::new("https://evil.example/a.jar", "/tmp/a.jar");
        assert!(candidates(&bad).is_err());
    }

    #[test]
    fn next_url_wraps_and_only_drops_the_partial_when_the_host_changes() {
        let dir = tempfile::tempdir().unwrap();
        let part = dir.path().join("a.jar.part");
        let urls = vec![
            "https://a.example/x".to_string(),
            "https://b.example/x".to_string(),
        ];
        std::fs::write(&part, b"partial").unwrap();
        assert_eq!(next_url(&urls, &[false, false], 0, &part, "a.jar"), 1);
        assert!(!part.exists());
        std::fs::write(&part, b"partial").unwrap();
        assert_eq!(next_url(&urls[..1], &[false], 0, &part, "a.jar"), 0);
        assert!(part.exists());
    }

    #[test]
    fn a_refused_mirror_is_skipped_and_only_all_refused_stops() {
        let urls: Vec<String> = [
            "https://a.example/x",
            "https://b.example/x",
            "https://c.example/x",
        ]
        .iter()
        .map(|u| u.to_string())
        .collect();
        // primary 5xx -> mirror 1 404: the live primary comes back instead of failing
        assert_eq!(next_live(&[false, true, false], 1), Some(2));
        assert_eq!(next_live(&[true, true, false], 1), Some(2));
        assert_eq!(next_live(&[true, false, true], 1), Some(1));
        assert_eq!(next_live(&[true, true, true], 1), None);
        let part = std::env::temp_dir().join("vx-net-next-live.part");
        assert_eq!(next_url(&urls, &[true, true, false], 1, &part, "a.jar"), 2);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tracked_digest_is_lower_case_like_the_hash_check() {
        let item = Item {
            url: "https://example.com/a.jar".into(),
            dest: "libraries/a.jar".into(),
            sha256: Some("AB".repeat(32)),
            ..Default::default()
        };
        let tracked = item.tracked();
        assert_eq!(tracked.algo, Some("sha256"));
        assert_eq!(tracked.digest.as_deref(), Some("ab".repeat(32).as_str()));
        assert_eq!(item.expected().as_deref(), Some("ab".repeat(32).as_str()));
    }

    #[test]
    fn md5_only_item_is_verified_against_the_file() {
        let dir = tempfile::tempdir().unwrap();
        let dest = dir.path().join("a.jar");
        std::fs::write(&dest, b"hello").unwrap();
        // md5("hello")
        let good = "5d41402abc4b2a76b9719d911017c592";
        let mut item = Item {
            url: "https://example.com/a.jar".into(),
            dest: dest.clone(),
            md5: Some(good.into()),
            ..Default::default()
        };
        assert_eq!(item.tracked().algo, Some("md5"));
        assert!(is_valid(&item, true));
        item.md5 = Some("0".repeat(32));
        assert!(!is_valid(&item, true));
    }
}
