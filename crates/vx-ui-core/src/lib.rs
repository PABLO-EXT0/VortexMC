//! UI navigation and event-loop helpers.
pub mod host;
pub mod single;
use std::sync::Arc;
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Route {
    Home,
    Discover,
    Instances,
    Skin,
    Accounts,
    Horizon,
    Settings,
}
impl Default for Route {
    fn default() -> Self {
        Self::Home
    }
}
impl Route {
    pub const ALL: [Self; 7] = [
        Self::Home,
        Self::Discover,
        Self::Instances,
        Self::Skin,
        Self::Accounts,
        Self::Horizon,
        Self::Settings,
    ];
    pub fn id(self) -> &'static str {
        match self {
            Self::Home => "home",
            Self::Discover => "discover",
            Self::Instances => "instances",
            Self::Skin => "skin",
            Self::Accounts => "accounts",
            Self::Horizon => "horizon",
            Self::Settings => "settings",
        }
    }
    pub fn title(self) -> &'static str {
        match self {
            Self::Home => "Home",
            Self::Discover => "Discover",
            Self::Instances => "Instances",
            Self::Skin => "Skin",
            Self::Accounts => "Accounts",
            Self::Horizon => "Horizon",
            Self::Settings => "Settings",
        }
    }
}
#[derive(Default)]
pub struct Router {
    current: Route,
}
impl Router {
    pub fn current(&self) -> Route {
        self.current
    }
    pub fn go(&mut self, route: Route) {
        self.current = route;
    }
}
/// Deliver a worker result to Slint's UI thread.
pub fn upgrade_in_event_loop<T: slint::ComponentHandle + 'static>(
    weak: slint::Weak<T>,
    f: impl FnOnce(T) + 'static,
) {
    let _ = slint::invoke_from_event_loop(move || {
        if let Some(ui) = weak.upgrade() {
            f(ui)
        }
    });
}
