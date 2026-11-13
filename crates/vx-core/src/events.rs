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

/// Dropping it does nothing; call `unsubscribe` to stop receiving.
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
