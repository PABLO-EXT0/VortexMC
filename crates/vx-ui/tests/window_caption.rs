//! Exercise the real Slint caption in a 900px launcher, including Windows mode on headless CI.
#![cfg(feature = "gui")]

use i_slint_backend_testing::{ElementHandle, ElementRoot};
use serde_json::json;
use slint::ComponentHandle;
use std::cell::RefCell;
use std::ops::ControlFlow;
use std::rc::Rc;
use vx_ui::shell::ui::{AppWindow, LayoutTheme, Theme};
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
    // paint_chrome replaces the declarative fallback with the localized runtime label.
    let chrome = win.global::<LayoutTheme>();
    let nav_name = chrome.get_nav_label();
    let (nav, _) = bounds(nav_name.as_str());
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
        chrome.set_dur_3(0);
        chrome.set_backdrop_on(false);
        chrome.set_glass_on(false);
        chrome.set_bar_fill(slint::Color::from_rgb_u8(color, 0, 0));
        let p = headless.frame();
        // The visible group contains only the buttons; the panel begins 40 px earlier
        // at the dedicated drag strip. Sample on both sides of that actual seam.
        let seam = caption.x as usize - 40;
        let pixel = |x| (8 * p.w + x) * 4;
        let nav_fill = pixel(seam - 4);
        let drag_fill = pixel(seam + 4);
        assert_eq!(
            &p.data[nav_fill..nav_fill + 3],
            &p.data[drag_fill..drag_fill + 3]
        );
        p.data[drag_fill]
    };
    assert_ne!(sample(21), sample(116));

    for label in ["Minimize", "Maximize", "Close"] {
        find(win, label).unwrap().invoke_accessible_default_action();
    }
    assert_eq!(&*actions.borrow(), &["minimize", "maximize", "close"]);

    win.set_integrate_caption(false);
    headless.show(&look, "home");
    // The standalone caption is a separate, shorter row than the launcher header.
    let caption_row = win.global::<Theme>().get_titlebar_h();
    let (standalone_nav, _) = bounds(nav_name.as_str());
    let (standalone_controls, standalone_size) = bounds("Window controls");
    assert_eq!(standalone_controls.y, 0.0);
    assert_eq!(standalone_size.height, caption_row);
    assert_eq!(
        standalone_nav.y - nav.y,
        caption_row,
        "standalone caption adds exactly its own themed height above navigation"
    );
    win.set_frameless(false);
    headless.show(&look, "home");
    assert!(
        find(win, "Window controls").is_none(),
        "native controls are not duplicated"
    );
}
