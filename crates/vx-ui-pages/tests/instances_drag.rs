//! Drags instances on the Instances page, in the grid and in the list.
mod window;

use slint::ComponentHandle;
use vx_ui_slint::{HomeState, InstancesState, Nav};
use window::*;

#[test]
fn instances_are_dragged_into_my_order_in_the_grid_and_the_list() {
    SAVED.lock().unwrap().clear();
    let ui = main_window(&["a", "b", "c", "d"]);
    ui.global::<Nav>().invoke_go("instances".into());
    for _ in 0..3 {
        settle();
    }
    let state = ui.global::<InstancesState>();
    assert_eq!(shown(&ui), "abcd");
    // The middle of a card's name plate and island, and of a list row.
    let card = |i: f32| (282.0 + 38.0 + 315.0 * (i + 0.5), 330.0);
    click(&ui, card(1.0).0, card(1.0).1);
    settle();
    assert_eq!(state.get_selected_id(), "b", "a click still picks");
    drag(&ui, card(2.0), card(0.0));
    assert_eq!(shown(&ui), "cabd");
    assert_eq!(state.get_sort_key(), "custom");
    assert_eq!(order(&ui), "cabd", "the sidebar shares it");
    assert_eq!(saved_order(), "cabd");
    assert_eq!(state.get_selected_id(), "b", "a drag must not pick");

    state.set_compact(true);
    settle();
    let row = |i: f32| (282.0 + 140.0, 150.0 + 88.0 * i + 38.0);
    drag(&ui, row(0.0), row(3.0));
    assert_eq!(shown(&ui), "abdc");
    assert_eq!(saved_order(), "abdc");
    // Arranging in the sidebar moves the page too.
    ui.global::<HomeState>()
        .invoke_place_instance("d".into(), 0);
    assert_eq!(shown(&ui), "dabc");
}
