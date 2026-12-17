//! Decoded pictures at display size, in a cache with a byte budget. Project pictures (search results, plan rows, pack
//! thumbnails) arrive through the launcher's own cache (`vx_net::icon_cache`: kept on disk, one fetch per picture); this
//! holds only what is on screen or was just on screen, so a long result list never grows RSS past `budget`.
//! Pure: the decoder is a closure, so the logic is tested without a window; the Slint side decodes to RGBA at the size it
//! draws (`fit`) and never keeps the full-size bitmap.

use std::collections::{HashMap, VecDeque};

/// A decoded RGBA bitmap, `w * h * 4` bytes.
#[derive(Debug, Clone, PartialEq)]
pub struct Pixels {
    pub w: u32,
    pub h: u32,
    pub rgba: Vec<u8>,
}

impl Pixels {
    pub fn bytes(&self) -> usize {
        self.rgba.len()
    }
}

/// Default budget: 64 pictures of 48x48 at 2x scale is 2.4 MB; 8 MB covers a long scroll without growing.
pub const DEFAULT_BUDGET: usize = 8 * 1024 * 1024;
/// A picture is never decoded larger than this on a side (the card icon is 48 px; at 3x scale 144).
pub const MAX_SIDE: u32 = 256;

/// The size to decode a `w`x`h` source for display in a `target`-px box (never up, never past `MAX_SIDE`).
pub fn fit(w: u32, h: u32, target: u32) -> (u32, u32) {
    let t = target.clamp(1, MAX_SIDE);
    if w == 0 || h == 0 || (w <= t && h <= t) {
        return (w, h);
    }
    let k = t as f64 / w.max(h) as f64;
    (
        ((w as f64 * k).round() as u32).max(1),
        ((h as f64 * k).round() as u32).max(1),
    )
}

/// Nearest-neighbour box reduction of an RGBA buffer (a picture is shown at 48 px: averaging would cost more than it shows).
pub fn shrink(src: &Pixels, to_w: u32, to_h: u32) -> Pixels {
    if (to_w, to_h) == (src.w, src.h) || to_w == 0 || to_h == 0 {
        return src.clone();
    }
    let mut out = Vec::with_capacity((to_w * to_h * 4) as usize);
    for y in 0..to_h {
        let sy = (y as u64 * src.h as u64 / to_h as u64) as usize;
        for x in 0..to_w {
            let sx = (x as u64 * src.w as u64 / to_w as u64) as usize;
            let i = (sy * src.w as usize + sx) * 4;
            out.extend_from_slice(&src.rgba[i..i + 4]);
        }
    }
    Pixels {
        w: to_w,
        h: to_h,
        rgba: out,
    }
}

#[derive(Debug, PartialEq)]
pub enum Entry {
    Ready(Pixels),
    /// The picture could not be fetched or decoded: the placeholder glyph stays (not retried until evicted).
    Failed,
}

pub struct ImageCache {
    budget: usize,
    used: usize,
    map: HashMap<String, Entry>,
    /// Least recently used first.
    order: VecDeque<String>,
}

