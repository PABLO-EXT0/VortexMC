//! Thread-safe pub/sub (core/events.py). The shell subscribes one sink that forwards events to the UI.

use serde_json::Value;
use std::sync::{Arc, Mutex};

pub type Handler = Arc<dyn Fn(&str, &Value) + Send + Sync>;
type Sub = (u64, Option<String>, Handler);

#[derive(Default, Clone)]
pub struct EventBus {
    subs: Arc<Mutex<Vec<Sub>>>,
    next: Arc<std::sync::atomic::AtomicU64>,
}

/// Dropping it keeps the handler subscribed (long-lived listeners rely on this). Call `unsubscribe` to stop
/// receiving at once, or `guard` to get a `SubscriptionGuard` that unsubscribes when dropped.
pub struct Subscription {
    bus: EventBus,
    id: u64,
}

impl Subscription {
    pub fn unsubscribe(self) {
        self.bus
            .subs
            .lock()
            .unwrap()
            .retain(|(i, _, _)| *i != self.id);
    }

    /// Turns this subscription into an RAII guard that unsubscribes when dropped.
    pub fn guard(self) -> SubscriptionGuard {
        SubscriptionGuard(Some(self))
    }
}

/// Unsubscribes when dropped. Get one with `Subscription::guard`.
#[must_use = "dropping the guard unsubscribes at once"]
pub struct SubscriptionGuard(Option<Subscription>);

impl Drop for SubscriptionGuard {
    fn drop(&mut self) {
        if let Some(s) = self.0.take() {
            s.unsubscribe();
        }
    }
}

impl EventBus {
    pub fn new() -> Self {
        Self::default()
    }

    /// Subscribe to one event name, or to all events when `name` is None.
    pub fn subscribe(
        &self,
        handler: impl Fn(&str, &Value) + Send + Sync + 'static,
        name: Option<&str>,
    ) -> Subscription {
        let id = self.next.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        self.subs
            .lock()
            .unwrap()
            .push((id, name.map(String::from), Arc::new(handler)));
        Subscription {
            bus: self.clone(),
            id,
        }
    }

    /// A broken listener never breaks the emitter.
    pub fn emit(&self, name: &str, data: Value) {
        let targets: Vec<Handler> = self
            .subs
            .lock()
            .unwrap()
            .iter()
            .filter(|(_, n, _)| n.as_deref().is_none_or(|n| n == name))
            .map(|(_, _, h)| h.clone())
            .collect();
        for h in targets {
            if std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| h(name, &data))).is_err() {
                tracing::error!("Event handler failed for {name:?}");
            }
        }
    }
}

#[cfg(test)]
mod subscription_guard_tests {
    use super::*;
    use std::sync::atomic::{AtomicUsize, Ordering};

    fn count_after_emit(bus: &EventBus, hits: &Arc<AtomicUsize>) -> usize {
        bus.emit("task", Value::Null);
        hits.load(Ordering::SeqCst)
    }

    #[test]
    fn dropped_guard_stops_delivery() {
        let bus = EventBus::new();
        let hits = Arc::new(AtomicUsize::new(0));
        let h = hits.clone();
        let guard = bus
            .subscribe(
                move |_, _| {
                    h.fetch_add(1, Ordering::SeqCst);
                },
                Some("task"),
            )
            .guard();
        assert_eq!(count_after_emit(&bus, &hits), 1);
        drop(guard);
        assert_eq!(count_after_emit(&bus, &hits), 1);
    }

    #[test]
    fn dropped_plain_subscription_keeps_delivery() {
        let bus = EventBus::new();
        let hits = Arc::new(AtomicUsize::new(0));
        let h = hits.clone();
        let sub = bus.subscribe(
            move |_, _| {
                h.fetch_add(1, Ordering::SeqCst);
            },
            Some("task"),
        );
        drop(sub);
        assert_eq!(count_after_emit(&bus, &hits), 1);
        assert_eq!(count_after_emit(&bus, &hits), 2);
    }
}
