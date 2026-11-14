//! prefetch.js: hovering or focusing a card or nav item for ~120 ms warms the metadata its page will need (never
//! files); leaving cancels. Targets carry `{"kind":..,"ref":{..}}`. Off in Lite mode and when Settings > Launcher >
//! Prefetch is off. A state machine with an injected clock: the shell feeds pointer/focus events and a timer tick.

use serde_json::{json, Value};

pub const DELAY_MS: u64 = 120;

#[derive(Debug, Clone, PartialEq)]
pub struct Spec {
    pub kind: String,
    pub r#ref: Value,
}

/// The JS `spec(el)`: valid JSON with a string kind and an object ref.
pub fn parse_spec(raw: &str) -> Option<Spec> {
    let v: Value = serde_json::from_str(raw).ok()?;
    let kind = v["kind"].as_str()?.to_string();
    v["ref"].is_object().then(|| Spec {
        kind,
        r#ref: v["ref"].clone(),
    })
}

/// `config.ui.lite` off and `config.launcher.prefetch` not false.
pub fn enabled(config: Option<&Value>) -> bool {
    config.is_some_and(|c| {
        !c["ui"]["lite"].as_bool().unwrap_or(false) && c["launcher"]["prefetch"] != json!(false)
    })
}

#[derive(Debug, PartialEq)]
pub enum Action {
    /// `prefetch(kind, ref)` on the bridge.
    Prefetch(Spec),
    /// `cancel_prefetch(kind, ref)`.
    Cancel(Spec),
    /// kind "page": only the page's own module is warmed (nothing to do natively: pages are compiled in).
    WarmPage(String),
}

