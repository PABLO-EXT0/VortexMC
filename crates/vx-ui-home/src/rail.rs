//! The Home rail's paging: the selected card stays first, the others rotate in last-played order.
//! The ordering and offset math are plain functions over any row type; the paging state is kept per thread.

use crate::{InstanceViewModel, RECENT_MAX};
use std::cell::RefCell;

/// The played instances in last-played order (newest first), and how far the rail has paged.
#[derive(Default)]
struct Paging {
    order: Vec<String>,
    offset: usize,
}

thread_local! {
    static PAGING: RefCell<Paging> = RefCell::new(Paging::default());
}

/// The rail shows the selected card first, then the other cards in last-played order, rotated by
/// `offset` so that paging brings new cards in. Cards missing from `order` go last, in their own order.
pub fn arrange<T>(
    rows: Vec<T>,
    id_of: impl Fn(&T) -> &str,
    selected: &str,
    order: &[String],
    offset: usize,
) -> Vec<T> {
    let (pinned, mut others): (Vec<T>, Vec<T>) = rows
        .into_iter()
        .partition(|r| !selected.is_empty() && id_of(r) == selected);
    others.sort_by_key(|r| {
        order
            .iter()
            .position(|id| id.as_str() == id_of(r))
            .unwrap_or(usize::MAX)
    });
    let count = others.len();
    if count > 0 {
        others.rotate_left(offset % count);
    }
    pinned.into_iter().chain(others).collect()
}

/// The offset after one page: four cards per step, wrapping around the `others` cards.
pub fn page_offset(current: usize, delta: i32, others: usize) -> usize {
    if others == 0 {
        return 0;
    }
    let step = delta.signum() as isize * 4;
    (current as isize + step).rem_euclid(others as isize) as usize
}

/// Start the rail over from the played order (newest first), with no paging yet.
pub fn rail_reset(recent: &[InstanceViewModel]) {
    let mut by_played: Vec<&InstanceViewModel> = recent.iter().collect();
    by_played.sort_by(|a, b| b.last_played.total_cmp(&a.last_played));
    let order = by_played.iter().map(|v| v.id.clone()).collect();
    PAGING.with(|p| *p.borrow_mut() = Paging { order, offset: 0 });
}

/// A selection puts that card first and starts the paging again; the others keep their last-played
/// order. At most `RECENT_MAX` cards stay on the rail.
pub fn rail_select<T>(rows: Vec<T>, id_of: impl Fn(&T) -> &str, selected: &str) -> Vec<T> {
    let mut rows = PAGING.with(|p| {
        let mut p = p.borrow_mut();
        p.offset = 0;
        arrange(rows, id_of, selected, &p.order, 0)
    });
    rows.truncate(RECENT_MAX);
    rows
}

/// Page the rail one step (`delta` below zero goes back, above zero forward). `None` when the rail has
/// no more than five cards, so there is nothing to page.
pub fn rail_page<T>(
    rows: Vec<T>,
    id_of: impl Fn(&T) -> &str,
    selected: &str,
    delta: i32,
) -> Option<Vec<T>> {
    if rows.len() <= 5 {
        return None;
    }
    let pinned = usize::from(
        rows.iter()
            .any(|r| !selected.is_empty() && id_of(r) == selected),
    );
    Some(PAGING.with(|p| {
        let mut p = p.borrow_mut();
        p.offset = page_offset(p.offset, delta, rows.len() - pinned);
        arrange(rows, id_of, selected, &p.order, p.offset)
    }))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn strings(ids: &[&str]) -> Vec<String> {
        ids.iter().map(|s| s.to_string()).collect()
    }

    #[test]
    fn arrange_pins_selected_then_last_played_order() {
        let order = strings(&["a", "b", "c", "d", "e"]);
        let rows = strings(&["c", "e", "a", "d", "b"]);
        let out = arrange(rows, String::as_str, "e", &order, 0);
        assert_eq!(out, strings(&["e", "a", "b", "c", "d"]));
    }

    #[test]
    fn arrange_rotates_others_by_offset() {
        let order = strings(&["a", "b", "c", "d", "e"]);
        let rows = strings(&["a", "b", "c", "d", "e"]);
        let out = arrange(rows.clone(), String::as_str, "a", &order, 2);
        assert_eq!(out, strings(&["a", "d", "e", "b", "c"]));
        // An offset past the end wraps around: 5 of 4 others is the same as 1.
        let wrapped = arrange(rows, String::as_str, "a", &order, 5);
        assert_eq!(wrapped, strings(&["a", "c", "d", "e", "b"]));
    }

    #[test]
    fn arrange_puts_unknown_ids_last_and_handles_no_selection() {
        let order = strings(&["a", "b"]);
        let rows = strings(&["x", "b", "a", "y"]);
        let out = arrange(rows, String::as_str, "", &order, 0);
        assert_eq!(out, strings(&["a", "b", "x", "y"]));
    }

    #[test]
    fn page_offset_steps_four_and_wraps() {
        assert_eq!(page_offset(0, 1, 6), 4);
        assert_eq!(page_offset(4, 1, 6), 2);
        assert_eq!(page_offset(2, -1, 6), 4);
        assert_eq!(page_offset(0, 1, 0), 0);
    }

    #[test]
    fn rail_page_needs_more_than_five_cards() {
        let rows = strings(&["a", "b", "c", "d", "e"]);
        assert_eq!(rail_page(rows, String::as_str, "a", 1), None);
    }
}
