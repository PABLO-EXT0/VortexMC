//! components/vlist.js: the windowing maths and height cache of the virtualised list. Only rows near the view get
//! widgets; unmeasured rows use `estimate`. Memory is O(rows) in f32 offsets plus O(measured) in the height map.

use std::collections::HashMap;

pub const OVERSCAN_PX: f32 = 600.0;
/// Measured heights kept at most; the rest fall back to `estimate` and are measured again when scrolled to.
pub const MAX_MEASURED: usize = 2048;

/// Rows `[first, last)` covering pixels `[top, bottom]`; `tops` has n + 1 ascending offsets.
pub fn window_for(tops: &[f32], top: f32, bottom: f32) -> (usize, usize) {
    let n = tops.len().saturating_sub(1);
    let find = |y: f32| {
        let (mut lo, mut hi) = (0, n);
        while lo < hi {
            let mid = (lo + hi) / 2;
            if tops[mid + 1] <= y {
                lo = mid + 1
            } else {
                hi = mid
            }
        }
        lo
    };
    (find(top), n.min(find(bottom) + 1))
}

pub struct VList {
    estimate: f32,
    heights: HashMap<String, f32>,
    keys: Vec<String>,
    tops: Vec<f32>,
}

impl VList {
    pub fn new(estimate: f32) -> Self {
        Self {
            estimate,
            heights: HashMap::new(),
            keys: vec![],
            tops: vec![0.0],
        }
    }

    /// Heights already measured are kept, so the scroll position holds.
    pub fn set_items(&mut self, keys: Vec<String>) {
        // heights of rows that are gone would otherwise stay for the life of the list
        let keep: std::collections::HashSet<&String> = keys.iter().collect();
        self.heights.retain(|k, _| keep.contains(k));
        self.keys = keys;
        self.relayout();
    }

    /// Record a measured height (row height + gap); true when the layout moved.
    pub fn measure(&mut self, key: &str, h: f32) -> bool {
        if h <= 0.0 || self.heights.get(key) == Some(&h) {
            return false;
        }
        self.heights.insert(key.to_owned(), h);
        self.relayout();
        true
    }

    /// Several measurements, one relayout (a window of rows is measured together).
    pub fn measure_many(&mut self, rows: impl IntoIterator<Item = (String, f32)>) -> bool {
        let mut moved = false;
        for (k, h) in rows {
            if h > 0.0 && self.heights.get(&k) != Some(&h) {
                self.heights.insert(k, h);
                moved = true;
            }
        }
        if moved {
            self.relayout();
        }
        moved
    }

    /// A resize drops every measurement (widths change line breaks).
    pub fn reset_heights(&mut self) {
        self.heights.clear();
        self.relayout();
    }

    fn relayout(&mut self) {
        self.tops.clear();
        self.tops.push(0.0);
        let mut y = 0.0;
        for k in &self.keys {
            y += self.heights.get(k).copied().unwrap_or(self.estimate);
            self.tops.push(y);
        }
    }

    pub fn window(&self, scroll: f32, view: f32) -> (usize, usize) {
        window_for(
            &self.tops,
            scroll - OVERSCAN_PX,
            scroll + view + OVERSCAN_PX,
        )
    }

    /// (space before the window, space after it) so the scrollbar spans every row.
    pub fn gaps(&self, (first, last): (usize, usize)) -> (f32, f32) {
        (
            self.tops[first],
            (self.tops[self.keys.len()] - self.tops[last]).max(0.0),
        )
    }

    /// Bound the height cache: keep only the rows around the window (the others are re-measured when they come back).
    pub fn trim(&mut self, (first, last): (usize, usize)) {
        if self.heights.len() <= MAX_MEASURED {
            return;
        }
        let (lo, hi) = (
            first.saturating_sub(MAX_MEASURED / 4),
            (last + MAX_MEASURED / 4).min(self.keys.len()),
        );
        let keep: std::collections::HashSet<&String> = self.keys[lo..hi].iter().collect();
        self.heights.retain(|k, _| keep.contains(k));
        self.relayout();
    }

