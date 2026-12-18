//! "Start on: Last page" (Settings > Home & startup). Every top-level page the user opens is remembered in
//! `launcher.last_route`; at launch, with `launcher.start_on` = "last", that page opens instead of Home.
use super::route::RouteDispatch;
use serde_json::{json, Value};
use std::cell::RefCell;
use std::rc::Rc;
use vx_core::config::LAST_ROUTES;
use vx_ui_bridge::Bridge;

/// The page a launch should open, from the config. `None` means Home (the default).
pub fn startup_route(config: &Value) -> Option<String> {
    if config["launcher"]["start_on"].as_str() != Some("last") {
        return None;
    }
    let route = config["launcher"]["last_route"].as_str()?;
    (route != "home" && LAST_ROUTES.contains(&route)).then(|| route.to_owned())
}

/// The remembered page as stored (Home when unset).
pub fn saved_route(config: &Value) -> String {
    config["launcher"]["last_route"]
        .as_str()
        .filter(|r| LAST_ROUTES.contains(r))
        .unwrap_or("home")
        .to_owned()
}

/// Remembers each top-level page the user moves to. Only a change is written, so a page reopened by
/// `startup_route` does not cause a write, and panels, dialogs and the instance detail page are skipped.
pub fn remember(bridge: &Bridge, saved: String, routes: &mut RouteDispatch) {
    let last = Rc::new(RefCell::new(saved));
    let bridge = bridge.clone();
    routes.add(move |route| {
        if !LAST_ROUTES.contains(&route) || *last.borrow() == route {
            return;
        }
        *last.borrow_mut() = route.to_owned();
        bridge.spawn(
            "set_config",
            vec![json!({"launcher": {"last_route": route}})],
            |_| {},
        );
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn last_page_opens_only_when_chosen_and_known() {
        let last = json!({"launcher": {"start_on": "last", "last_route": "skin"}});
        assert_eq!(startup_route(&last).as_deref(), Some("skin"));
        let home = json!({"launcher": {"start_on": "home", "last_route": "skin"}});
        assert_eq!(startup_route(&home), None);
        let unknown = json!({"launcher": {"start_on": "last", "last_route": "instance"}});
        assert_eq!(startup_route(&unknown), None);
        let home_page = json!({"launcher": {"start_on": "last", "last_route": "home"}});
        assert_eq!(startup_route(&home_page), None);
        assert_eq!(startup_route(&Value::Null), None);
    }

    #[test]
    fn saved_route_falls_back_to_home() {
        assert_eq!(
            saved_route(&json!({"launcher": {"last_route": "horizon"}})),
            "horizon"
        );
        assert_eq!(
            saved_route(&json!({"launcher": {"last_route": "panel"}})),
            "home"
        );
        assert_eq!(saved_route(&Value::Null), "home");
    }
}
