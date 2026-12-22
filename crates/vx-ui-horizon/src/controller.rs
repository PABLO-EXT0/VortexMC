use crate::{from_bridge_data, HorizonViewModel};
use serde_json::{json, Value};
use std::sync::{Arc, Mutex};
use vx_core::events::Subscription;
use vx_ui_bridge::{ApiError, Bridge};

/// A task's error: a plain string, or an object with a message; "" when there is none.
fn task_error(v: &Value) -> String {
    v.as_str()
        .or_else(|| v["message"].as_str())
        .unwrap_or("")
        .trim()
        .to_owned()
}

/// Blocking bridge reads for the Horizon page; call only off the UI thread.
fn fetch(bridge: &Bridge) -> Result<HorizonViewModel, ApiError> {
    let status = bridge.call("horizon_status", vec![])?;
    let setup = bridge.call("horizon_setup_status", vec![])?;
    let instances = bridge.call("list_instances", vec![])?;
    let storage = bridge.call("get_storage_usage", vec![])?;
    // The server line is secondary: a failed status read shows "Stopped" rather than hiding the whole page.
    let server = bridge
        .call("horizon_server_status", vec![])
        .unwrap_or(serde_json::Value::Null);
    let mut vm = from_bridge_data(&status, &setup, &instances, &storage);
    vm.server = crate::view_model::server_panel(&server);
    Ok(vm)
}

/// Performs all blocking bridge work away from the UI thread.
#[derive(Clone)]
pub struct Controller {
    bridge: Bridge,
}

impl Controller {
    pub fn new(bridge: Bridge) -> Self {
        Self { bridge }
    }

    pub fn refresh(&self, done: impl FnOnce(Result<HorizonViewModel, ApiError>) + Send + 'static) {
        // The callback waits in a slot so a failed spawn can still answer it; otherwise the page would load forever.
        let slot = Arc::new(Mutex::new(Some(done)));
        let worker = slot.clone();
        let bridge = self.bridge.clone();
        let spawned = std::thread::Builder::new()
            .name("vx-horizon-view".into())
            .spawn(move || {
                let done = worker.lock().ok().and_then(|mut s| s.take());
                if let Some(done) = done {
                    done(fetch(&bridge));
                }
            });
        if spawned.is_err() {
            let done = slot.lock().ok().and_then(|mut s| s.take());
            if let Some(done) = done {
                done(Err(ApiError {
                    code: "spawn_failed".into(),
                    message: "Could not start the Horizon page refresh. Try again.".into(),
                    details: serde_json::Value::Null,
                }));
            }
        }
    }

    /// Load a cover image from the live instance path on the UI thread before assigning it to Slint.
    pub fn load_cover_image(path: &str) -> Option<slint::Image> {
        if path.is_empty() {
            return None;
        }
        vx_ui_skin::cover::cover_image(path, vx_ui_skin::cover::HORIZON_COVER)
    }

    /// Refresh the model and deliver it on Slint's event loop before changing UI properties.
    pub fn refresh_in_event_loop<T>(
        &self,
        weak: slint::Weak<T>,
        done: impl FnOnce(T, Result<HorizonViewModel, ApiError>) + Send + 'static,
    ) where
        T: slint::ComponentHandle + 'static,
    {
        self.refresh(move |result| {
            vx_ui_core::upgrade_in_event_loop(weak, move |ui| done(ui, result));
        });
    }

    /// Re-reads only the dedicated server's state: the cheap call the page polls (BE-HZN-08). Unlike `refresh`,
    /// it never walks the disk or lists instances.
    pub fn refresh_server(
        &self,
        done: impl FnOnce(Result<crate::ServerPanel, ApiError>) + Send + 'static,
    ) {
        self.bridge
            .spawn("horizon_server_status", vec![], move |result| {
                done(result.map(|v| crate::view_model::server_panel(&v)));
            });
    }

    pub fn server_start(&self, done: impl FnOnce(Result<Value, ApiError>) + Send + 'static) {
        self.bridge.spawn("horizon_server_start", vec![], done);
    }

    pub fn server_stop(&self, done: impl FnOnce(Result<Value, ApiError>) + Send + 'static) {
        self.bridge.spawn("horizon_server_stop", vec![], done);
    }

    /// Saves the dedicated server setup (`eula`, `world`, `port`, `offline`) and returns the status JSON.
    pub fn server_setup(
        &self,
        spec: Value,
        done: impl FnOnce(Result<Value, ApiError>) + Send + 'static,
    ) {
        self.bridge.spawn("horizon_server_setup", vec![spec], done);
    }

    /// The last 200 server log lines.
    pub fn server_logs(&self, done: impl FnOnce(Result<Value, ApiError>) + Send + 'static) {
        self.bridge.spawn("horizon_server_logs", vec![], done);
    }