    pub fn measured(&self) -> usize {
        self.heights.len()
    }

    pub fn len(&self) -> usize {
        self.keys.len()
    }
    pub fn is_empty(&self) -> bool {
        self.keys.is_empty()
    }
    pub fn total(&self) -> f32 {
        self.tops[self.keys.len()]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn window_matches_js() {
        let tops = [0.0, 10.0, 20.0, 30.0, 40.0];
        assert_eq!(window_for(&tops, 0.0, 5.0), (0, 1));
        assert_eq!(window_for(&tops, 12.0, 25.0), (1, 3));
        assert_eq!(window_for(&tops, -600.0, 9999.0), (0, 4));
        assert_eq!(window_for(&[0.0], 0.0, 10.0), (0, 0));
    }

    #[test]
    fn long_list_keeps_a_small_window_and_measure_shifts_layout() {
        let mut v = VList::new(56.0);
        v.set_items((0..100_000).map(|i| i.to_string()).collect());
        let w = v.window(1_000_000.0, 800.0);
        assert!(w.1 - w.0 < 40, "{w:?}");
        let (b, a) = v.gaps(w);
        assert!((b + a + (w.1 - w.0) as f32 * 56.0 - v.total()).abs() < 1.0);
        assert!(v.measure("0", 80.0));
        assert!(!v.measure("0", 80.0));
        assert_eq!(v.total(), 100_000.0 * 56.0 + 24.0);
        v.set_items(vec!["0".into()]);
        assert_eq!(v.total(), 80.0);
        v.reset_heights();
        assert_eq!(v.total(), 56.0);
    }

    #[test]
    fn a_new_item_set_forgets_heights_of_rows_that_left() {
        let mut v = VList::new(50.0);
        v.set_items(vec!["a".into(), "b".into(), "c".into()]);
        v.measure_many([
            ("a".to_string(), 70.0),
            ("b".to_string(), 80.0),
            ("c".to_string(), 90.0),
        ]);
        assert_eq!(v.measured(), 3);
        v.set_items(vec!["b".into(), "z".into()]);
        assert_eq!(v.measured(), 1);
        assert_eq!(v.total(), 80.0 + 50.0);
    }

    #[test]
    fn scrolling_through_20k_rows_keeps_memory_bounded() {
        let n = 20_000;
        let mut v = VList::new(56.0);
        v.set_items((0..n).map(|i| format!("k{i}")).collect());
        let (mut max_window, mut max_cache) = (0, 0);
        let mut y = 0.0;
        while y < v.total() {
            let w = v.window(y, 700.0);
            max_window = max_window.max(w.1 - w.0);
            v.measure_many((w.0..w.1).map(|i| (format!("k{i}"), 60.0 + (i % 7) as f32)));
            v.trim(w);
            max_cache = max_cache.max(v.measured());
            y += 700.0;
        }
        // widgets: a window of about (700 + 2 x 600) px of rows, never the list
        assert!(max_window < 60, "window {max_window}");
        // the cache never passes its cap by more than one window
        assert!(max_cache <= MAX_MEASURED + 200, "cache {max_cache}");
        assert_eq!(v.len(), n);
        // memory of the offsets table is 4 bytes a row
        assert!(v.len() * std::mem::size_of::<f32>() < 1 << 20);
    }

    #[test]
    fn trimmed_rows_fall_back_to_the_estimate_and_the_scroll_position_holds_inside_the_window() {
        let mut v = VList::new(50.0);
        v.set_items((0..5000).map(|i| format!("k{i}")).collect());
        v.measure_many((0..5000).map(|i| (format!("k{i}"), 70.0)));
        v.trim((4000, 4010));
        assert!(v.measured() <= MAX_MEASURED);
        let w = v.window(4000.0 * 70.0, 600.0);
        assert!(w.0 > 3000 && w.1 <= 5000);
        assert!(v.gaps((4000, 4001)).0 > 0.0);
    }
}
