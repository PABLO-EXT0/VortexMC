//! components/lightbox.js: the full-size image viewer. Arrows / Home / End move between images, `+` `=` `-` `0` and
//! the wheel zoom (1..8, x1.25 per step), drag pans while zoomed, double-click toggles 1x/2x, Delete removes,
//! Esc / the backdrop close. The neighbours are prefetched so the next press is instant.

use super::format::{format_bytes, format_when};
use vx_ui_base::i18n::{t, t_with};

pub const ZOOM_MAX: f64 = 8.0;
pub const ZOOM_STEP: f64 = 1.25;

/// A zoom kept in range; at 1 the picture sits centred.
pub fn clamp_zoom(scale: f64) -> f64 {
    scale.clamp(1.0, ZOOM_MAX)
}

#[derive(Debug, Clone, PartialEq)]
pub struct Shot {
    pub url: String,
    pub name: String,
    pub taken: i64,
    pub size: f64,
    pub width: u32,
    pub height: u32,
    pub hdr: bool,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct View {
    pub scale: f64,
    pub x: f64,
    pub y: f64,
}

#[derive(Debug, PartialEq)]
pub enum Out {
    None,
    /// The shown image changed (draw it; prefetch the neighbours).
    Moved,
    Zoomed,
    /// Delete requested for this index: the caller asks the backend, then calls `deleted(index)` if it went.
    DeleteAsk(usize),
    Close,
}

pub struct Lightbox {
    pub items: Vec<Shot>,
    pub i: usize,
    pub view: View,
    drag: Option<(f64, f64)>,
    closing: bool,
}

impl Lightbox {
    pub fn new(items: Vec<Shot>, index: usize) -> Self {
        let i = index.min(items.len().saturating_sub(1));
        Self {
            items,
            i,
            view: View {
                scale: 1.0,
                x: 0.0,
                y: 0.0,
            },
            drag: None,
            closing: false,
        }
    }

    pub fn current(&self) -> Option<&Shot> {
        self.items.get(self.i)
    }

    pub fn prev_disabled(&self) -> bool {
        self.i == 0
    }

    pub fn next_disabled(&self) -> bool {
        self.i + 1 >= self.items.len()
    }

    pub fn count_text(&self) -> String {
        t_with(
            "lightbox.position",
            &[
                ("at", &(self.i + 1).to_string()),
                ("total", &self.items.len().to_string()),
            ],
        )
    }

    /// "Mar 7, 2026 · 1920 x 1080 · 2 MB · HDR copy beside it"
    pub fn meta(&self, now: i64, offset: i64) -> String {
        let Some(s) = self.current() else {
            return String::new();
        };
        [
            format_when(s.taken, now, offset, false),
            if s.width > 0 {
                format!("{} x {}", s.width, s.height)
            } else {
                String::new()
            },
            format_bytes(s.size, true),
            if s.hdr {
                t("lightbox.has_hdr_copy")
            } else {
                String::new()
            },
        ]
        .into_iter()
        .filter(|p| !p.is_empty())
        .collect::<Vec<_>>()
        .join(" · ")
    }

    /// Indices to prefetch (neighbours).
    pub fn prefetch(&self) -> Vec<usize> {
        [self.i.checked_sub(1), Some(self.i + 1)]
            .into_iter()
            .flatten()
            .filter(|&n| n < self.items.len())
            .collect()
    }

    pub fn zoom(&mut self, scale: f64) {
        self.view.scale = clamp_zoom(scale);
        if self.view.scale == 1.0 {
            self.view.x = 0.0;
            self.view.y = 0.0;
        }
    }

    pub fn go(&mut self, step: isize) -> Out {
        let to = self.i as isize + step;
        if to < 0 || to as usize >= self.items.len() {
            return Out::None;
        }
        self.i = to as usize;
        self.zoom(1.0);
        Out::Moved
    }

