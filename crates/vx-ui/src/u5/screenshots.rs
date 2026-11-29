//! pages/instance/screenshots.js + shots_data.js + shots_thumbs.js: the gallery. Filter, sort, group by day, lay out
//! rows of pictures for a windowed list; multi-select; the folder signature is polled while the gallery is open. The UI
//! holds ids only; pictures are decoded at thumbnail size and kept in a bounded cache.

use super::{call, n, s, Call};
use crate::i18n::{locale, t, t_count, t_with};
use crate::kit::format::{civil_from_unix, format_date_in};
use serde_json::{json, Value};
use std::collections::BTreeSet;

pub const POLL_MS: u64 = 2000;
pub const SEARCH_MS: u64 = 150;
pub const TILE_MIN_PX: f32 = 220.0;
pub const DAY_S: f64 = 86400.0;
/// shots_thumbs.js
pub const THUMB_WIDTH: u32 = 480;
pub const THUMB_QUALITY: f32 = 0.8;
pub const THUMBS_AT_ONCE: usize = 2;
/// Bound on decoded tiles kept in memory (RAM budget): at 480 px wide, 16:9, RGBA this is about 40 MB at the cap.
pub const TILE_CACHE: usize = 64;

pub const RANGES: [(&str, u32); 4] = [("all", 0), ("today", 1), ("week", 7), ("month", 30)];
pub const SORTS: [&str; 4] = ["newest", "oldest", "name", "largest"];

pub fn list_screenshots(id: &str) -> Call {
    call("list_screenshots", vec![id.into()])
}
pub fn screenshots_signature(id: &str) -> Call {
    call("screenshots_signature", vec![id.into()])
}
pub fn delete_screenshot(id: &str, shot: &str) -> Call {
    call("delete_screenshot", vec![id.into(), shot.into()])
}
pub fn delete_screenshots(id: &str, shots: &[String]) -> Call {
    call("delete_screenshots", vec![id.into(), json!(shots)])
}
pub fn export_screenshots(id: &str, shots: &[String]) -> Call {
    call("export_screenshots", vec![id.into(), json!(shots)])
}
pub fn open_screenshots_folder(id: &str) -> Call {
    call("open_screenshots_folder", vec![id.into()])
}
pub fn save_screenshot_as(id: &str, shot: &str) -> Call {
    call("save_screenshot_as", vec![id.into(), shot.into()])
}
pub fn restore_trash(id: &str) -> Call {
    call("restore_trash", vec![id.into(), "copy".into()])
}
/// The picture is re-encoded without metadata, at most 2560 px wide, JPEG quality 0.88, the way any picked background is.
pub fn set_background(base64: &str) -> Call {
    call("set_background", vec![base64.into()])
}
pub fn put_screenshot_thumb(id: &str, shot: &str, base64: &str) -> Call {
    call(
        "put_screenshot_thumb",
        vec![id.into(), shot.into(), base64.into()],
    )
}
/// A screenshot as the app's background: re-encoded without metadata, at most `WALLPAPER_SIDE` wide, JPEG at the JS quality,
/// as base64 for `set_background`.
pub fn wallpaper_b64(path: &std::path::Path) -> Result<String, String> {
    use base64::Engine;
    let img = image::open(path).map_err(|_| t("shots.background_failed"))?;
    let img = if img.width() > WALLPAPER_SIDE {
        img.resize(
            WALLPAPER_SIDE,
            u32::MAX,
            image::imageops::FilterType::Triangle,
        )
    } else {
        img
    };
    let mut out = Vec::new();
    let rgb = img.to_rgb8();
    image::codecs::jpeg::JpegEncoder::new_with_quality(&mut out, (WALLPAPER_QUALITY * 100.0) as u8)
        .encode_image(&rgb)
        .map_err(|_| t("shots.background_failed"))?;
    Ok(base64::engine::general_purpose::STANDARD.encode(out))
}

pub const WALLPAPER_SIDE: u32 = 2560;
pub const WALLPAPER_QUALITY: f32 = 0.88;

fn name_cmp(a: &Value, b: &Value) -> std::cmp::Ordering {
    s(a, "name")
        .to_lowercase()
        .cmp(&s(b, "name").to_lowercase())
}

