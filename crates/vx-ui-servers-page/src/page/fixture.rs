//! Screenshot fixtures for the Servers page: a tour state (`Servers@<state>`) shows seeded rows instead of the
//! bridge. The timers stay off while a fixture shows, so no live status replaces it.

use super::{show_console, show_detail, show_list, with};
use slint::ComponentHandle;
use vx_ui_servers::fixture::Fixture;
use vx_ui_slint::{AppWindow, ServersState};

/// Shows a fixture on the list (or the detail of its selected server).
pub(super) fn show(ui: &AppWindow, fixture: Fixture) {
    with(|p| {
        p.servers = fixture.rows;
        p.selected = fixture.selected.clone().unwrap_or_default();
        p.tab = "console".into();
        p.console.clear();
        p.console.push(&fixture.console, true);
        p.cursor.switch("");
    });
    let s = ui.global::<ServersState>();
    s.set_page_status("ready".into());
    s.set_error_message("".into());
    show_list(ui);
    show_detail(ui);
    show_console(ui);
}

/// The fixture for the tour state the window is showing, if it is a Servers state.
pub(super) fn current(ui: &AppWindow) -> Option<Fixture> {
    let state = ui.get_screenshot_state();
    vx_ui_servers::fixture::screenshot(state.as_str())
}
