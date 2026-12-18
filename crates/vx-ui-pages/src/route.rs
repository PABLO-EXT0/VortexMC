//! Fans one `Nav.route-changed` event out to every page that wants it. Slint keeps only
//! the last handler set on a callback, so the shell registers a single handler that runs these.

/// A page's reaction to a route change; it gets the route the user just moved to.
pub(crate) type RouteHook = Box<dyn Fn(&str)>;

#[derive(Default)]
pub(crate) struct RouteDispatch {
    hooks: Vec<RouteHook>,
}

impl RouteDispatch {
    pub(crate) fn add(&mut self, hook: impl Fn(&str) + 'static) {
        self.hooks.push(Box::new(hook));
    }

    /// Runs every hook in the order they were added.
    pub(crate) fn dispatch(&self, route: &str) {
        for hook in &self.hooks {
            hook(route);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::RouteDispatch;
    use std::cell::RefCell;
    use std::rc::Rc;

    #[test]
    fn every_hook_runs_in_order_with_the_route() {
        let seen = Rc::new(RefCell::new(Vec::new()));
        let mut d = RouteDispatch::default();
        for tag in ["home", "instances", "horizon"] {
            let seen = seen.clone();
            d.add(move |route| seen.borrow_mut().push(format!("{tag}:{route}")));
        }
        d.dispatch("instances");
        assert_eq!(
            *seen.borrow(),
            ["home:instances", "instances:instances", "horizon:instances"]
        );
    }

    #[test]
    fn dispatch_with_no_hooks_does_nothing() {
        RouteDispatch::default().dispatch("home");
    }
}
