//! components/float.js + popover.js: placement of a floating layer next to a trigger or a point, and the layer stack
//! (Esc and outside presses close the top layer only; a press inside a lower layer closes those above it).

pub const EDGE: f32 = 8.0;
pub const GAP: f32 = 6.0;

#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Rect {
    pub left: f32,
    pub top: f32,
    pub width: f32,
    pub height: f32,
}

impl Rect {
    pub fn new(left: f32, top: f32, width: f32, height: f32) -> Self {
        Self {
            left,
            top,
            width,
            height,
        }
    }
    pub fn right(&self) -> f32 {
        self.left + self.width
    }
    pub fn bottom(&self) -> f32 {
        self.top + self.height
    }
    pub fn contains(&self, x: f32, y: f32) -> bool {
        x >= self.left && x <= self.right() && y >= self.top && y <= self.bottom()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Side {
    #[default]
    Bottom,
    Top,
    Right,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Align {
    #[default]
    Start,
    End,
    Center,
}

#[derive(Debug, Clone, Copy)]
pub enum Target {
    Anchor(Rect),
    At(f32, f32),
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Placed {
    pub x: f32,
    pub y: f32,
    pub flipped: bool,
    /// Pinned by its bottom edge (opened above the trigger so it can still grow upward): y of that edge.
    pub above: Option<f32>,
    /// Growth origin inside the layer's own box.
    pub origin: (f32, f32),
}

/// float.js `place`: coordinates that stay on screen. `view` is the window size, `layer` the layer's own box size.
pub fn place(
    view: (f32, f32),
    layer: (f32, f32),
    target: Target,
    side: Side,
    align: Align,
) -> Placed {
    let (vw, vh) = view;
    let (bw, bh) = layer;
    let (r, at) = match target {
        Target::At(x, y) => (Rect::new(x, y, 0.0, 0.0), true),
        Target::Anchor(r) => (r, false),
    };
    let (mut flipped, mut above) = (false, None);
    let (mut x, mut y);
    if side == Side::Right {
        x = r.right() + 2.0;
        y = r.top - 4.0;
        if x + bw > vw - EDGE {
            x = r.left - bw - 2.0;
            flipped = true;
        }
    } else {
        x = match align {
            Align::End => r.right() - bw,
            Align::Center => r.left + (r.width - bw) / 2.0,
            Align::Start => r.left,
        };
        let gap = if at { 0.0 } else { GAP };
        y = r.bottom() + gap;
        if side == Side::Top && r.top - bh - GAP > EDGE {
            y = r.top - bh - GAP;
            flipped = true;
            above = Some(r.top - GAP);
        } else if y + bh > vh - EDGE && r.top - bh - GAP > EDGE {
            y = r.top - bh - gap;
            flipped = true;
        }
    }
    x = x.min(vw - bw - EDGE).max(EDGE);
    y = y.min(vh - bh - EDGE).max(EDGE);
    let cx = if at { r.left } else { r.left + r.width / 2.0 };
    let ox = (cx - x).clamp(0.0, bw);
    let oy = if side == Side::Right {
        (r.top + r.height / 2.0 - y).clamp(0.0, bh)
    } else if flipped {
        bh
    } else {
        0.0
    };
    Placed {
        x: x.round(),
        y: y.round(),
        flipped,
        above,
        origin: (ox.round(), oy.round()),
    }
}

/// The reason a layer is told to close.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Why {
    Escape,
    Outside,
}

/// A registered layer: its id and the screen areas it owns (the layer itself and its trigger).
#[derive(Debug, Clone, PartialEq)]
pub struct Layer {
    pub id: u64,
    pub areas: Vec<Rect>,
}

#[derive(Default)]
pub struct Layers {
    stack: Vec<Layer>,
    seq: u64,
}

impl Layers {
    pub fn push(&mut self, areas: Vec<Rect>) -> u64 {
        self.seq += 1;
        self.stack.push(Layer {
            id: self.seq,
            areas,
        });
        self.seq
    }

    pub fn remove(&mut self, id: u64) {
        self.stack.retain(|l| l.id != id);
    }

    pub fn top(&self) -> Option<u64> {
        self.stack.last().map(|l| l.id)
    }

    pub fn is_open(&self) -> bool {
        !self.stack.is_empty()
    }

    /// Esc: only the top layer closes.
    pub fn escape(&self) -> Vec<(u64, Why)> {
        self.top().map(|id| (id, Why::Escape)).into_iter().collect()
    }

    /// A press: layers to close (top first). Inside some layer: those above it close; outside all: every layer closes.
    pub fn press(&self, x: f32, y: f32) -> Vec<(u64, Why)> {
        let owns = |l: &Layer| l.areas.iter().any(|a| a.contains(x, y));
        let mut out = vec![];
        if self.stack.iter().any(owns) {
            for l in self.stack.iter().rev() {
                if owns(l) {
                    break;
                }
                out.push((l.id, Why::Outside));
            }
        } else {
            out.extend(self.stack.iter().rev().map(|l| (l.id, Why::Outside)));
        }
        out
    }

    /// Window resize, or a scroll outside every layer: the page moved under them, so all close.
    pub fn page_moved(&self) -> Vec<(u64, Why)> {
        self.stack
            .iter()
            .rev()
            .map(|l| (l.id, Why::Outside))
            .collect()
    }
}

/// popover.js: which reasons give focus back to the anchor.
pub fn popover_restores_focus(reason: &str) -> bool {
    reason == "escape" || reason == "done"
}

/// popover.js (dismissable/menuKeys in popover.js of the old build): Tab wraps in a panel of `n` focusable items.
pub fn menu_keys_next(key: &str, n: usize, at: Option<usize>) -> Option<usize> {
    if n == 0 {
        return None;
    }
    let at = at.map_or(-1, |a| a as isize);
    let n = n as isize;
    Some(match key {
        "ArrowDown" => (at + 1).rem_euclid(n),
        "ArrowUp" => (at - 1).rem_euclid(n),
        "Home" => 0,
        "End" => n - 1,
        _ => return None,
    } as usize)
}

#[cfg(test)]
mod tests {
    use super::*;

    const VIEW: (f32, f32) = (800.0, 600.0);

    #[test]
    fn below_start_aligned() {
        let p = place(
            VIEW,
            (200.0, 100.0),
            Target::Anchor(Rect::new(100.0, 50.0, 80.0, 30.0)),
            Side::Bottom,
            Align::Start,
        );
        assert_eq!((p.x, p.y, p.flipped), (100.0, 86.0, false));
        assert_eq!(p.origin, (40.0, 0.0));
    }

    #[test]
    fn end_and_center_alignment() {
        let a = Target::Anchor(Rect::new(300.0, 50.0, 100.0, 30.0));
        assert_eq!(
            place(VIEW, (200.0, 50.0), a, Side::Bottom, Align::End).x,
            200.0
        );
        assert_eq!(
            place(VIEW, (200.0, 50.0), a, Side::Bottom, Align::Center).x,
            250.0
        );
    }

    #[test]
    fn flips_above_when_no_room_below() {
        let p = place(
            VIEW,
            (200.0, 200.0),
            Target::Anchor(Rect::new(100.0, 500.0, 80.0, 30.0)),
            Side::Bottom,
            Align::Start,
        );
        assert!(p.flipped);
        assert_eq!(p.y, 294.0);
        assert_eq!(p.origin.1, 200.0);
        assert_eq!(p.above, None);
    }

    #[test]
    fn stays_below_when_neither_side_fits_clamped() {
        let p = place(
            VIEW,
            (200.0, 590.0),
            Target::Anchor(Rect::new(10.0, 100.0, 80.0, 30.0)),
            Side::Bottom,
            Align::Start,
        );
        assert!(!p.flipped);
        assert_eq!(p.y, EDGE);
    }

    #[test]
    fn top_side_pins_bottom_edge() {
        let p = place(
            VIEW,
            (100.0, 100.0),
            Target::Anchor(Rect::new(50.0, 300.0, 40.0, 20.0)),
            Side::Top,
            Align::Start,
        );
        assert!(p.flipped);
        assert_eq!(p.above, Some(294.0));
    }

    #[test]
    fn right_side_flips_to_the_left_edge() {
        let a = Target::Anchor(Rect::new(100.0, 100.0, 150.0, 30.0));
        let p = place(VIEW, (200.0, 100.0), a, Side::Right, Align::Start);
        assert_eq!((p.x, p.y, p.flipped), (252.0, 96.0, false));
        let a = Target::Anchor(Rect::new(500.0, 100.0, 250.0, 30.0));
        let p = place(VIEW, (200.0, 100.0), a, Side::Right, Align::Start);
        assert!(p.flipped);
        assert_eq!(p.x, 298.0);
    }

    #[test]
    fn point_target_has_no_gap_and_clamps_to_edges() {
        let p = place(
            VIEW,
            (200.0, 100.0),
            Target::At(790.0, 595.0),
            Side::Bottom,
            Align::Start,
        );
        assert_eq!(p.x, 592.0);
        assert!(p.y <= VIEW.1 - 100.0 - EDGE);
        assert!(p.flipped);
        let p = place(
            VIEW,
            (200.0, 100.0),
            Target::At(-20.0, 10.0),
            Side::Bottom,
            Align::Start,
        );
        assert_eq!(p.x, EDGE);
        assert_eq!(p.y, 10.0);
    }

    #[test]
    fn escape_closes_top_only() {
        let mut l = Layers::default();
        let a = l.push(vec![Rect::new(0.0, 0.0, 10.0, 10.0)]);
        let b = l.push(vec![Rect::new(20.0, 0.0, 10.0, 10.0)]);
        assert_eq!(l.escape(), vec![(b, Why::Escape)]);
        l.remove(b);
        assert_eq!(l.escape(), vec![(a, Why::Escape)]);
        l.remove(a);
        assert!(l.escape().is_empty() && !l.is_open());
    }

    #[test]
    fn press_outside_closes_all_press_in_lower_closes_above() {
        let mut l = Layers::default();
        let a = l.push(vec![Rect::new(0.0, 0.0, 10.0, 10.0)]);
        let b = l.push(vec![Rect::new(20.0, 0.0, 10.0, 10.0)]);
        assert_eq!(
            l.press(100.0, 100.0),
            vec![(b, Why::Outside), (a, Why::Outside)]
        );
        assert_eq!(l.press(5.0, 5.0), vec![(b, Why::Outside)]);
        assert!(l.press(25.0, 5.0).is_empty());
        assert_eq!(l.page_moved().len(), 2);
    }

    #[test]
    fn trigger_counts_as_owned_so_pressing_it_toggles() {
        let mut l = Layers::default();
        l.push(vec![
            Rect::new(100.0, 100.0, 50.0, 50.0),
            Rect::new(0.0, 0.0, 30.0, 30.0),
        ]);
        assert!(l.press(10.0, 10.0).is_empty());
    }

    #[test]
    fn popover_focus_and_menu_keys() {
        assert!(popover_restores_focus("escape") && popover_restores_focus("done"));
        assert!(!popover_restores_focus("outside"));
        assert_eq!(menu_keys_next("ArrowDown", 3, Some(2)), Some(0));
        assert_eq!(menu_keys_next("ArrowUp", 3, Some(0)), Some(2));
        assert_eq!(menu_keys_next("End", 3, None), Some(2));
        assert_eq!(menu_keys_next("x", 3, None), None);
        assert_eq!(menu_keys_next("Home", 0, None), None);
    }
}
