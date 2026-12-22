//! Logging (core/logging_setup.py): rotating `logs/launcher.log` + stderr + an in-memory ring for the UI log viewer.
//! Every line is redacted before any destination sees it. Format: `%(asctime)s %(levelname)s %(name)s: %(message)s`.

use std::collections::VecDeque;
use std::fs::File;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, OnceLock};
use tracing::field::{Field, Visit};
use tracing::{Event, Level, Subscriber};
use tracing_subscriber::layer::{Context, Layer};
use tracing_subscriber::prelude::*;

pub const CAPACITY: usize = 1000;
pub const MAX_BYTES: u64 = 1_000_000;
pub const BACKUP_COUNT: u32 = 3;

#[derive(Clone, Default)]
pub struct RingBuffer(Arc<Mutex<VecDeque<String>>>);

impl RingBuffer {
    pub fn push(&self, line: String) {
        let mut b = self.0.lock().unwrap();
        if b.len() == CAPACITY {
            b.pop_front();
        }
        b.push_back(line);
    }

    /// The newest `limit` lines, oldest first.
    pub fn tail(&self, limit: usize) -> Vec<String> {
        let b = self.0.lock().unwrap();
        b.iter()
            .skip(b.len().saturating_sub(limit))
            .cloned()
            .collect()
    }
}

struct Rotating {
    path: PathBuf,
    file: Option<File>,
    size: u64,
}

impl Rotating {
    fn open(dir: &Path) -> Option<Self> {
        let path = dir.join("launcher.log");
        let file = std::fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(&path)
            .ok()?;
        let size = file.metadata().map(|m| m.len()).unwrap_or(0);
        Some(Self {
            path,
            file: Some(file),
            size,
        })
    }

    fn write(&mut self, line: &str) {
        let bytes = line.len() as u64 + 1;
        if self.size + bytes > MAX_BYTES && self.size > 0 {
            self.file = None;
            for i in (1..BACKUP_COUNT).rev() {
                let _ = std::fs::rename(
                    self.path.with_extension(format!("log.{i}")),
                    self.path.with_extension(format!("log.{}", i + 1)),
                );
            }
            let _ = std::fs::rename(&self.path, self.path.with_extension("log.1"));
            self.file = std::fs::OpenOptions::new()
                .create(true)
                .append(true)
                .open(&self.path)
                .ok();
            self.size = 0;
        }
        if let Some(f) = self.file.as_mut() {
            if writeln!(f, "{line}").is_ok() {
                self.size += bytes;
            }
        }
    }
}

struct Sinks {
    ring: RingBuffer,
    file: Option<Rotating>,
    stderr: bool,
    level: Level,
}

static SINKS: OnceLock<Mutex<Sinks>> = OnceLock::new();

struct Msg(String);
impl Visit for Msg {
    fn record_debug(&mut self, field: &Field, value: &dyn std::fmt::Debug) {
        if field.name() == "message" {
            self.0 = format!("{value:?}");
        } else {
            self.0 += &format!(" {}={value:?}", field.name());
        }
    }
    fn record_str(&mut self, field: &Field, value: &str) {
        if field.name() == "message" {
            self.0 = value.to_string();
        } else {
            self.0 += &format!(" {}={value}", field.name());
        }
    }
}

/// The local UTC offset, read once in `setup_logging`. The `time` crate refuses to read it after the process has
/// started other threads, so reading it per line would silently fall back to UTC.
static LOCAL_OFFSET: OnceLock<Option<time::UtcOffset>> = OnceLock::new();

/// The local UTC offset that `setup_logging` read, or UTC when it could not be read. Other crates use this rather
/// than `time::UtcOffset::current_local_offset`, which fails once the process has more than one thread.
pub fn local_offset() -> time::UtcOffset {
    LOCAL_OFFSET
        .get()
        .copied()
        .flatten()
        .unwrap_or(time::UtcOffset::UTC)
}

fn asctime() -> String {
    let utc = time::OffsetDateTime::now_utc();
    let (now, zone) = match LOCAL_OFFSET.get().copied().flatten() {
        Some(offset) => (utc.to_offset(offset), ""),
        None => (utc, " UTC"),
    };
    format!(
        "{:04}-{:02}-{:02} {:02}:{:02}:{:02},{:03}{zone}",
        now.year(),
        u8::from(now.month()),
        now.day(),
        now.hour(),
        now.minute(),
        now.second(),
        now.millisecond()
    )
}

fn level_name(l: &Level) -> &'static str {
    match *l {
        Level::ERROR => "ERROR",
        Level::WARN => "WARNING",
        Level::INFO => "INFO",
        Level::DEBUG | Level::TRACE => "DEBUG",
    }
}

struct VxLayer;
impl<S: Subscriber> Layer<S> for VxLayer {
    fn on_event(&self, event: &Event<'_>, _ctx: Context<'_, S>) {
        let Some(sinks) = SINKS.get() else { return };
        // A panic elsewhere must not stop all later logging: use the data even if the lock was poisoned.
        let mut s = sinks.lock().unwrap_or_else(|e| e.into_inner());
        if *event.metadata().level() > s.level {
            return;
        }
        let mut msg = Msg(String::new());
        event.record(&mut msg);
        let name = event.metadata().target().replace("::", ".");
        let line = crate::security::redact_text(
            &format!(
                "{} {} {}: {}",
                asctime(),
                level_name(event.metadata().level()),
                name,
                msg.0
            ),
            &[],
        );
        if s.stderr {
            // A closed stderr (broken pipe) must not panic inside the logger.
            let _ = writeln!(std::io::stderr(), "{line}");
        }
        if let Some(f) = s.file.as_mut() {
            f.write(&line);
        }
        s.ring.push(line);
    }
}

/// Idempotent: a second call replaces the destinations. Level from VORTEXMC_LOG (default INFO).
pub fn setup_logging(logs_dir: &Path) -> RingBuffer {
    let level = match std::env::var("VORTEXMC_LOG")
        .unwrap_or_default()
        .to_uppercase()
        .as_str()
    {
        "DEBUG" => Level::DEBUG,
        "WARNING" | "WARN" => Level::WARN,
        "ERROR" | "CRITICAL" => Level::ERROR,
        _ => Level::INFO,
    };
    LOCAL_OFFSET.get_or_init(|| time::UtcOffset::current_local_offset().ok());
    let ring = RingBuffer::default();
    let sinks = Sinks {
        ring: ring.clone(),
        file: Rotating::open(logs_dir),
        stderr: true,
        level,
    };
    match SINKS.get() {
        Some(m) => *m.lock().unwrap_or_else(|e| e.into_inner()) = sinks,
        None => {
            let _ = SINKS.set(Mutex::new(sinks));
            let _ = tracing_subscriber::registry().with(VxLayer).try_init();
        }
    }
    ring
}