/// `filterShots`: every word of the query must be in the name; the range keeps the last N days.
pub fn filter_shots(
    shots: &[Value],
    query: &str,
    range: &str,
    sort: &str,
    now_s: f64,
) -> Vec<Value> {
    let words: Vec<String> = query.split_whitespace().map(str::to_lowercase).collect();
    let span = RANGES.iter().find(|(k, _)| *k == range).map_or(0, |r| r.1);
    let since = if span > 0 {
        now_s - f64::from(span) * DAY_S
    } else {
        0.0
    };
    let mut v: Vec<Value> = shots
        .iter()
        .filter(|x| {
            n(x, "taken") >= since
                && words
                    .iter()
                    .all(|w| s(x, "name").to_lowercase().contains(w))
        })
        .cloned()
        .collect();
    match sort {
        "oldest" => v.sort_by(|a, b| {
            n(a, "taken")
                .total_cmp(&n(b, "taken"))
                .then_with(|| name_cmp(a, b))
        }),
        "name" => v.sort_by(name_cmp),
        "largest" => v.sort_by(|a, b| {
            n(b, "size")
                .total_cmp(&n(a, "size"))
                .then_with(|| name_cmp(a, b))
        }),
        _ => v.sort_by(|a, b| {
            n(b, "taken")
                .total_cmp(&n(a, "taken"))
                .then_with(|| name_cmp(a, b))
        }),
    }
    v
}

pub fn day_key(seconds: f64, offset: i64) -> String {
    let c = civil_from_unix(seconds as i64, offset);
    format!("{}-{:02}-{:02}", c.y, c.m, c.d)
}

#[derive(Debug, Clone, PartialEq)]
pub enum RowKind {
    Day { key: String, taken: f64 },
    Tiles { key: String, ids: Vec<String> },
}

/// Rows for the windowed list: a heading per day when the order is by date, then rows of `columns` pictures.
pub fn layout_rows(list: &[Value], columns: usize, sort: &str, offset: i64) -> Vec<RowKind> {
    let columns = columns.max(1);
    let by_date = sort == "newest" || sort == "oldest";
    let mut rows: Vec<RowKind> = vec![];
    let mut day: Option<String> = None;
    let mut open = false;
    for shot in list {
        let key = day_key(n(shot, "taken"), offset);
        if by_date && day.as_deref() != Some(&key) {
            day = Some(key.clone());
            rows.push(RowKind::Day {
                key: format!("day-{key}"),
                taken: n(shot, "taken"),
            });
            open = false;
        }
        let full = matches!(rows.last(), Some(RowKind::Tiles { ids, .. }) if ids.len() >= columns);
        if !open || full || !matches!(rows.last(), Some(RowKind::Tiles { .. })) {
            rows.push(RowKind::Tiles {
                key: format!("row-{}", s(shot, "id")),
                ids: vec![],
            });
            open = true;
        }
        if let Some(RowKind::Tiles { ids, .. }) = rows.last_mut() {
            ids.push(s(shot, "id").to_string());
        }
    }
    rows
}

pub fn columns_for(width: f32) -> usize {
    ((width / TILE_MIN_PX).floor() as usize).max(1)
}

pub fn day_heading(taken: f64, offset: i64) -> String {
    format_date_in(&locale(), civil_from_unix(taken as i64, offset))
}

#[derive(Default)]
pub struct State {
    pub shots: Option<Vec<Value>>,
    pub query: String,
    pub range: String,
    pub sort: String,
    pub picked: BTreeSet<String>,
    pub columns: usize,
    pub signature: String,
}

impl State {
    pub fn new() -> Self {
        Self {
            range: "all".into(),
            sort: "newest".into(),
            columns: 3,
            ..Default::default()
        }
    }
    pub fn loaded(&mut self, rows: Vec<Value>, signature: &str) {
        let known: BTreeSet<String> = rows.iter().map(|r| s(r, "id").to_string()).collect();
        self.picked.retain(|p| known.contains(p));
        self.shots = Some(rows);
        self.signature = signature.into();
    }
    /// The poll: reload only when the folder's signature moved.
    pub fn changed(&self, signature: &str) -> bool {
        self.signature != signature
    }
    pub fn shown(&self, now_s: f64) -> Vec<Value> {
        self.shots
            .as_ref()
            .map(|s| filter_shots(s, &self.query, &self.range, &self.sort, now_s))
            .unwrap_or_default()
    }
    pub fn remove(&mut self, ids: &[String]) {
        if let Some(v) = self.shots.as_mut() {
            v.retain(|x| !ids.iter().any(|i| i == s(x, "id")));
        }
        for i in ids {
            self.picked.remove(i);
        }
    }
    pub fn pick(&mut self, id: &str, on: bool) {
        if on {
            self.picked.insert(id.into());
        } else {
            self.picked.remove(id);
        }
    }
}