    pub fn key(&mut self, key: &str, can_delete: bool) -> Out {
        match key {
            "ArrowLeft" => self.go(-1),
            "ArrowRight" => self.go(1),
            "Home" => self.go(-(self.i as isize)),
            "End" => self.go(self.items.len() as isize - 1 - self.i as isize),
            "+" | "=" => {
                self.zoom(self.view.scale * ZOOM_STEP);
                Out::Zoomed
            }
            "-" => {
                self.zoom(self.view.scale / ZOOM_STEP);
                Out::Zoomed
            }
            "0" => {
                self.zoom(1.0);
                Out::Zoomed
            }
            "Delete" if can_delete && !self.items.is_empty() => Out::DeleteAsk(self.i),
            "Escape" => self.close(),
            _ => Out::None,
        }
    }

    pub fn wheel(&mut self, delta_y: f64) {
        self.zoom(
            self.view.scale
                * if delta_y < 0.0 {
                    ZOOM_STEP
                } else {
                    1.0 / ZOOM_STEP
                },
        );
    }

    pub fn double_click(&mut self) {
        self.zoom(if self.view.scale > 1.0 { 1.0 } else { 2.0 });
    }

    /// Pointer down: only starts a pan while zoomed.
    pub fn pan_start(&mut self, x: f64, y: f64) {
        if self.view.scale > 1.0 {
            self.drag = Some((x - self.view.x, y - self.view.y));
        }
    }

    pub fn pan_move(&mut self, x: f64, y: f64) {
        if let Some((ox, oy)) = self.drag {
            self.view.x = x - ox;
            self.view.y = y - oy;
        }
    }

    pub fn pan_end(&mut self) {
        self.drag = None;
    }

    pub fn is_zoomed(&self) -> bool {
        self.view.scale > 1.0
    }

    /// The backend deleted item `idx`: drop it; Close when it was the last.
    pub fn deleted(&mut self, idx: usize) -> Out {
        if idx >= self.items.len() {
            return Out::None;
        }
        self.items.remove(idx);
        if self.items.is_empty() {
            return self.close();
        }
        self.i = idx.min(self.items.len() - 1);
        self.zoom(1.0);
        Out::Moved
    }

    /// A second close request while closing is ignored.
    pub fn close(&mut self) -> Out {
        if std::mem::replace(&mut self.closing, true) {
            Out::None
        } else {
            Out::Close
        }
    }

