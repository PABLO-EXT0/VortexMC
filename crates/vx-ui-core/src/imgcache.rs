//! Decoded pictures at display size, kept in a byte-capped LRU.
//!
//! Lists that rebuild their rows on every keystroke (instance covers, Discover icons, row thumbnails) used to decode
//! the full-size file each time. Now a picture is decoded once at the size it is drawn (`side`) and reused until the
//! file changes (checked by its modification time) or it is evicted. The cache stores `SharedPixelBuffer`, which is
//! `Send`, so a worker can decode; the UI thread wraps it with `slint::Image::from_rgba8`.

use crate::image_file;
use slint::{Rgba8Pixel, SharedPixelBuffer};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{LazyLock, Mutex, MutexGuard};
use std::time::SystemTime;

/// Byte budget for decoded pixels across all pictures (8 MB: about 35 covers at 320 x 180).
pub const BUDGET: usize = 8 * 1024 * 1024;
/// Ceiling on a requested side, so a bad caller cannot fill the budget with one picture.
pub const MAX_SIDE: u32 = 1024;

type Pixels = SharedPixelBuffer<Rgba8Pixel>;

fn cost(p: &Pixels) -> usize {
    p.width() as usize * p.height() as usize * 4
}

struct Entry {
    mtime: Option<SystemTime>,
    pixels: Pixels,
    last_used: u64,
}

/// LRU of decoded pictures keyed by (path, side), holding at most `budget` bytes of pixels.
pub struct ImageCache {
    budget: usize,
    used: usize,
    tick: u64,
    map: HashMap<(PathBuf, u32), Entry>,
}

impl ImageCache {
    pub fn new(budget: usize) -> Self {
        Self {
            budget,
            used: 0,
            tick: 0,
            map: HashMap::new(),
        }
    }

    pub fn used(&self) -> usize {
        self.used
    }

    pub fn len(&self) -> usize {
        self.map.len()
    }

    pub fn is_empty(&self) -> bool {
        self.map.is_empty()
    }

    /// The cached picture for this path and size, if the file's modification time still matches.
    /// A stale entry is dropped so the caller decodes again.
    pub fn get(&mut self, path: &Path, side: u32, mtime: Option<SystemTime>) -> Option<Pixels> {
        let key = (path.to_path_buf(), side);
        let stale = self.map.get(&key)?.mtime != mtime;
        if stale {
            self.remove(&key);
            return None;
        }
        self.tick += 1;
        let tick = self.tick;
        let entry = self.map.get_mut(&key)?;
        entry.last_used = tick;
        Some(entry.pixels.clone())
    }

    /// Store a decoded picture, evicting the least recently used ones until the budget holds.
    /// A picture larger than the whole budget is not kept.
    pub fn put(&mut self, path: &Path, side: u32, mtime: Option<SystemTime>, pixels: Pixels) {
        let key = (path.to_path_buf(), side);
        self.remove(&key);
        let size = cost(&pixels);
        if size > self.budget {
            return;
        }
        while self.used + size > self.budget {
            let Some(oldest) = self
                .map
                .iter()
                .min_by_key(|(_, e)| e.last_used)
                .map(|(k, _)| k.clone())
            else {
                break;
            };
            self.remove(&oldest);
        }
        self.tick += 1;
        self.used += size;
        self.map.insert(
            key,
            Entry {
                mtime,
                pixels,
                last_used: self.tick,
            },
        );
    }

    pub fn clear(&mut self) {
        self.map.clear();
        self.used = 0;
    }

    fn remove(&mut self, key: &(PathBuf, u32)) {
        if let Some(old) = self.map.remove(key) {
            self.used -= cost(&old.pixels);
        }
    }
}

static CACHE: LazyLock<Mutex<ImageCache>> = LazyLock::new(|| Mutex::new(ImageCache::new(BUDGET)));

fn lock() -> MutexGuard<'static, ImageCache> {
    // A panic in another decode leaves the map consistent (each edit is a single call), so keep going.
    CACHE
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
}

/// The picture fitted inside a `side` x `side` box, decoded once and then served from the cache.
/// Safe to call from a worker thread. Missing or undecodable files give `None` (and are decoded again next time).
pub fn load_pixels(path: &Path, side: u32) -> Option<Pixels> {
    let side = side.clamp(1, MAX_SIDE);
    let mtime = std::fs::metadata(path).and_then(|m| m.modified()).ok();
    if let Some(hit) = lock().get(path, side, mtime) {
        return Some(hit);
    }
    let decoded = image_file::load_thumbnail(path, side, side)?;
    lock().put(path, side, mtime, decoded.clone());
    Some(decoded)
}

/// `load_pixels` wrapped for Slint. Call on the UI thread; a cache hit costs one lock and an Rc-style clone.
pub fn load_image(path: &Path, side: u32) -> Option<slint::Image> {
    load_pixels(path, side).map(slint::Image::from_rgba8)
}

/// Drop every cached picture (used when leaving a page that held many of them).
pub fn clear() {
    lock().clear();
}

#[cfg(test)]
mod tests {
    use super::*;

    fn p(s: &str) -> &Path {
        Path::new(s)
    }

    fn pixels(side: u32) -> Pixels {
        SharedPixelBuffer::<Rgba8Pixel>::new(side, side)
    }

    #[test]
    fn the_cache_stays_inside_its_byte_budget_and_evicts_the_least_recently_used() {
        let one = cost(&pixels(100));
        let mut c = ImageCache::new(3 * one);
        for i in 0..10 {
            c.put(Path::new(&format!("/k{i}")), 100, None, pixels(100));
            assert!(c.used() <= 3 * one);
        }
        assert_eq!((c.len(), c.used()), (3, 3 * one));
        assert!(c.get(p("/k0"), 100, None).is_none());
        assert!(c.get(p("/k9"), 100, None).is_some());

        // Reading k7 makes it the most recent, so the next insert evicts k8 instead.
        assert!(c.get(p("/k7"), 100, None).is_some());
        c.put(p("/new"), 100, None, pixels(100));
        assert!(c.get(p("/k7"), 100, None).is_some());
        assert!(c.get(p("/k8"), 100, None).is_none());
        assert!(c.used() <= 3 * one);
    }

    #[test]
    fn a_picture_bigger_than_the_budget_is_not_kept_and_a_changed_file_is_decoded_again() {
        let mut c = ImageCache::new(100 * 100 * 4);
        c.put(Path::new("/big"), 200, None, pixels(200));
        assert_eq!((c.len(), c.used()), (0, 0));

        let t1 = SystemTime::UNIX_EPOCH;
        let t2 = SystemTime::UNIX_EPOCH + std::time::Duration::from_secs(1);
        c.put(Path::new("/a"), 50, Some(t1), pixels(50));
        assert!(c.get(Path::new("/a"), 50, Some(t1)).is_some());
        assert!(
            c.get(Path::new("/a"), 50, Some(t2)).is_none(),
            "stale mtime"
        );
        assert_eq!((c.len(), c.used()), (0, 0), "stale entry is dropped");
    }
}
