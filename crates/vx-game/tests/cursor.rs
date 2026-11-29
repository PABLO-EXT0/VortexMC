//! test_home_media.py::test_cursor_reports_per_system: one reader, picked lazily; no reader means "not supported".

use serde_json::json;
use vx_game::cursor_pos::CursorPosition;

#[test]
fn cursor_reports_per_system() {
    let some = CursorPosition::with(|| Some(Box::new(|| Some((5, 6)))));
    assert_eq!(some.support(), json!({"supported": true}));
    assert_eq!(some.read(), json!({"x": 5, "y": 6}));
    let none = CursorPosition::with(|| None); // Wayland and macOS: no safe unprivileged way
    assert_eq!(none.support(), json!({"supported": false}));
    assert!(none.read().is_null());
    let gone = CursorPosition::with(|| Some(Box::new(|| None))); // the X connection went away
    assert!(gone.support()["supported"] == true && gone.read().is_null());
}
