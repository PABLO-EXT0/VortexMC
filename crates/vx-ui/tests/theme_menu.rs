//! The look switcher's menu: every preset row carries a preview chip, and a pick leaves the menu up only to animate.
#![cfg(feature = "gui")]

use serde_json::json;
use slint::{ComponentHandle, Model};
use vx_ui::pages_u5::testing as t;
use vx_ui::shell::ui::{IData, LayoutTheme, Theme};
use vx_ui::shell_layout::Headless;

// One test: Slint windows belong to one thread for the life of the process.
#[test]
fn preset_rows_have_chips_and_a_pick_animates_unless_motion_is_off() {
    let h = Headless::new(1100, 800).unwrap();
    let win = h.window();
    let data = tempfile::tempdir().unwrap();
    vx_ui::shell_layout::install(win, |_| {});
    t::install_on(win, t::core(), data.path().to_path_buf());
    h.show(&json!({"theme": "dark", "theme_id": "dark"}), "home");
    let d = win.global::<IData>();
    let open = || {
        win.global::<LayoutTheme>()
            .invoke_preset_menu(900.0, 10.0, 150.0, 32.0)
    };

    open();
    let rows: Vec<_> = d.get_pmenu_rows().iter().collect();
    let looks: Vec<_> = rows.iter().filter(|r| r.swatch.row_count() == 3).collect();
    assert_eq!(
        looks.len(),
        rows.len() - 2,
        "all but the separator and Manage presets"
    );
    assert_eq!(rows.last().unwrap().swatch.row_count(), 0);
    let body = |name: &str| {
        let r = looks.iter().find(|r| r.label == name).unwrap();
        r.swatch.row_data(0).unwrap().red()
    };
    assert!(
        body("Ember") < 60 && body("Glass Dawn") > 200,
        "each look's own colours"
    );

    d.invoke_pmenu_chosen(1);
    assert!(!d.get_pmenu_open(), "closed to input at once");
    assert_eq!(d.get_pmenu_picked(), 1);
    let checked: Vec<bool> = d.get_pmenu_rows().iter().map(|r| r.checked).collect();
    assert_eq!(checked.iter().position(|c| *c), Some(1));
    assert_eq!(checked.iter().filter(|c| **c).count(), 1);

    open();
    assert_eq!(d.get_pmenu_picked(), -1, "reopening ends the exit");
    win.global::<Theme>().set_dur_3(0);
    d.invoke_pmenu_chosen(0);
    assert!(!d.get_pmenu_open());
    assert_eq!(d.get_pmenu_picked(), -1, "reduced motion: gone at once");
    assert_eq!(d.get_pmenu_rows().row_count(), 0);
}
