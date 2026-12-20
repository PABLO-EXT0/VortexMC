//! The Home slots. The model keeps its last-played order and never moves on a selection:
//! each card gets a slot number, and Slint animates the card to it. Slot 0 is the selected card (the hero),
//! slots 1 to 5 hold the next cards in order (the Jump back in shelf), and slots 6 and up are off the page.
//! Paging rotates which cards fill slots 1 to 5, five at a time.

use slint::Model;
use std::cell::Cell;
use vx_ui_slint::HomeInstance;

/// How many cards the shelf shows at once (slots 1 to 5). Paging moves the shelf by this many.
pub const SHELF_SLOTS: usize = 5;

/// Paging needs more cards than the hero plus one shelf: with fewer, every card already has a slot.
pub fn can_page(len: usize) -> bool {
    len > SHELF_SLOTS + 1
}

thread_local! {
    /// How far the rail has paged, in cards. Reset whenever the rail is rebuilt or a card is selected.
    static OFFSET: Cell<usize> = const { Cell::new(0) };
}

/// The slot of every row. The selected row is slot 0 (the first row when nothing is selected or the
/// selection is missing). The other rows fill slots 1 upward in their own order, starting `offset`
/// cards along and wrapping around.
pub fn slots<T>(rows: &[T], id_of: impl Fn(&T) -> &str, selected: &str, offset: usize) -> Vec<i32> {
    let pinned = rows
        .iter()
        .position(|r| !selected.is_empty() && id_of(r) == selected)
        .unwrap_or(0);
    let others = rows.len().saturating_sub(1);
    let mut rank = 0usize;
    (0..rows.len())
        .map(|i| {
            if i == pinned {
                return 0;
            }
            let window = (rank + others - offset % others) % others;
            rank += 1;
            i32::try_from(window + 1).unwrap_or(i32::MAX)
        })
        .collect()
}

/// The offset after one page: five cards (one shelf) per step, wrapping around the `others` cards.
pub fn page_offset(current: usize, delta: i32, others: usize) -> usize {
    if others == 0 {
        return 0;
    }
    let step = delta.signum() as isize * SHELF_SLOTS as isize;
    (current as isize + step).rem_euclid(others as isize) as usize
}

/// Build the rail from the rows: paging starts over and the selected card takes slot 0.
pub fn rail_reset<T>(rows: &[T], id_of: impl Fn(&T) -> &str, selected: &str) -> Vec<i32> {
    OFFSET.with(|o| o.set(0));
    slots(rows, id_of, selected, 0)
}

/// A selection takes slot 0 and starts the paging again. The rows keep their order.
pub fn rail_select<T>(rows: &[T], id_of: impl Fn(&T) -> &str, selected: &str) -> Vec<i32> {
    rail_reset(rows, id_of, selected)
}

/// Page the rail one step (`delta` below zero goes back, above zero forward). `None` when the rail has
/// no more than five cards, so there is nothing to page.
pub fn rail_page<T>(
    rows: &[T],
    id_of: impl Fn(&T) -> &str,
    selected: &str,
    delta: i32,
) -> Option<Vec<i32>> {
    if !can_page(rows.len()) {
        return None;
    }
    let next = OFFSET.with(|o| {
        let next = page_offset(o.get(), delta, rows.len() - 1);
        o.set(next);
        next
    });
    Some(slots(rows, id_of, selected, next))
}

/// Writes each card's slot in place. The cards keep their rows in the model, so Slint slides each one to its
/// new slot rather than rebuilding the rail.
pub fn set_slots(rows: &slint::ModelRc<HomeInstance>, slots: &[i32]) {
    for (i, slot) in slots.iter().enumerate() {
        if let Some(mut row) = rows.row_data(i) {
            if row.slot != *slot {
                row.slot = *slot;
                rows.set_row_data(i, row);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn strings(ids: &[&str]) -> Vec<String> {
        ids.iter().map(|s| s.to_string()).collect()
    }

    #[test]
    fn selected_takes_slot_zero_and_others_keep_their_order() {
        let rows = strings(&["a", "b", "c", "d", "e"]);
        let out = slots(&rows, String::as_str, "c", 0);
        // a, b, d, e fill slots 1 to 4 in their order.
        assert_eq!(out, vec![1, 2, 0, 3, 4]);
    }

    #[test]
    fn no_selection_pins_the_first_row() {
        let rows = strings(&["a", "b", "c"]);
        assert_eq!(slots(&rows, String::as_str, "", 0), vec![0, 1, 2]);
        assert_eq!(slots(&rows, String::as_str, "gone", 0), vec![0, 1, 2]);
    }

    #[test]
    fn offset_rotates_the_others_and_wraps() {
        let rows = strings(&["a", "b", "c", "d", "e", "f"]);
        // Others: b c d e f (5). Offset 2 starts the window at d.
        assert_eq!(slots(&rows, String::as_str, "a", 2), vec![0, 4, 5, 1, 2, 3]);
        // An offset past the end wraps: 5 of 5 is the same as 0.
        assert_eq!(
            slots(&rows, String::as_str, "a", 5),
            slots(&rows, String::as_str, "a", 0)
        );
    }

    #[test]
    fn page_offset_steps_five_and_wraps() {
        assert_eq!(page_offset(0, 1, 7), 5);
        assert_eq!(page_offset(5, 1, 7), 3);
        assert_eq!(page_offset(2, -1, 7), 4);
        assert_eq!(page_offset(0, 1, 0), 0);
    }

    #[test]
    fn rail_page_needs_more_than_the_shelf_and_moves_the_window() {
        let rows = strings(&["a", "b", "c", "d", "e", "f"]);
        assert_eq!(rail_page(&rows, String::as_str, "a", 1), None);
        let rows = strings(&["a", "b", "c", "d", "e", "f", "g"]);
        rail_reset(&rows, String::as_str, "a");
        // Forward one step: others b..g, the shelf window starts at f.
        let paged = rail_page(&rows, String::as_str, "a", 1).expect("pages");
        assert_eq!(paged, slots(&rows, String::as_str, "a", 5));
        // Selecting again starts the paging over.
        assert_eq!(
            rail_select(&rows, String::as_str, "a"),
            slots(&rows, String::as_str, "a", 0)
        );
    }
}