/// Send an `Action` to the backend (a refusal, such as Lite or a rate limit, is not an error to show).
pub fn run(bridge: &crate::bridge::Bridge, action: Action) {
    match action {
        Action::Prefetch(s) => bridge.spawn("prefetch", vec![json!(s.kind), s.r#ref], |_| {}),
        Action::Cancel(s) => bridge.spawn("cancel_prefetch", vec![json!(s.kind), s.r#ref], |_| {}),
        Action::WarmPage(_) => {} // pages are compiled in: nothing to load ahead of the click
    }
}

struct Active {
    target: u64,
    spec: Spec,
    due: u64,
    sent: bool,
}

#[derive(Default)]
pub struct Prefetch {
    active: Option<Active>,
}

impl Prefetch {
    /// Pointer over / focus in on `target` (an id the shell gives each element). Returns nothing yet: the request
    /// goes out from `tick` once the pointer has stayed.
    pub fn enter(
        &mut self,
        now: u64,
        target: u64,
        spec: Option<Spec>,
        enabled: bool,
    ) -> Option<Action> {
        if !enabled || self.active.as_ref().is_some_and(|a| a.target == target) {
            return None;
        }
        let spec = spec?;
        let cancelled = self.cancel();
        self.active = Some(Active {
            target,
            spec,
            due: now + DELAY_MS,
            sent: false,
        });
        cancelled
    }

    /// Leaving to a place inside the same target does not cancel (`relatedTarget` check done by the shell).
    pub fn leave(&mut self, inside_same_target: bool) -> Option<Action> {
        if self.active.is_none() || inside_same_target {
            return None;
        }
        self.cancel()
    }

    /// A click is going to happen anyway.
    pub fn pointer_down(&mut self) -> Option<Action> {
        self.cancel()
    }

    pub fn deadline(&self) -> Option<u64> {
        self.active.as_ref().filter(|a| !a.sent).map(|a| a.due)
    }

    pub fn tick(&mut self, now: u64) -> Option<Action> {
        let a = self.active.as_mut()?;
        if a.sent || now < a.due {
            return None;
        }
        a.sent = true;
        Some(if a.spec.kind == "page" {
            Action::WarmPage(a.spec.r#ref["path"].as_str().unwrap_or("").to_string())
        } else {
            Action::Prefetch(a.spec.clone())
        })
    }

    fn cancel(&mut self) -> Option<Action> {
        let a = self.active.take()?;
        (a.sent && a.spec.kind != "page").then_some(Action::Cancel(a.spec))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn spec(kind: &str) -> Option<Spec> {
        parse_spec(&format!(r#"{{"kind":"{kind}","ref":{{"id":"a"}}}}"#))
    }

    #[test]
    fn parse_and_enabled() {
        assert!(
            parse_spec("{").is_none()
                && parse_spec(r#"{"kind":1,"ref":{}}"#).is_none()
                && parse_spec(r#"{"kind":"x","ref":3}"#).is_none()
        );
        assert_eq!(spec("instance").unwrap().r#ref["id"], "a");
        assert!(!enabled(None));
        assert!(enabled(Some(
            &json!({"ui": {"lite": false}, "launcher": {}})
        )));
        assert!(!enabled(Some(
            &json!({"ui": {"lite": true}, "launcher": {}})
        )));
        assert!(!enabled(Some(
            &json!({"ui": {}, "launcher": {"prefetch": false}})
        )));
    }

    #[test]
    fn sends_after_the_delay_and_cancels_when_it_left() {
        let mut p = Prefetch::default();
        assert!(p.enter(0, 1, spec("discover"), true).is_none());
        assert_eq!(p.deadline(), Some(120));
        assert!(p.tick(119).is_none());
        assert!(matches!(p.tick(120), Some(Action::Prefetch(s)) if s.kind == "discover"));
        assert!(p.tick(500).is_none() && p.deadline().is_none());
        assert!(
            p.enter(600, 1, spec("discover"), true).is_none(),
            "same target is ignored"
        );
        assert!(matches!(p.leave(false), Some(Action::Cancel(_))));
        assert!(p.leave(false).is_none());
    }

    #[test]
    fn leaving_before_the_delay_sends_nothing_and_inside_moves_do_not_cancel() {
        let mut p = Prefetch::default();
        p.enter(0, 1, spec("instance"), true);
        assert!(p.leave(true).is_none());
        assert!(
            p.leave(false).is_none(),
            "nothing was sent, so nothing to cancel"
        );
        assert!(p.tick(1000).is_none());
        p.enter(0, 2, spec("instance"), true);
        p.tick(200);
        assert!(
            matches!(
                p.enter(300, 3, spec("instance"), true),
                Some(Action::Cancel(_))
            ),
            "moving to another card cancels the sent one"
        );
        assert!(p.pointer_down().is_none(), "not sent yet");
    }

    #[test]
    fn actions_reach_the_bridge_with_the_js_arguments() {
        use std::sync::{mpsc, Arc, Mutex};
        let (tx, rx) = mpsc::channel();
        let tx = Mutex::new(tx);
        let call: crate::bridge::CallFn = Arc::new(move |n, a| {
            tx.lock().unwrap().send((n.to_string(), a)).unwrap();
            json!({"ok": true, "data": null})
        });
        let b =
            crate::bridge::Bridge::new(call, Arc::new(vx_core::events::EventBus::new()), vec![]);
        run(&b, Action::Prefetch(spec("instance").unwrap()));
        assert_eq!(
            rx.recv().unwrap(),
            (
                "prefetch".to_string(),
                vec![json!("instance"), json!({"id": "a"})]
            )
        );
        run(&b, Action::Cancel(spec("discover").unwrap()));
        assert_eq!(
            rx.recv().unwrap(),
            (
                "cancel_prefetch".to_string(),
                vec![json!("discover"), json!({"id": "a"})]
            )
        );
        run(&b, Action::WarmPage("/x".into()));
        assert!(rx
            .recv_timeout(std::time::Duration::from_millis(100))
            .is_err());
    }

    #[test]
    fn page_kind_only_warms_and_disabled_does_nothing() {
        let mut p = Prefetch::default();
        p.enter(
            0,
            1,
            parse_spec(r#"{"kind":"page","ref":{"path":"/discover"}}"#),
            true,
        );
        assert_eq!(p.tick(120), Some(Action::WarmPage("/discover".into())));
        assert!(p.pointer_down().is_none(), "a page warm is never cancelled");
        assert!(p.enter(0, 9, spec("instance"), false).is_none() && p.deadline().is_none());
    }
}
