//! Native JSON bridge client with worker-thread call helpers.
//! api.js as a native client: the same envelope (`{ok, data}` or `{ok:false, error}`), the same error codes
//! (`missing`, `bad_response`), the same events. Calls reach the handler registry in-process; the registry's
//! handlers use `vx_net::net::block_on`, so a call must run on a plain `std` thread, never on the UI thread and
//! never inside a tokio runtime. `spawn` does exactly that.

pub mod i18n;

use crate::i18n;
use serde_json::{json, Value};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use vx_core::events::{EventBus, Subscription};

/// `dispatch::dispatch(&registry, name, args)` supplied by the shell.
pub type CallFn = Arc<dyn Fn(&str, Vec<Value>) -> Value + Send + Sync>;

#[derive(Debug, Clone, PartialEq)]
pub struct ApiError {
    pub code: String,
    pub message: String,
    pub details: Value,
}

impl ApiError {
    fn new(code: &str, message: String) -> Self {
        Self {
            code: code.into(),
            message,
            details: json!({}),
        }
    }
}

impl std::fmt::Display for ApiError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.message)
    }
}

/// api.js `call`: unwrap the envelope or turn it into an `ApiError`.
pub fn unwrap_envelope(name: &str, res: Value) -> Result<Value, ApiError> {
    let Some(ok) = res.get("ok").and_then(Value::as_bool) else {
        return Err(ApiError::new(
            "bad_response",
            i18n::t_with("api.bad_response_from_name", &[("name", name)]),
        ));
    };
    if ok {
        return Ok(res.get("data").cloned().unwrap_or(Value::Null));
    }
    let e = &res["error"];
    Err(ApiError {
        code: e["code"]
            .as_str()
            .filter(|s| !s.is_empty())
            .unwrap_or("error")
            .into(),
        message: e["message"]
            .as_str()
            .filter(|s| !s.is_empty())
            .map(String::from)
            .unwrap_or_else(|| i18n::t("api.unknown_error")),
        details: if e["details"].is_object() {
            e["details"].clone()
        } else {
            json!({})
        },
    })
}

#[derive(Clone)]
pub struct Bridge {
    call: CallFn,
    bus: Arc<EventBus>,
    methods: Arc<Vec<String>>,
    restarting: Arc<AtomicBool>,
}

impl Bridge {
    /// `methods`: the registered names (the shim defines exactly these). An unknown name is the `missing` error
    /// without reaching the registry.
    pub fn new(call: CallFn, bus: Arc<EventBus>, methods: Vec<String>) -> Self {
        Self {
            call,
            bus,
            methods: Arc::new(methods),
            restarting: Arc::new(AtomicBool::new(false)),
        }
    }

    /// Blocking. Only from a plain thread.
    pub fn call(&self, name: &str, args: Vec<Value>) -> Result<Value, ApiError> {
        if !self.methods.is_empty() && !self.methods.iter().any(|m| m == name) {
            return Err(ApiError::new(
                "missing",
                i18n::t_with(
                    "api.backend_method_name_is_not_available",
                    &[("name", name)],
                ),
            ));
        }
        let args = args.into_iter().map(whole_numbers).collect();
        let out = unwrap_envelope(name, (self.call)(name, args));
        if name == "restart_app" && out.is_ok() {
            self.restarting.store(true, Ordering::SeqCst); // the single-instance listener now answers "leaving"
        }
        out
    }

    /// `restart_app` succeeded: a new copy is starting and this one quits shortly.
    pub fn restarting(&self) -> Arc<AtomicBool> {
        self.restarting.clone()
    }

    /// Run a call on its own std thread (like pywebview: one worker per call) and hand the result to `done`.
    pub fn spawn(
        &self,
        name: &str,
        args: Vec<Value>,
        done: impl FnOnce(Result<Value, ApiError>) + Send + 'static,
    ) {
        let (me, name) = (self.clone(), name.to_string());
        let spawned = std::thread::Builder::new()
            .name(format!("vx-call-{name}"))
            .spawn({
                let name = name.clone();
                move || done(me.call(&name, args))
            });
        if let Err(e) = spawned {
            tracing::error!("could not start a worker for {name}: {e}");
        }
    }

    /// Subscribe to one backend event (`__vx_emit(name, data)` in the webview).
    pub fn on(&self, name: &str, f: impl Fn(&Value) + Send + Sync + 'static) -> Subscription {
        self.bus.subscribe(move |_, data| f(data), Some(name))
    }

    pub fn bus(&self) -> &Arc<EventBus> {
        &self.bus
    }
}

