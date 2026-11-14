//! cursor_pos.py: where the cursor is on the screen, for the optional "Track cursor outside window".
//! Windows: GetCursorPos. X11: libX11 loaded at run time (like Python's optional python-xlib, it is not a link-time
//! dependency: without it, or without an X server, the feature reports itself unavailable). Wayland and macOS: there is no
//! safe unprivileged way, so the feature reports itself unavailable and the setting stays hidden.

use std::sync::OnceLock;

type Reader = Box<dyn Fn() -> Option<(i32, i32)> + Send + Sync>;

#[cfg(windows)]
fn platform_reader() -> Option<Reader> {
    #[repr(C)]
    struct Point {
        x: i32,
        y: i32,
    }
    extern "system" {
        fn GetCursorPos(p: *mut Point) -> i32;
    }
    Some(Box::new(|| {
        let mut p = Point { x: 0, y: 0 };
        // SAFETY: `p` is a valid out-pointer for the duration of the call
        (unsafe { GetCursorPos(&mut p) } != 0).then_some((p.x, p.y))
    }))
}

#[cfg(all(unix, not(target_os = "macos")))]
fn platform_reader() -> Option<Reader> {
    use std::ffi::{c_char, c_int, c_uint, c_ulong, c_void, CString};
    if std::env::var_os("WAYLAND_DISPLAY").is_some() || std::env::var_os("DISPLAY").is_none() {
        return None;
    }
    // SAFETY: plain dlopen/dlsym of libX11's documented C API; every symbol is checked for null before use
    unsafe {
        let name = CString::new("libX11.so.6").unwrap();
        let lib = libc::dlopen(name.as_ptr(), libc::RTLD_NOW);
        if lib.is_null() {
            return None;
        }
        let sym = |n: &str| {
            let c = CString::new(n).unwrap();
            libc::dlsym(lib, c.as_ptr())
        };
        let (open, root_of, query) = (
            sym("XOpenDisplay"),
            sym("XDefaultRootWindow"),
            sym("XQueryPointer"),
        );
        if open.is_null() || root_of.is_null() || query.is_null() {
            return None;
        }
        type Open = unsafe extern "C" fn(*const c_char) -> *mut c_void;
        type Root = unsafe extern "C" fn(*mut c_void) -> c_ulong;
        type Query = unsafe extern "C" fn(
            *mut c_void,
            c_ulong,
            *mut c_ulong,
            *mut c_ulong,
            *mut c_int,
            *mut c_int,
            *mut c_int,
            *mut c_int,
            *mut c_uint,
        ) -> c_int;
        let display = std::mem::transmute::<*mut c_void, Open>(open)(std::ptr::null());
        if display.is_null() {
            return None;
        }
        let root = std::mem::transmute::<*mut c_void, Root>(root_of)(display);
        let query: Query = std::mem::transmute::<*mut c_void, Query>(query);
        struct Handle(*mut c_void);
        // SAFETY: the display is only used behind the mutex below, one call at a time
        unsafe impl Send for Handle {}
        unsafe impl Sync for Handle {}
        let d = std::sync::Mutex::new(Handle(display));
        Some(Box::new(move || {
            let g = d.lock().unwrap();
            let (mut r, mut c, mut rx, mut ry, mut wx, mut wy, mut mask) = (0, 0, 0, 0, 0, 0, 0);
            // all out-pointers are valid locals; the display stays open for the whole run (inside the unsafe block above)
            let ok = query(
                g.0, root, &mut r, &mut c, &mut rx, &mut ry, &mut wx, &mut wy, &mut mask,
            );
            (ok != 0).then_some((rx, ry))
        }))
    }
}

#[cfg(target_os = "macos")]
fn platform_reader() -> Option<Reader> {
    None
}

/// One reader for the run, picked lazily: probing X opens a connection, and most players never turn this on.
pub struct CursorPosition {
    reader: OnceLock<Option<Reader>>,
    pick: fn() -> Option<Reader>,
}

impl Default for CursorPosition {
    fn default() -> Self {
        Self {
            reader: OnceLock::new(),
            pick: platform_reader,
        }
    }
}

impl CursorPosition {
    /// For tests: a reader chosen by the caller (`None` = unsupported)
    pub fn with(pick: fn() -> Option<Reader>) -> Self {
        Self {
            reader: OnceLock::new(),
            pick,
        }
    }

    fn get(&self) -> Option<&Reader> {
        self.reader.get_or_init(self.pick).as_ref()
    }

    pub fn support(&self) -> serde_json::Value {
        serde_json::json!({"supported": self.get().is_some()})
    }

    pub fn read(&self) -> serde_json::Value {
        match self.get().and_then(|r| r()) {
            Some((x, y)) => serde_json::json!({"x": x, "y": y}),
            None => serde_json::Value::Null,
        }
    }
}
