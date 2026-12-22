//! The Catalog's search and paging. A search asks the server 400 ms after the last keystroke; Load more adds the next
//! page under the cards already shown. My skins and capes filter at once on the page itself (see vx_ui_skin).
use super::{fetch, generation, reload, show, MODEL};
use slint::{ComponentHandle, Timer, TimerMode};
use std::cell::RefCell;
use std::time::Duration;
use vx_ui_bridge::Bridge;
use vx_ui_skin::content::Kind;
use vx_ui_skin::page::View;
use vx_ui_slint::AppWindow;

/// Quiet time after the last keystroke before the Catalog searches again.
const SEARCH_DELAY: Duration = Duration::from_millis(400);

thread_local! {
    static SEARCH: RefCell<Option<Timer>> = const { RefCell::new(None) };
}

/// The search text changed (already stored in the model). The Catalog reloads after a pause; the other tabs show
/// their filtered list at once.
pub fn typed(ui: &AppWindow, bridge: &Bridge) {
    show(ui);
    if MODEL.with(|m| m.borrow().view) == Some(View::Mine) {
        return;
    }
    let (w, b) = (ui.as_weak(), bridge.clone());
    SEARCH.with(|t| {
        let mut t = t.borrow_mut();
        let timer = t.get_or_insert_with(Timer::default);
        // A newer keystroke restarts the pause.
        timer.start(TimerMode::SingleShot, SEARCH_DELAY, move || {
            if let Some(ui) = w.upgrade() {
                reload(&ui, &b);
            }
        });
    });
}

/// Drops a search that has not run yet. The query text stays and applies to the list that is loaded next.
pub fn stop_search() {
    SEARCH.with(|t| {
        if let Some(timer) = t.borrow().as_ref() {
            timer.stop();
        }
    });
}

/// Load more: fetches the next catalog page and adds it below the loaded cards.
pub fn load_more(ui: &AppWindow, bridge: &Bridge) {
    let next = MODEL.with(|m| m.borrow_mut().load_more());
    show(ui);
    if let Some(intent) = next {
        fetch(ui, bridge, intent, Kind::Catalog, generation());
    }
}
