//! Drags a far island on Home to another place in the order.
mod window;

use slint::ComponentHandle;
use vx_ui_slint::HomeState;
use window::*;

#[test]
fn a_far_island_is_dragged_to_another_place_in_the_order() {
    SAVED.lock().unwrap().clear();
    let ui = main_window(&["a", "b", "c", "d"]);
    let (wx, wy) = ((1600.0 - 282.0) / 1638.0, 900.0 / 1080.0);
    let spot = |x: f32, y: f32, size: f32| (282.0 + x * wx + size / 2.0, y * wy + size / 2.0);
    let (first, second) = (spot(1308.0, 470.0, 253.0), spot(1412.0, 153.0, 165.0));
    // A wobble is still a click.
    drag(&ui, second, (second.0 + 5.0, second.1 + 3.0));
    assert_eq!((selected(&ui).as_str(), order(&ui).as_str()), ("c", "abcd"));
    ui.global::<HomeState>().invoke_select_instance("a".into());
    settle();
    // The island after next onto the next one's spot.
    drag(&ui, second, first);
    assert_eq!(order(&ui), "acbd");
    assert_eq!(selected(&ui), "a", "a drag must not select");
    assert_eq!(saved_order(), "acbd");
    let (_, right) = arrows(1600.0, 900.0, 4);
    click(&ui, right.0, right.1);
    settle();
    assert_eq!(selected(&ui), "c", "the arrows follow the new order");
}