    /// Sends one command to the running server; the reply is a string.
    pub fn server_command(
        &self,
        text: String,
        done: impl FnOnce(Result<Value, ApiError>) + Send + 'static,
    ) {
        self.bridge
            .spawn("horizon_server_command", vec![json!(text)], done);
    }

    pub fn check_update(&self, done: impl FnOnce(Result<Value, ApiError>) + Send + 'static) {
        self.bridge.spawn("horizon_check_update", vec![], done);
    }

    pub fn install(&self, done: impl FnOnce(Result<Value, ApiError>) + Send + 'static) {
        self.bridge.spawn("horizon_install", vec![], done);
    }

    pub fn prepare(
        &self,
        build_id: Option<String>,
        done: impl FnOnce(Result<Value, ApiError>) + Send + 'static,
    ) {
        self.bridge.spawn(
            "horizon_prepare",
            // "" means the newest build; the bridge rejects null (UI-HSS-02)
            vec![Value::String(build_id.unwrap_or_default())],
            done,
        );
    }

    /// Makes `build_id` the build the instance runs on: a task that prepares it (horizon_use_build).
    pub fn use_build(
        &self,
        instance_id: String,
        build_id: String,
        done: impl FnOnce(Result<Value, ApiError>) + Send + 'static,
    ) {
        self.bridge.spawn(
            "horizon_use_build",
            vec![json!(instance_id), json!(build_id)],
            done,
        );
    }

    pub fn remove_build(
        &self,
        build_id: String,
        done: impl FnOnce(Result<Value, ApiError>) + Send + 'static,
    ) {
        self.bridge
            .spawn("horizon_remove_build", vec![json!(build_id)], done);
    }

    /// Keep the returned subscription alive while rendering progress for a task id returned by install/prepare.
    pub fn on_task(
        &self,
        task_id: String,
        on_update: impl Fn(Value) + Send + Sync + 'static,
    ) -> Subscription {
        self.bridge.on("task", move |event| {
            if event["id"].as_str() == Some(task_id.as_str()) {
                on_update(event.clone());
            }
        })
    }

    /// Subscribe to a task and deliver each matching update on Slint's event loop.
    pub fn on_task_in_event_loop<T>(
        &self,
        weak: slint::Weak<T>,
        task_id: String,
        on_update: impl Fn(T, Value) + Send + Sync + 'static,
    ) -> Subscription
    where
        T: slint::ComponentHandle + 'static,
    {
        let callback: Arc<dyn Fn(T, Value) + Send + Sync> = Arc::new(on_update);
        self.on_task(task_id, move |event| {
            let weak = weak.clone();
            let callback = callback.clone();
            vx_ui_core::upgrade_in_event_loop(weak, move |ui| callback(ui, event));
        })
    }

    /// Runs `on_end` once when the task stops, with whether it finished (`done`) and its error text ("" when none).
    /// The bus does not replay events, so a task that stopped before the subscription existed is caught by checking
    /// `list_tasks` once as well (BE-UI-06).
    pub fn on_task_end<T>(
        &self,
        weak: slint::Weak<T>,
        task_id: String,
        on_end: impl Fn(T, bool, String) + Send + Sync + 'static,
    ) -> Subscription
    where
        T: slint::ComponentHandle + 'static,
    {
        let on_end: Arc<dyn Fn(T, bool, String) + Send + Sync> = Arc::new(on_end);
        let fired = Arc::new(std::sync::atomic::AtomicBool::new(false));
        let ended = |state: Option<&str>| matches!(state, Some("done" | "error" | "cancelled"));
        let (end_sub, fired_sub) = (on_end.clone(), fired.clone());
        let sub = self.on_task_in_event_loop(weak.clone(), task_id.clone(), move |ui, event| {
            if ended(event["state"].as_str())
                && !fired_sub.swap(true, std::sync::atomic::Ordering::SeqCst)
            {
                let done = event["state"].as_str() == Some("done");
                end_sub(ui, done, task_error(&event["error"]));
            }
        });
        let (w_list, end_list) = (weak, on_end);
        self.bridge.spawn("list_tasks", vec![], move |result| {
            let Ok(list) = result else { return };
            let stopped =
                list.as_array().into_iter().flatten().find(|t| {
                    t["id"].as_str() == Some(task_id.as_str()) && ended(t["state"].as_str())
                });
            if let Some(t) = stopped {
                let done = t["state"].as_str() == Some("done");
                let error = task_error(&t["error"]);
                if !fired.swap(true, std::sync::atomic::Ordering::SeqCst) {
                    vx_ui_core::upgrade_in_event_loop(w_list, move |ui| end_list(ui, done, error));
                }
            }
        });
        sub
    }
}
