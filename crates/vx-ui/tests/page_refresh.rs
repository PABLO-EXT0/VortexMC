//! The page-refresh action lives in the real Slint chrome, not in just one route's contents.
#![cfg(feature = "gui")]

use i_slint_backend_testing::ElementRoot;
use serde_json::json;
use slint::ComponentHandle;
use std::cell::Cell;
use std::ops::ControlFlow;
use std::rc::Rc;
use vx_ui::shell::ui::{Bodies, LayoutTheme};
use vx_ui::shell_layout::Headless;

#[test]
fn refresh_is_global_in_each_launcher_layout_and_inside_the_windows_caption() {
    vx_ui::i18n::set_locale("en");
    let headless = Headless::new(900, 600).unwrap();
    let win = headless.window();
    let clicks = Rc::new(Cell::new(0));
    let handled = clicks.clone();
    win.global::<Bodies>().on_bar_act(move |action| {
        assert_eq!(action.as_str(), "refresh");
        handled.set(handled.get() + 1);
    });
    win.set_frameless(true);
    win.set_integrate_caption(true);
    for layout in [
        "vortex",
        "critlayout",
        "leatherlayout",
        "prismlayout",
        "xmcllayout",
    ] {
        let look = json!({"theme": "dark", "theme_id": "dark", "layout": layout});
        for route in ["home", "discover"] {
            headless.show(&look, route);
            let name = win.global::<LayoutTheme>().get_refresh_label();
            let (mut button, mut caption) = (None, None);
            win.root_element().visit_descendants(|elem| {
                let label = elem.accessible_label();
                if label.as_deref() == Some(name.as_str()) {
                    button = Some(elem);
                } else if label.as_deref() == Some("Window controls") {
                    caption = Some(elem);
                }
                ControlFlow::<()>::Continue(())
            });
            let button = button.unwrap_or_else(|| panic!("missing refresh on {layout}/{route}"));
            let position = button.absolute_position();
            assert!(position.x >= 0.0 && position.y >= 0.0);
            let right = position.x + button.size().width;
            assert!(right <= 900.0);
            if let Some(caption) = caption {
                if caption.absolute_position().y == position.y
                    || position.y < caption.absolute_position().y + caption.size().height
                {
                    assert!(
                        right <= caption.absolute_position().x,
                        "{layout} refresh crosses caption buttons"
                    );
                }
            }
            button.invoke_accessible_default_action();
        }
    }
    assert_eq!(clicks.get(), 10);
}