    /// A click on the dim backdrop (not the stage) closes.
    pub fn backdrop_click(&mut self, on_backdrop: bool) -> Out {
        if on_backdrop {
            self.close()
        } else {
            Out::None
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn shots(n: usize) -> Vec<Shot> {
        (0..n)
            .map(|i| Shot {
                url: format!("u{i}"),
                name: format!("n{i}"),
                taken: 0,
                size: 2097152.0,
                width: 1920,
                height: 1080,
                hdr: i == 1,
            })
            .collect()
    }

    #[test]
    fn zoom_is_clamped_and_resets_pan_at_one() {
        assert_eq!(
            (clamp_zoom(0.2), clamp_zoom(3.0), clamp_zoom(99.0)),
            (1.0, 3.0, 8.0)
        );
        let mut l = Lightbox::new(shots(3), 0);
        l.zoom(2.0);
        l.pan_start(10.0, 10.0);
        l.pan_move(30.0, 5.0);
        assert_eq!((l.view.x, l.view.y), (20.0, -5.0));
        l.pan_end();
        l.pan_move(99.0, 99.0);
        assert_eq!((l.view.x, l.view.y), (20.0, -5.0));
        l.zoom(1.0);
        assert_eq!((l.view.x, l.view.y), (0.0, 0.0));
        l.pan_start(0.0, 0.0);
        l.pan_move(50.0, 50.0);
        assert_eq!(l.view.x, 0.0); // no pan at 1x
    }

    #[test]
    fn keys_navigate_zoom_and_clamp_at_the_ends() {
        let mut l = Lightbox::new(shots(4), 1);
        assert_eq!(l.key("ArrowRight", false), Out::Moved);
        assert_eq!(l.i, 2);
        assert_eq!(l.key("End", false), Out::Moved);
        assert_eq!((l.i, l.next_disabled()), (3, true));
        assert_eq!(l.key("ArrowRight", false), Out::None);
        assert_eq!(l.key("Home", false), Out::Moved);
        assert_eq!((l.i, l.prev_disabled()), (0, true));
        assert_eq!(l.key("ArrowLeft", false), Out::None);
        l.key("+", false);
        assert!((l.view.scale - 1.25).abs() < 1e-9 && l.is_zoomed());
        l.key("=", false);
        l.key("-", false);
        assert!((l.view.scale - 1.25).abs() < 1e-9);
        l.key("0", false);
        assert!(!l.is_zoomed());
        l.key("-", false);
        assert_eq!(l.view.scale, 1.0);
        assert_eq!(l.key("q", false), Out::None);
    }

    #[test]
    fn moving_resets_zoom_and_prefetches_neighbours() {
        let mut l = Lightbox::new(shots(3), 1);
        l.zoom(4.0);
        l.go(1);
        assert_eq!(l.view.scale, 1.0);
        assert_eq!(Lightbox::new(shots(3), 1).prefetch(), [0, 2]);
        assert_eq!(Lightbox::new(shots(3), 0).prefetch(), [1]);
        assert_eq!(Lightbox::new(shots(1), 0).prefetch(), Vec::<usize>::new());
        assert_eq!(Lightbox::new(shots(3), 99).i, 2);
    }

    #[test]
    fn wheel_and_double_click() {
        let mut l = Lightbox::new(shots(1), 0);
        l.wheel(-1.0);
        assert!((l.view.scale - 1.25).abs() < 1e-9);
        l.wheel(1.0);
        assert_eq!(l.view.scale, 1.0);
        l.wheel(1.0);
        assert_eq!(l.view.scale, 1.0);
        l.double_click();
        assert_eq!(l.view.scale, 2.0);
        l.double_click();
        assert_eq!(l.view.scale, 1.0);
        for _ in 0..30 {
            l.wheel(-1.0);
        }
        assert_eq!(l.view.scale, ZOOM_MAX);
    }

    #[test]
    fn delete_asks_then_removes_and_closes_when_empty() {
        let mut l = Lightbox::new(shots(2), 1);
        assert_eq!(l.key("Delete", false), Out::None);
        assert_eq!(l.key("Delete", true), Out::DeleteAsk(1));
        assert_eq!(l.deleted(1), Out::Moved);
        assert_eq!((l.items.len(), l.i), (1, 0));
        assert_eq!(l.key("Delete", true), Out::DeleteAsk(0));
        assert_eq!(l.deleted(0), Out::Close);
        assert_eq!(l.key("Delete", true), Out::None);
        assert_eq!(l.deleted(0), Out::None);
    }

    #[test]
    fn close_once_and_backdrop() {
        let mut l = Lightbox::new(shots(1), 0);
        assert_eq!(l.backdrop_click(false), Out::None);
        assert_eq!(l.key("Escape", false), Out::Close);
        assert_eq!(l.key("Escape", false), Out::None);
        assert_eq!(Lightbox::new(shots(1), 0).backdrop_click(true), Out::Close);
    }

    #[test]
    fn labels() {
        vx_ui_base::i18n::set_locale("en");
        let l = Lightbox::new(shots(3), 1);
        assert_eq!(l.count_text(), "2 of 3");
        assert_eq!(
            l.meta(0, 0),
            "Never · 1920 x 1080 · 2 MB · HDR copy beside it"
        );
        let mut plain = Lightbox::new(shots(1), 0);
        plain.items[0].width = 0;
        assert_eq!(plain.meta(0, 0), "Never · 2 MB");
        assert_eq!(Lightbox::new(vec![], 0).meta(0, 0), "");
    }
}
