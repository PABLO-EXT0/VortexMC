//! store.js: a tiny reactive store. `set` takes an updater; subscribers see (new, previous); `select` fires only
//! when the selected value changes. Subscribers run outside the lock, so one may call `get`/`set`.

use serde_json::{Map, Value};
use std::collections::BTreeMap;
use std::sync::{Arc, Mutex, RwLock};

type Sub<S> = Arc<dyn Fn(&S, &S) + Send + Sync>;

pub struct Store<S> {
    state: RwLock<Arc<S>>,
    subs: Mutex<Vec<(u64, Sub<S>)>>,
    next: Mutex<u64>,
}

/// Dropping it keeps the subscription (like the JS closure); call `cancel` to stop.
pub struct Unsubscribe<S: 'static> {
    store: Arc<Store<S>>,
    id: u64,
}

impl<S: 'static> Unsubscribe<S> {
    pub fn cancel(self) {
        self.store
            .subs
            .lock()
            .unwrap()
            .retain(|(i, _)| *i != self.id);
    }
}

impl<S: Send + Sync + 'static> Store<S> {
    pub fn new(initial: S) -> Arc<Self> {
        Arc::new(Self {
            state: RwLock::new(Arc::new(initial)),
            subs: Mutex::new(Vec::new()),
            next: Mutex::new(0),
        })
    }

    pub fn get(&self) -> Arc<S> {
        self.state.read().unwrap().clone()
    }

    /// Replace the state with `f(current)` and tell every subscriber.
    pub fn set(&self, f: impl FnOnce(&S) -> S) {
        let (prev, next) = {
            let mut w = self.state.write().unwrap();
            let next = Arc::new(f(&w));
            (std::mem::replace(&mut *w, next.clone()), next)
        };
        let subs: Vec<Sub<S>> = self
            .subs
            .lock()
            .unwrap()
            .iter()
            .map(|(_, f)| f.clone())
            .collect();
        for f in subs {
            f(&next, &prev);
        }
    }

    pub fn subscribe(
        self: &Arc<Self>,
        f: impl Fn(&S, &S) + Send + Sync + 'static,
    ) -> Unsubscribe<S> {
        let id = {
            let mut n = self.next.lock().unwrap();
            *n += 1;
            *n
        };
        self.subs.lock().unwrap().push((id, Arc::new(f)));
        Unsubscribe {
            store: self.clone(),
            id,
        }
    }

    /// `cb(value)` only when `selector(state)` changes.
    pub fn select<T: PartialEq + Send + Sync + 'static>(
        self: &Arc<Self>,
        selector: impl Fn(&S) -> T + Send + Sync + 'static,
        cb: impl Fn(&T) + Send + Sync + 'static,
    ) -> Unsubscribe<S> {
        let last = Mutex::new(selector(&self.get()));
        self.subscribe(move |s, _| {
            let next = selector(s);
            let mut l = last.lock().unwrap();
            if *l != next {
                cb(&next);
                *l = next;
            }
        })
    }
}

/// store.js's initial state: info, config, tasks, games, health, accounts, notifications.
#[derive(Clone, Debug, PartialEq)]
pub struct AppState {
    pub info: Option<Value>,
    pub config: Option<Value>,
    pub tasks: BTreeMap<String, Value>,
    pub games: Map<String, Value>,
    pub health: Map<String, Value>,
    pub accounts: Value,
    pub notifications: Value,
}

impl Default for AppState {
    fn default() -> Self {
        Self {
            info: None,
            config: None,
            tasks: BTreeMap::new(),
            games: Map::new(),
            health: Map::new(),
            accounts: serde_json::json!({"accounts": [], "active": null}),
            notifications: serde_json::json!({"items": [], "unread": 0}),
        }
    }
}

impl AppState {
    /// `config.ui` (the look), or an empty object before boot.
    pub fn ui(&self) -> &Value {
        static NULL: Value = Value::Null;
        self.config.as_ref().map(|c| &c["ui"]).unwrap_or(&NULL)
    }
}

pub type AppStore = Arc<Store<AppState>>;

#[cfg(test)]
mod tests {
    use super::*;

    // Port of tests/test_js_store.py::test_store_behaviour.
    #[test]
    fn store_behaviour() {
        #[derive(Clone)]
        struct S {
            a: i32,
            tasks: BTreeMap<String, i32>,
        }
        let s = Store::new(S {
            a: 1,
            tasks: BTreeMap::new(),
        });
        let seen = Arc::new(Mutex::new(Vec::<String>::new()));
        let sel = Arc::new(Mutex::new(Vec::<usize>::new()));
        let sn = seen.clone();
        s.subscribe(move |n, _| sn.lock().unwrap().push(n.a.to_string()));
        let sl = sel.clone();
        s.select(
            |x| x.tasks.keys().cloned().collect::<Vec<_>>(),
            move |v| sl.lock().unwrap().push(v.len()),
        );
        s.set(|x| S { a: 2, ..x.clone() });
        s.set(|x| S {
            a: x.a + 1,
            ..x.clone()
        });
        s.set(|x| {
            let mut t = x.tasks.clone();
            t.insert("t".into(), 1);
            S {
                tasks: t,
                ..x.clone()
            }
        });
        let sn = seen.clone();
        let off = s.subscribe(move |_, _| sn.lock().unwrap().push("late".into()));
        off.cancel();
        s.set(|x| S { a: 9, ..x.clone() });
        assert_eq!(*seen.lock().unwrap(), ["2", "3", "3", "9"]);
        assert_eq!(*sel.lock().unwrap(), [1]);
        assert_eq!(s.get().a, 9);
    }

    #[test]
    fn subscriber_may_read_and_write() {
        let s = Store::new(AppState::default());
        let s2 = s.clone();
        s.subscribe(move |n, _| {
            if n.info.is_some() && n.config.is_none() {
                s2.set(|x| AppState {
                    config: Some(serde_json::json!({"ui": {}})),
                    ..x.clone()
                });
            }
        });
        s.set(|x| AppState {
            info: Some(serde_json::json!({})),
            ..x.clone()
        });
        assert!(s.get().config.is_some());
    }

    #[test]
    fn initial_state_matches_store_js() {
        let st = AppState::default();
        assert_eq!(
            st.accounts,
            serde_json::json!({"accounts": [], "active": null})
        );
        assert_eq!(
            st.notifications,
            serde_json::json!({"items": [], "unread": 0})
        );
        assert!(st.tasks.is_empty() && st.games.is_empty() && st.health.is_empty());
    }
}
