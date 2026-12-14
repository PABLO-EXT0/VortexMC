//! F11 and Escape: F11 toggles fullscreen, Escape leaves it only when nothing else takes the key.
#![cfg(feature = "gui")]

use serde_json::json;
use slint::platform::{Key, WindowEvent};
use slint::ComponentHandle;
use vx_ui::shell::ui::{IData, U4};
use vx_ui::shell_layout::Headless;

// One test: Slint windows belong to one thread for the life of the process.
#[test]
fn f11_toggles_fullscreen_and_escape_leaves_it_last() {
    let h = Headless::new(1100, 800).unwrap();
    let win = h.window();
    vx_ui::shell::install_fullscreen(win);
    h.show(&json!({"theme": "dark", "theme_id": "dark"}), "home");
    let press = |key: Key| {
        let text = slint::SharedString::from(key);
        win.window()
            .dispatch_event(WindowEvent::KeyPressed { text: text.clone() });
        win.window()
            .dispatch_event(WindowEvent::KeyReleased { text });
    };
    let full = || win.window().is_fullscreen();

    press(Key::Escape);
    assert!(!full(), "Escape never enters fullscreen");
    press(Key::F11);
    assert!(full());
    press(Key::F11);
    assert!(!full());

    press(Key::F11);
    win.global::<IData>().set_dialog_open(true);
    press(Key::Escape);
    assert!(full(), "an open dialog takes Escape");
    win.global::<IData>().set_dialog_open(false);

    // what a closed sign-in or confirm dialog leaves behind
    win.global::<U4>().set_dialog("none".into());
    press(Key::Escape);
    assert!(!full(), "nothing else took Escape");
}

// Headless has no winit window, so this covers the fallback path: the property and the bar's state stay in step.
#[test]
fn toggle_on_then_off_restores_the_bar() {
    let h = Headless::new(1100, 800).unwrap();
    let win = h.window();
    vx_ui::shell::install_fullscreen(win);
    h.show(&json!({"theme": "dark", "theme_id": "dark"}), "home");
    assert!(!win.window().is_fullscreen());
    win.invoke_set_full(true);
    assert!(
        win.window().is_fullscreen(),
        "the property follows the window"
    );
    win.invoke_set_full(false);
    assert!(
        !win.window().is_fullscreen(),
        "off returns to windowed, so the title bar is drawn again"
    );
}
