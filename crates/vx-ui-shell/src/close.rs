//! The close prompt: "Stop the server too?" / "A game is still running" when the launcher closes with something running.

use slint::ComponentHandle;
use vx_ui_core::host::CloseAsk;
use vx_ui_slint::{AppWindow, CloseState};

/// Opens the prompt for a close request (`WindowCmd::AskClose`).
pub(crate) fn show(window: &AppWindow, ask: CloseAsk) {
    let state = window.global::<CloseState>();
    state.set_local(ask.local);
    state.set_horizon(ask.horizon);
    state.set_games(ask.games);
    state.set_open(true);
    // Un-minimize too, keeping a maximized window maximized (BE-SHELL-20).
    crate::single_instance::bring_to_front(window.clone_strong());
}

/// Screenshot tour (`close/<part>`): `game` shows a running game, `local` a hosted server, `horizon` the Horizon
/// server; combine them, e.g. `close/game-horizon`.
pub(crate) fn tour(window: &AppWindow, part: &str) {
    show(
        window,
        CloseAsk {
            local: part.contains("local"),
            horizon: part.contains("horizon"),
            games: part.contains("game"),
        },
    );
}
