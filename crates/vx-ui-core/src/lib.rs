//! UI navigation and event-loop helpers.
pub mod age;
pub mod host;
pub mod image_file;
pub mod imgcache;
pub mod play;
pub mod single;

/// A route name is intentionally open-ended so page crates do not need to modify shared navigation code.
#[derive(Default)]
pub struct Router {
    current: String,
}

impl Router {
    pub fn new() -> Self {
        Self {
            current: "home".into(),
        }
    }

    pub fn current(&self) -> &str {
        if self.current.is_empty() {
            "home"
        } else {
            &self.current
        }
    }

    pub fn go(&mut self, route: impl Into<String>) {
        self.current = route.into();
    }
}

/// Deliver a worker result to Slint's UI thread.
pub fn upgrade_in_event_loop<T: slint::ComponentHandle + 'static>(
    weak: slint::Weak<T>,
    f: impl FnOnce(T) + Send + 'static,
) {
    let _ = slint::invoke_from_event_loop(move || {
        if let Some(ui) = weak.upgrade() {
            f(ui)
        }
    });
}
