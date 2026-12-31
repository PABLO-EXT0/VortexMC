//! Presses the real window's arrows and far islands on Home.
mod window;

use slint::ComponentHandle;
use vx_ui_slint::HomeState;
use window::*;

#[test]
fn the_arrows_and_the_far_islands_go_to_other_islands() {
    let ui = main_window(&["a", "b", "c", "d"]);
    let (left, right) = arrows(1600.0, 900.0, 4);
    for (at, want) in [
        (right, "b"),
        (right, "c"),
        (right, "d"),
        (right, "a"),
        (left, "d"),
        (left, "c"),
    ] {
        click(&ui, at.0, at.1);
        settle();
        assert_eq!(selected(&ui), want, "clicked {at:?}");
    }
    // The first far spot holds the island after the selected one, the second the one after that.
    for (x, y, size, want) in [(1308.0, 470.0, 253.0, "d"), (1412.0, 153.0, 165.0, "a")] {
        ui.global::<HomeState>().invoke_select_instance("c".into());
        settle();
        let (wx, wy) = ((1600.0 - 282.0) / 1638.0, 900.0 / 1080.0);
        click(&ui, 282.0 + x * wx + size / 2.0, y * wy + size / 2.0);
        settle();
        assert_eq!(selected(&ui), want);
    }
}