/// A whole number travels as an integer, as it did from the web page (`JSON.stringify(4096.0)` is `4096`). The
/// backend refuses `4096.0` where it wants a whole number, and sliders hold floats.
fn whole_numbers(v: Value) -> Value {
    match v {
        Value::Number(n) => match n.as_f64().filter(|_| n.is_f64()) {
            // beyond 2^53 a float no longer names one integer
            Some(f) if f.fract() == 0.0 && f.abs() <= 9_007_199_254_740_992.0 => {
                Value::from(f as i64)
            }
            _ => Value::Number(n),
        },
        Value::Array(a) => Value::Array(a.into_iter().map(whole_numbers).collect()),
        Value::Object(o) => {
            Value::Object(o.into_iter().map(|(k, v)| (k, whole_numbers(v))).collect())
        }
        other => other,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::mpsc;

    fn bridge(reply: Value) -> Bridge {
        Bridge::new(
            Arc::new(move |_, _| reply.clone()),
            Arc::new(EventBus::new()),
            vec!["app_info".into()],
        )
    }

    /// Creating an instance and changing its memory failed in the real window: the sliders sent 4096.0.
    #[test]
    fn whole_floats_reach_the_backend_as_integers() {
        let got = Arc::new(std::sync::Mutex::new(vec![]));
        let seen = got.clone();
        let b = Bridge::new(
            Arc::new(move |_, args| {
                *seen.lock().unwrap() = args;
                json!({"ok": true, "data": null})
            }),
            Arc::new(EventBus::new()),
            vec![],
        );
        b.call(
            "create_instance",
            vec![
                json!({"memory_mb": 4096.0, "ui_scale": 1.25, "list": [2.0, -3.0, 0.5]}),
                json!(7.0),
            ],
        )
        .unwrap();
        let args = got.lock().unwrap().clone();
        assert_eq!(
            args,
            [
                json!({"memory_mb": 4096, "ui_scale": 1.25, "list": [2, -3, 0.5]}),
                json!(7)
            ]
        );
        assert!(args[0]["memory_mb"].is_i64() && args[1].is_i64());
    }

    #[test]
    fn unwraps_data() {
        assert_eq!(
            bridge(json!({"ok": true, "data": {"a": 1}}))
                .call("app_info", vec![])
                .unwrap(),
            json!({"a": 1})
        );
    }

    #[test]
    fn error_keeps_code_message_details() {
        let e = bridge(json!({"ok": false, "error": {"code": "validation", "message": "bad", "details": {"k": 1}}}))
            .call("app_info", vec![])
            .unwrap_err();
        assert_eq!(
            (e.code.as_str(), e.message.as_str(), e.details),
            ("validation", "bad", json!({"k": 1}))
        );
    }

    #[test]
    fn empty_error_falls_back() {
        let e = bridge(json!({"ok": false, "error": {}}))
            .call("app_info", vec![])
            .unwrap_err();
        assert_eq!(
            (e.code.as_str(), e.message.as_str()),
            ("error", "Unknown error")
        );
    }

    #[test]
    fn bad_envelope_and_missing_method() {
        let e = bridge(json!("nope")).call("app_info", vec![]).unwrap_err();
        assert_eq!(
            (e.code.as_str(), e.message.as_str()),
            ("bad_response", "Bad response from \"app_info\"")
        );
        let e = bridge(json!({"ok": true}))
            .call("nosuch", vec![])
            .unwrap_err();
        assert_eq!(
            (e.code.as_str(), e.message.as_str()),
            ("missing", "Backend method \"nosuch\" is not available")
        );
    }

    #[test]
    fn restart_marks_the_copy_as_leaving() {
        let b = bridge(json!({"ok": true, "data": true}));
        assert!(!b.restarting().load(Ordering::SeqCst));
        let b = Bridge::new(
            Arc::new(|_, _| json!({"ok": true, "data": true})),
            Arc::new(EventBus::new()),
            vec![],
        );
        b.call("get_config", vec![]).unwrap();
        assert!(!b.restarting().load(Ordering::SeqCst));
        b.call("restart_app", vec![]).unwrap();
        assert!(b.restarting().load(Ordering::SeqCst));
    }

    #[test]
    fn spawn_runs_off_the_calling_thread_and_events_arrive() {
        let b = bridge(json!({"ok": true, "data": 7}));
        let (tx, rx) = mpsc::channel();
        let me = std::thread::current().id();
        b.spawn("app_info", vec![], move |r| {
            tx.send((r, std::thread::current().id())).unwrap()
        });
        let (r, tid) = rx.recv().unwrap();
        assert_eq!(r.unwrap(), json!(7));
        assert_ne!(tid, me);
        let (tx, rx) = mpsc::channel();
        let sub = b.on("task", move |d| tx.send(d.clone()).unwrap());
        b.bus().emit("accounts", json!(1));
        b.bus().emit("task", json!({"id": "t"}));
        assert_eq!(rx.recv().unwrap(), json!({"id": "t"}));
        sub.unsubscribe();
        assert!(rx.try_recv().is_err());
    }
}
