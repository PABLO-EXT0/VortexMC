//! cursor_pos.py behaviour: lazily picked reader, "unsupported" only where nothing can read the cursor.
use serde_json::json;
use vx_game::cursor_pos::CursorPosition;

#[test]
fn a_reader_gives_the_position_and_no_reader_is_unsupported() {
    let c = CursorPosition::with(|| Some(Box::new(|| Some((12, -3)))));
    assert_eq!(c.support(), json!({"supported": true}));
    assert_eq!(c.read(), json!({"x": 12, "y": -3}));
    let none = CursorPosition::with(|| None);
    assert_eq!(none.support(), json!({"supported": false}));
    assert!(none.read().is_null());
    let gone = CursorPosition::with(|| Some(Box::new(|| None))); // the X connection went away
    assert!(gone.read().is_null());
}

#[test]
fn the_platform_reader_never_crashes() {
    // Wayland and macOS: unsupported; X11 or Windows: a position. Either way the call must answer.
    let c = CursorPosition::default();
    let s = c.support();
    assert!(s["supported"].is_boolean());
    if s["supported"] == true {
        assert!(c.read().is_object() || c.read().is_null())
    } else {
        assert!(c.read().is_null())
    }
}