impl ImageCache {
    pub fn new(budget: usize) -> Self {
        Self {
            budget,
            used: 0,
            map: HashMap::new(),
            order: VecDeque::new(),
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
    fn cost(e: &Entry) -> usize {
        match e {
            Entry::Ready(p) => p.bytes(),
            Entry::Failed => 0,
        }
    }
    fn touch(&mut self, key: &str) {
        if let Some(i) = self.order.iter().position(|k| k == key) {
            let k = self.order.remove(i).unwrap();
            self.order.push_back(k);
        }
    }

    pub fn get(&mut self, key: &str) -> Option<&Entry> {
        if self.map.contains_key(key) {
            self.touch(key);
        }
        self.map.get(key)
    }

    pub fn put(&mut self, key: &str, e: Entry) {
        if let Some(old) = self.map.remove(key) {
            self.used -= Self::cost(&old);
            self.order.retain(|k| k != key);
        }
        let cost = Self::cost(&e);
        if cost > self.budget {
            return; // bigger than the whole cache: show it once, keep nothing
        }
        while self.used + cost > self.budget {
            let Some(old) = self.order.pop_front() else {
                break;
            };
            if let Some(e) = self.map.remove(&old) {
                self.used -= Self::cost(&e);
            }
        }
        self.used += cost;
        self.map.insert(key.into(), e);
        self.order.push_back(key.into());
    }

    /// Cached, or decode through `load` (which fetches through the backend's cached endpoint and decodes at `target` px).
    pub fn get_or_load(
        &mut self,
        key: &str,
        load: impl FnOnce() -> Option<Pixels>,
    ) -> Option<&Pixels> {
        if !self.map.contains_key(key) {
            let e = load().map_or(Entry::Failed, Entry::Ready);
            self.put(key, e);
        }
        match self.get(key) {
            Some(Entry::Ready(p)) => Some(p),
            _ => None,
        }
    }

    /// Drop the "no picture" entries so the next draw asks for them again (a new search, after a burst of timeouts).
    pub fn forget_failed(&mut self) {
        self.map.retain(|_, e| !matches!(e, Entry::Failed));
        let map = &self.map;
        self.order.retain(|k| map.contains_key(k));
    }

    /// Leaving a page frees its pictures.
    pub fn clear(&mut self) {
        self.map.clear();
        self.order.clear();
        self.used = 0;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn px(w: u32, h: u32) -> Pixels {
        Pixels {
            w,
            h,
            rgba: vec![7; (w * h * 4) as usize],
        }
    }

    #[test]
    fn fit_never_enlarges_and_keeps_the_ratio() {
        assert_eq!(fit(48, 48, 96), (48, 48));
        assert_eq!(fit(1024, 512, 96), (96, 48));
        assert_eq!(fit(512, 1024, 96), (48, 96));
        assert_eq!(fit(4000, 4000, 9999), (256, 256), "never past MAX_SIDE");
        assert_eq!(fit(0, 10, 96), (0, 10));
    }

    #[test]
    fn shrink_samples_the_source() {
        let mut p = px(4, 4);
        for y in 0..4usize {
            for x in 0..4usize {
                p.rgba[(y * 4 + x) * 4] = (y * 4 + x) as u8;
            }
        }
        let s = shrink(&p, 2, 2);
        assert_eq!((s.w, s.h, s.rgba.len()), (2, 2, 16));
        assert_eq!(s.rgba[0], 0);
        assert_eq!(s.rgba[4], 2);
        assert_eq!(s.rgba[8], 8);
    }

    #[test]
    fn the_cache_stays_inside_its_budget_and_evicts_the_oldest() {
        let mut c = ImageCache::new(3 * 100 * 100 * 4);
        for i in 0..10 {
            c.put(&format!("k{i}"), Entry::Ready(px(100, 100)));
            assert!(c.used() <= 3 * 100 * 100 * 4);
        }
        assert_eq!(c.len(), 3);
        assert!(c.get("k0").is_none() && c.get("k9").is_some());
        // reading k7 makes it the newest: the next insert evicts k8 instead
        c.get("k7");
        c.put("new", Entry::Ready(px(100, 100)));
        assert!(c.get("k7").is_some() && c.get("k8").is_none());
    }

    #[test]
    fn failures_cost_nothing_and_are_not_retried() {
        let mut c = ImageCache::new(1000);
        let mut loads = 0;
        for _ in 0..3 {
            assert!(c
                .get_or_load("bad", || {
                    loads += 1;
                    None
                })
                .is_none());
        }
        assert_eq!((loads, c.used()), (1, 0));
        let mut calls = 0;
        c.get_or_load("ok", || {
            calls += 1;
            Some(px(5, 5))
        });
        c.get_or_load("ok", || {
            calls += 1;
            Some(px(5, 5))
        });
        assert_eq!(calls, 1);
        c.clear();
        assert_eq!((c.len(), c.used()), (0, 0));
    }

    #[test]
    fn one_picture_bigger_than_the_cache_is_not_kept() {
        let mut c = ImageCache::new(100);
        c.put("big", Entry::Ready(px(100, 100)));
        assert_eq!((c.len(), c.used()), (0, 0));
    }
}
