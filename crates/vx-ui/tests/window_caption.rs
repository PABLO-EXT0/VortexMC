//! Exercise the real Slint caption in a 900px launcher, including Windows mode on headless CI.
#![cfg(feature = "gui")]

use i_slint_backend_testing::{ElementHandle, ElementRoot};
use serde_json::json;
use slint::ComponentHandle;
use std::cell::RefCell;
use std::ops::ControlFlow;
use std::rc::Rc;
use vx_ui::shell::ui::{AppWindow, LayoutTheme};
use vx_ui::shell_layout::Headless;

fn find(win: &AppWindow, label: &str) -> Option<ElementHandle> {
    let mut found = None;
    win.root_element().visit_descendants(|elem| {
        if elem
            .accessible_label()
            .is_some_and(|text| text.as_str() == label)
        {
            found = Some(elem);
            return ControlFlow::Break(());
        }
        ControlFlow::Continue(())
    });
    found
}

#[test]
fn windows_caption_shares_the_themed_header_and_keeps_actions() {
    let headless = Headless::new(900, 600).unwrap();
    let win = headless.window();
    let actions = Rc::new(RefCell::new(Vec::new()));
    let record = Rc::clone(&actions);
    win.on_window_action(move |name| record.borrow_mut().push(name.to_string()));
    win.set_frameless(true);
    win.set_integrate_caption(true);
    let look = json!({"theme": "dark", "theme_id": "dark", "layout": "vortex"});
    headless.show(&look, "home");

    let bounds = |label| {
        let handle = find(win, label).unwrap_or_else(|| panic!("missing visible {label}"));
        (handle.absolute_position(), handle.size())
    };
    let (nav, _) = bounds("Main navigation");
    let (caption, size) = bounds("Window controls");
    let height = win.global::<LayoutTheme>().get_top_h();
    assert!(nav.y < height, "no separate title-bar row");
    assert_eq!(caption.y, 0.0);
    assert_eq!(size.height, height);
    assert!(caption.x + size.width <= 900.0);
    for label in ["Home", "Discover", "Accounts", "Notifications", "Settings"] {
        let (p, s) = bounds(label);
        assert!(p.x + s.width <= caption.x, "{label} overlaps caption");
    }
    let sample = |color| {
        let chrome = win.global::<LayoutTheme>();
        chrome.set_dur_3(0);
        chrome.set_bar_fill(slint::Color::from_rgb_u8(color, 0, 0));
        let p = headless.frame();
        let start = (8 * p.w + caption.x as usize - 4) * 4;
        // The drag surface and the adjacent launcher header use the exact same live theme color.
        assert_eq!(p.data[start], p.data[start + 32]);
        p.data[start + 32]
    };
    assert_ne!(sample(21), sample(116));

    for label in ["Minimize", "Maximize", "Close"] {
        find(win, label).unwrap().invoke_accessible_default_action();
    }
    assert_eq!(&*actions.borrow(), &["minimize", "maximize", "close"]);

    win.set_integrate_caption(false);
    headless.show(&look, "home");
    assert!(
        bounds("Main navigation").0.y >= height,
        "standalone caption is unchanged"
    );
    win.set_frameless(false);
    headless.show(&look, "home");
    assert!(
        find(win, "Window controls").is_none(),
        "native controls are not duplicated"
    );
}