pub enum Body {
    Loading,
    Empty {
        title: String,
        body: String,
        action: String,
    },
    NoMatch {
        title: String,
        body: String,
    },
    Grid,
}

pub fn body(st: &State, shown: usize) -> Body {
    match &st.shots {
        None => Body::Loading,
        Some(v) if v.is_empty() => Body::Empty {
            title: t("shots.empty_title"),
            body: t("shots.empty_body"),
            action: t("instance_screenshots.open_screenshots_folder"),
        },
        Some(_) if shown == 0 => Body::NoMatch {
            title: t("shots.no_match_title"),
            body: t("shots.no_match_body"),
        },
        _ => Body::Grid,
    }
}

pub fn count_line(total: usize) -> String {
    t_count("shots.count", total as i64, &[])
}

/// The selection bar.
pub struct Bar {
    pub text: String,
    pub export: String,
    pub delete: String,
    pub clear: String,
}

pub fn bar(picked: usize) -> Option<Bar> {
    (picked > 0).then(|| Bar {
        text: t_count("shots.selected", picked as i64, &[]),
        export: t("shots.export_zip"),
        delete: t("common.delete"),
        clear: t("shots.clear_selection"),
    })
}

pub fn sort_label(sort: &str) -> String {
    t(match sort {
        "oldest" => "shots.sort_oldest",
        "name" => "shots.sort_name",
        "largest" => "shots.sort_largest",
        _ => "shots.sort_newest",
    })
}
pub fn range_label(range: &str) -> String {
    t(match range {
        "today" => "shots.range_today",
        "week" => "shots.range_week",
        "month" => "shots.range_month",
        _ => "shots.range_all",
    })
}

pub fn deleted_toast(name: &str) -> String {
    t_with("instance_screenshots.deleted_name", &[("name", name)])
}
pub fn deleted_many_toast(count: usize) -> String {
    t_count("shots.deleted_many", count as i64, &[])
}
pub fn exported_toast(count: i64) -> String {
    t_count("shots.exported", count, &[])
}
pub fn restored_toast() -> String {
    t("instance_screenshots.screenshot_restored")
}
pub fn tile_label(name: &str) -> String {
    t_with("common.open_name", &[("name", name)])
}
pub fn select_label(name: &str) -> String {
    t_with("shots.select_name", &[("name", name)])
}

/// Thumbnail work (`queueThumb`): only paths the backend serves are queued, at most two at once, and a job whose tile
/// scrolled away costs nothing when its turn comes.
pub struct ThumbQueue {
    waiting: std::collections::VecDeque<(String, String)>,
    running: usize,
}

impl ThumbQueue {
    pub fn new() -> Self {
        Self {
            waiting: Default::default(),
            running: 0,
        }
    }
    pub fn push(&mut self, instance: &str, shot: &Value) {
        if s(shot, "url").starts_with('/') {
            self.waiting
                .push_back((instance.into(), s(shot, "id").into()));
        }
    }
    /// The next jobs that may start now; `wanted(id)` is asked when the turn comes.
    pub fn next(&mut self, wanted: &dyn Fn(&str) -> bool) -> Vec<(String, String)> {
        let mut out = vec![];
        while self.running < THUMBS_AT_ONCE {
            let Some(job) = self.waiting.pop_front() else {
                break;
            };
            if !wanted(&job.1) {
                continue;
            }
            self.running += 1;
            out.push(job);
        }
        out
    }
    pub fn done(&mut self) {
        self.running = self.running.saturating_sub(1);
    }
    pub fn waiting(&self) -> usize {
        self.waiting.len()
    }
}

impl Default for ThumbQueue {
    fn default() -> Self {
        Self::new()
    }
}

/// A bounded LRU of decoded tiles (ids only): the least recently shown picture is dropped past `TILE_CACHE`.
#[derive(Default)]
pub struct TileCache {
    order: std::collections::VecDeque<String>,
}

impl TileCache {
    /// Marks `id` shown; returns ids to drop from memory.
    pub fn touch(&mut self, id: &str) -> Vec<String> {
        self.order.retain(|x| x != id);
        self.order.push_back(id.into());
        let mut dropped = vec![];
        while self.order.len() > TILE_CACHE {
            dropped.extend(self.order.pop_front());
        }
        dropped
    }
    pub fn len(&self) -> usize {
        self.order.len()
    }
    pub fn is_empty(&self) -> bool {
        self.order.is_empty()
    }
    pub fn clear(&mut self) {
        self.order.clear();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::u5::testing::{js, js_calls};

    fn shots() -> Vec<Value> {
        let d = DAY_S;
        vec![
            json!({"id":"1","name":"2024-01-01_a.png","taken": 10.0*d + 5.0, "size": 300, "url": "/shot/1"}),
            json!({"id":"2","name":"b.png","taken": 10.0*d + 50.0, "size": 900, "url": "/shot/2"}),
            json!({"id":"3","name":"c.png","taken": 8.0*d, "size": 100, "url": "/shot/3"}),
            json!({"id":"4","name":"Cat Photo.png","taken": 9.0*d, "size": 100, "url": "/shot/4"}),
        ]
    }
    fn ids(v: &[Value]) -> Vec<&str> {
        v.iter().map(|x| s(x, "id")).collect()
    }

    #[test]
    fn constants_match_the_js() {
        assert!(js("pages/instance/screenshots.js").contains(&format!("POLL_MS = {POLL_MS}")));
        assert!(js("pages/instance/shots_data.js")
            .contains(&format!("TILE_MIN_PX = {}", TILE_MIN_PX as i32)));
        assert!(js("pages/instance/shots_thumbs.js").contains(&format!("WIDTH = {THUMB_WIDTH}")));
        assert!(
            js("pages/instance/shots_thumbs.js").contains(&format!("AT_ONCE = {THUMBS_AT_ONCE}"))
        );
        assert!(
            js("pages/instance/screenshots.js").contains("side: 2560")
                && js("pages/instance/screenshots.js").contains("quality: 0.88")
        );
    }

    #[test]
    fn sorts_filters_and_ranges() {
        let now = 11.0 * DAY_S;
        let l = shots();
        assert_eq!(
            ids(&filter_shots(&l, "", "all", "newest", now)),
            ["2", "1", "4", "3"]
        );
        assert_eq!(
            ids(&filter_shots(&l, "", "all", "oldest", now)),
            ["3", "4", "1", "2"]
        );
        assert_eq!(
            ids(&filter_shots(&l, "", "all", "name", now)),
            ["1", "2", "3", "4"]
        );
        assert_eq!(
            ids(&filter_shots(&l, "", "all", "largest", now)),
            ["2", "1", "3", "4"]
        );
        assert_eq!(
            ids(&filter_shots(&l, "  cat  PHOTO ", "all", "newest", now)),
            ["4"]
        ); // every word
        assert_eq!(
            ids(&filter_shots(&l, "", "today", "newest", now)),
            ["2", "1"]
        ); // the last 24 h from day 11
        assert_eq!(
            ids(&filter_shots(&l, "", "week", "newest", now)),
            ["2", "1", "4", "3"]
        );
        assert_eq!(
            ids(&filter_shots(&l, "", "month", "newest", 100.0 * DAY_S)).len(),
            0
        );
        assert_eq!(ids(&filter_shots(&l, "", "bogus", "bogus", now)).len(), 4);
    }

    #[test]
    fn rows_group_by_day_and_split_by_columns() {
        let l = filter_shots(&shots(), "", "all", "newest", 11.0 * DAY_S);
        let r = layout_rows(&l, 2, "newest", 0);
        assert!(matches!(&r[0], RowKind::Day { key, .. } if key == "day-1970-01-11"));
        assert!(matches!(&r[1], RowKind::Tiles { ids, .. } if ids == &["2", "1"]));
        assert!(matches!(&r[2], RowKind::Day { .. }));
        assert_eq!(r.len(), 6);
        // by name there are no day headings
        let r = layout_rows(&l, 3, "name", 0);
        assert!(r.iter().all(|x| matches!(x, RowKind::Tiles { .. })));
        assert_eq!(r.len(), 2);
        assert_eq!(columns_for(100.0), 1);
        assert_eq!(columns_for(660.0), 3);
        assert_eq!(layout_rows(&l, 0, "name", 0).len(), 4); // zero columns is one
    }

    #[test]
    fn selection_survives_reloads_only_for_existing_shots() {
        crate::i18n::set_locale("en");
        let mut st = State::new();
        st.loaded(shots(), "sig1");
        st.pick("1", true);
        st.pick("3", true);
        st.loaded(shots()[..2].to_vec(), "sig2");
        assert_eq!(st.picked.len(), 1);
        assert!(st.changed("sig3") && !st.changed("sig2"));
        st.remove(&["1".into()]);
        assert!(st.picked.is_empty() && st.shots.as_ref().unwrap().len() == 1);
        assert!(bar(0).is_none());
        assert_eq!(bar(2).unwrap().text, "2 selected");
        assert!(matches!(body(&State::new(), 0), Body::Loading));
        let mut e = State::new();
        e.loaded(vec![], "");
        assert!(matches!(body(&e, 0), Body::Empty { .. }));
        assert!(matches!(body(&st, 0), Body::NoMatch { .. }));
        assert!(matches!(body(&st, 1), Body::Grid));
    }

    #[test]
    fn thumbs_two_at_a_time_and_skip_scrolled_away() {
        let mut q = ThumbQueue::new();
        for sh in shots() {
            q.push("i", &sh);
        }
        q.push("i", &json!({"id":"web","url":"https://example.com/a.png"})); // not served by the backend: not queued
        assert_eq!(q.waiting(), 4);
        let first = q.next(&|_| true);
        assert_eq!(first.len(), 2);
        assert!(q.next(&|_| true).is_empty()); // two running
        q.done();
        let next = q.next(&|id| id != "3"); // "3" scrolled away
        assert_eq!(next, vec![("i".to_string(), "4".to_string())]);
    }

    #[test]
    fn tile_cache_is_bounded() {
        let mut c = TileCache::default();
        let mut dropped = 0;
        for i in 0..1000 {
            dropped += c.touch(&format!("s{i}")).len();
        }
        assert_eq!(c.len(), TILE_CACHE);
        assert_eq!(dropped, 1000 - TILE_CACHE);
        assert!(c.touch("s999").is_empty()); // touching a known id keeps size
    }

    #[test]
    fn a_screenshot_becomes_a_small_jpeg_wallpaper() {
        use base64::Engine;
        let p = std::env::temp_dir().join(format!("vx-wall-{}.png", std::process::id()));
        image::RgbaImage::from_pixel(3000, 8, image::Rgba([10, 20, 30, 255]))
            .save(&p)
            .unwrap();
        let b = base64::engine::general_purpose::STANDARD
            .decode(wallpaper_b64(&p).unwrap())
            .unwrap();
        assert_eq!(&b[..3], &[0xff, 0xd8, 0xff]);
        let img = image::load_from_memory(&b).unwrap();
        assert_eq!(img.width(), WALLPAPER_SIDE);
        assert!(wallpaper_b64(&p.with_extension("none")).is_err());
        let _ = std::fs::remove_file(&p);
    }

    #[test]
    fn calls_match_the_js() {
        assert_eq!(restore_trash("t").args, vec![json!("t"), json!("copy")]);
        assert_eq!(
            delete_screenshots("i", &["a".into()]).args,
            vec![json!("i"), json!(["a"])]
        );
        for c in [
            "restore_trash",
            "delete_screenshot",
            "delete_screenshots",
            "export_screenshots",
            "open_screenshots_folder",
            "save_screenshot_as",
            "set_background",
            "list_screenshots",
            "screenshots_signature",
        ] {
            assert!(js_calls("pages/instance/screenshots.js", c), "{c}");
        }
        assert!(js_calls(
            "pages/instance/shots_thumbs.js",
            "put_screenshot_thumb"
        ));
        assert_eq!(put_screenshot_thumb("i", "s", "b64").args.len(), 3);
        assert_eq!(
            (
                list_screenshots("i").name,
                screenshots_signature("i").name,
                delete_screenshot("i", "s").name,
                export_screenshots("i", &[]).name,
                open_screenshots_folder("i").name,
                save_screenshot_as("i", "s").name
            ),
            (
                "list_screenshots",
                "screenshots_signature",
                "delete_screenshot",
                "export_screenshots",
                "open_screenshots_folder",
                "save_screenshot_as"
            )
        );
        assert_eq!(set_background("x").name, "set_background");
        crate::i18n::set_locale("en");
        assert!(
            !sort_label("largest").is_empty()
                && !range_label("month").is_empty()
                && !deleted_many_toast(3).is_empty()
        );
        assert!(
            !exported_toast(2).is_empty()
                && !day_heading(0.0, 0).is_empty()
                && !count_line(3).is_empty()
        );
        assert!(
            !deleted_toast("a").is_empty()
                && !restored_toast().is_empty()
                && !tile_label("a").is_empty()
                && !select_label("a").is_empty()
        );
        assert!(day_key(0.0, 0) == "1970-01-01" && day_key(0.0, 3600 * 24) == "1970-01-02");
    }

    #[test]
    fn a_new_picture_reloads_and_the_empty_page_says_how() {
        let mut s = State::default();
        s.loaded(vec![], "one");
        assert!(!s.changed("one"), "nothing moved");
        assert!(
            s.changed("two"),
            "a new picture moves the folder's signature"
        );
        crate::i18n::set_locale("en");
        assert!(t("shots.empty_body").contains("F2"));
    }
}
