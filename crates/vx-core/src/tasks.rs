//! Background tasks with progress and cancellation (core/tasks.py). Every long operation runs through here.
//!
//! A task function runs on its own thread (blocking code is fine; async code can `Handle::block_on`). It reports with
//! `update` and checks `check_cancelled`; the manager emits `task` events with the same payload as Python's `to_dict`.

use crate::error::{VxError, VxResult};
use crate::events::EventBus;
use serde_json::{json, Value};
use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

pub const PROGRESS_INTERVAL: Duration = Duration::from_millis(100);
pub const MAX_FINISHED: usize = 20;

#[derive(Debug, Clone)]
struct State {
    state: &'static str,
    progress: Option<f64>,
    message: String,
    step: String,
    error: Option<String>,
    public: Value,
    finished: Option<f64>,
    cancel_mode: String,
    last_emit: Option<Instant>,
}

pub struct Task {
    pub id: String,
    pub name: String,
    pub cancellable: bool,
    pub started: f64,
    /// The instance whose files this task installs, downloads or updates (set by `start_instance`).
    pub instance_id: Option<String>,
    bus: EventBus,
    cancel: AtomicBool,
    st: Mutex<State>,
    result: Mutex<Option<Value>>,
}

impl Task {
    fn new(name: &str, bus: EventBus, cancellable: bool) -> Self {
        Self {
            id: uuid::Uuid::new_v4().simple().to_string()[..10].to_string(),
            name: name.to_string(),
            cancellable,
            started: crate::now(),
            instance_id: None,
            bus,
            cancel: AtomicBool::new(false),
            st: Mutex::new(State {
                state: "running",
                progress: None,
                message: String::new(),
                step: String::new(),
                error: None,
                public: Value::Null,
                finished: None,
                cancel_mode: String::new(),
                last_emit: None,
            }),
            result: Mutex::new(None),
        }
    }

    /// A task that is not run by a manager (tests, or work done inline that still reports progress).
    pub fn detached(name: &str, bus: EventBus) -> Arc<Task> {
        Arc::new(Task::new(name, bus, true))
    }

    pub fn update(&self, progress: Option<f64>, message: Option<&str>, step: Option<&str>) {
        let emit = {
            let mut s = self.st.lock().unwrap();
            if let Some(p) = progress {
                s.progress = Some(p.clamp(0.0, 1.0));
            }
            if let Some(m) = message {
                s.message = m.to_string();
            }
            let changed = step.is_some_and(|x| x != s.step);
            if changed {
                s.step = step.unwrap().to_string();
            }
            changed || s.last_emit.is_none_or(|t| t.elapsed() >= PROGRESS_INTERVAL)
        };
        if emit {
            self.emit();
        }
    }

    pub fn check_cancelled(&self) -> VxResult<()> {
        if self.cancelled() {
            Err(VxError::cancelled("Cancelled"))
        } else {
            Ok(())
        }
    }

    /// Ask this task to stop (what `TaskManager::cancel` does), for code that holds the task itself.
    pub fn request_cancel(&self, mode: &str) {
        self.st.lock().unwrap().cancel_mode = mode.to_string();
        self.cancel.store(true, Ordering::SeqCst);
    }

    pub fn progress(&self) -> Option<f64> {
        self.st.lock().unwrap().progress
    }

    pub fn message(&self) -> String {
        self.st.lock().unwrap().message.clone()
    }

    pub fn cancelled(&self) -> bool {
        self.cancel.load(Ordering::SeqCst)
    }

    /// "pause" when the person paused instead of cancelling (downloads keep their progress).
    pub fn cancel_mode(&self) -> String {
        self.st.lock().unwrap().cancel_mode.clone()
    }

    pub fn set_public(&self, v: Value) {
        self.st.lock().unwrap().public = v;
    }

    pub fn merge_public(&self, v: Value) {
        let mut s = self.st.lock().unwrap();
        if let (Some(dst), Some(src)) = (s.public.as_object_mut(), v.as_object()) {
            dst.extend(src.clone());
        } else {
            s.public = v;
        }
    }

    pub fn result(&self) -> Option<Value> {
        self.result.lock().unwrap().clone()
    }

    pub fn finished(&self) -> bool {
        self.st.lock().unwrap().finished.is_some()
    }

    pub fn state(&self) -> &'static str {
        self.st.lock().unwrap().state
    }

    fn emit(&self) {
        self.st.lock().unwrap().last_emit = Some(Instant::now());
        self.bus.emit("task", self.to_value());
    }

    fn finish(&self, state: &'static str, error: Option<String>) {
        {
            let mut s = self.st.lock().unwrap();
            s.state = state;
            s.error = error;
            s.finished = Some(crate::now());
            if state == "done" {
                s.progress = Some(1.0);
            }
        }
        self.emit();
    }

    pub fn to_value(&self) -> Value {
        let s = self.st.lock().unwrap();
        json!({"id": self.id, "name": self.name, "state": s.state, "progress": s.progress, "message": s.message,
               "step": s.step, "error": s.error, "cancellable": self.cancellable, "started": self.started,
               "finished": s.finished, "public": s.public})
    }
}

/// One stage of a task: maps its own 0..1 into (lo, hi) of the parent.
pub struct SubTask<'a> {
    pub task: &'a Task,
    pub lo: f64,
    pub hi: f64,
}

impl SubTask<'_> {
    pub fn update(&self, progress: Option<f64>, message: Option<&str>, step: Option<&str>) {
        self.task.update(
            progress.map(|p| self.lo + (self.hi - self.lo) * p),
            message,
            step,
        )
    }
    pub fn check_cancelled(&self) -> VxResult<()> {
        self.task.check_cancelled()
    }
}

#[derive(Clone)]
pub struct TaskManager {
    bus: EventBus,
    tasks: Arc<Mutex<HashMap<String, Arc<Task>>>>,
}

impl TaskManager {
    pub fn new(bus: EventBus) -> Self {
        Self {
            bus,
            tasks: Arc::default(),
        }
    }

    pub fn start<F>(&self, name: &str, cancellable: bool, f: F) -> Arc<Task>
    where
        F: FnOnce(&Task) -> VxResult<Value> + Send + 'static,
    {
        self.spawn(None, name, cancellable, f)
    }

    /// `start` for work that installs, downloads or updates one instance's files. While it is unfinished,
    /// `busy_instance` reports it and the launcher refuses to start that instance.
    pub fn start_instance<F>(
        &self,
        instance_id: String,
        name: &str,
        cancellable: bool,
        f: F,
    ) -> Arc<Task>
    where
        F: FnOnce(&Task) -> VxResult<Value> + Send + 'static,
    {
        self.spawn(Some(instance_id), name, cancellable, f)
    }

    /// The name of an unfinished install, download or update task on this instance, if one is running. A paused
    /// task has finished (it ends as "cancelled" and keeps its progress), so it does not count.
    pub fn busy_instance(&self, instance_id: &str) -> Option<String> {
        let tasks = self.tasks.lock().unwrap();
        tasks
            .values()
            .filter(|t| t.instance_id.as_deref() == Some(instance_id) && !t.finished())
            .min_by(|a, b| a.started.total_cmp(&b.started))
            .map(|t| t.name.clone())
    }

    fn spawn<F>(
        &self,
        instance_id: Option<String>,
        name: &str,
        cancellable: bool,
        f: F,
    ) -> Arc<Task>
    where
        F: FnOnce(&Task) -> VxResult<Value> + Send + 'static,
    {
        let mut new_task = Task::new(name, self.bus.clone(), cancellable);
        new_task.instance_id = instance_id;
        let task = Arc::new(new_task);
        {
            let mut tasks = self.tasks.lock().unwrap();
            tasks.insert(task.id.clone(), task.clone());
            prune(&mut tasks);
        }
        task.emit();
        let t = task.clone();
        std::thread::Builder::new()
            .name(format!("task-{}", task.id))
            .spawn(move || {
                let outcome = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| f(&t)));
                match outcome {
                    Ok(Ok(v)) => {
                        *t.result.lock().unwrap() = Some(v);
                        t.finish("done", None)
                    }
                    Ok(Err(e)) if e.code == "cancelled" => t.finish("cancelled", None),
                    Ok(Err(e)) => {
                        tracing::warn!("Task {:?} failed: {}", t.name, e.message);
                        t.finish("error", Some(e.message))
                    }
                    Err(p) => {
                        let what = p
                            .downcast_ref::<String>()
                            .cloned()
                            .or_else(|| p.downcast_ref::<&str>().map(|s| s.to_string()));
                        tracing::error!("Task {:?} crashed", t.name);
                        t.finish(
                            "error",
                            Some(format!("Unexpected error: {}", what.unwrap_or_default())),
                        )
                    }
                }
            })
            .expect("spawn task thread");
        task
    }

    pub fn list(&self) -> Vec<Value> {
        let tasks = self.tasks.lock().unwrap();
        let mut all: Vec<&Arc<Task>> = tasks.values().collect();
        all.sort_by(|a, b| a.started.total_cmp(&b.started));
        all.iter().map(|t| t.to_value()).collect()
    }

    pub fn get(&self, id: &str) -> VxResult<Arc<Task>> {
        self.tasks
            .lock()
            .unwrap()
            .get(id)
            .cloned()
            .ok_or_else(|| VxError::not_found(format!("Unknown task: {id}")))
    }

    pub fn cancel(&self, id: &str, mode: &str) -> VxResult<bool> {
        let task = self.get(id)?;
        if task.finished() || !task.cancellable {
            return Ok(false);
        }
        task.st.lock().unwrap().cancel_mode = mode.to_string();
        task.cancel.store(true, Ordering::SeqCst);
        Ok(true)
    }

    /// The launcher is closing: stop what is running, keeping downloads resumable. Returns how many did not stop.
    pub fn shutdown(&self, timeout: Duration) -> usize {
        let running: Vec<Arc<Task>> = self
            .tasks
            .lock()
            .unwrap()
            .values()
            .filter(|t| !t.finished())
            .cloned()
            .collect();
        for t in &running {
            if t.cancellable {
                t.st.lock().unwrap().cancel_mode = "pause".into();
                t.cancel.store(true, Ordering::SeqCst);
            }
        }
        let deadline = Instant::now() + timeout;
        while Instant::now() < deadline && running.iter().any(|t| !t.finished() && t.cancellable) {
            std::thread::sleep(Duration::from_millis(50));
        }
        running.iter().filter(|t| !t.finished()).count()
    }
}

fn prune(tasks: &mut HashMap<String, Arc<Task>>) {
    let mut done: Vec<(f64, String)> = tasks
        .values()
        .filter_map(|t| t.st.lock().unwrap().finished.map(|f| (f, t.id.clone())))
        .collect();
    done.sort_by(|a, b| a.0.total_cmp(&b.0));
    let extra = done.len().saturating_sub(MAX_FINISHED);
    for (_, id) in done.into_iter().take(extra) {
        tasks.remove(&id);
    }
}

/// One startup housekeeping step (Python's `GameServices.maintain` loop): a failure, even a panic, is logged and never
/// skips the steps after it. Returns whether the step finished.
pub fn housekeeping_step<T>(name: &str, step: impl FnOnce() -> T) -> bool {
    let ok = std::panic::catch_unwind(std::panic::AssertUnwindSafe(step)).is_ok();
    if !ok {
        tracing::error!("A startup housekeeping step failed: {name}");
    }
    ok
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::mpsc;

    /// A task that runs until the test sends on `go` (or the sender is dropped).
    fn blocked_task(
        tm: &TaskManager,
        iid: Option<&str>,
        name: &str,
    ) -> (Arc<Task>, mpsc::Sender<()>) {
        let (tx, rx) = mpsc::channel::<()>();
        let work = move |_: &Task| {
            let _ = rx.recv();
            Ok(Value::Null)
        };
        let task = match iid {
            Some(i) => tm.start_instance(i.to_string(), name, true, work),
            None => tm.start(name, true, work),
        };
        (task, tx)
    }

    fn wait_finished(task: &Task) {
        for _ in 0..500 {
            if task.finished() {
                return;
            }
            std::thread::sleep(Duration::from_millis(10));
        }
        panic!("task did not finish");
    }

    #[test]
    fn running_instance_task_marks_only_its_instance_busy() {
        let tm = TaskManager::new(EventBus::new());
        assert_eq!(tm.busy_instance("a"), None);
        let (task, go) = blocked_task(&tm, Some("a"), "Updating mods in A");
        assert_eq!(tm.busy_instance("a").as_deref(), Some("Updating mods in A"));
        assert_eq!(tm.busy_instance("b"), None);
        go.send(()).unwrap();
        wait_finished(&task);
        assert_eq!(tm.busy_instance("a"), None);
    }

    #[test]
    fn untagged_tasks_never_make_an_instance_busy() {
        let tm = TaskManager::new(EventBus::new());
        let (task, go) = blocked_task(&tm, None, "Downloading the modpack");
        assert_eq!(tm.busy_instance("a"), None);
        go.send(()).unwrap();
        wait_finished(&task);
    }

    #[test]
    fn finished_or_failed_tasks_release_the_instance() {
        let tm = TaskManager::new(EventBus::new());
        let failing = tm.start_instance("a".into(), "Installing A", true, |_| {
            Err(VxError::error("download failed"))
        });
        wait_finished(&failing);
        assert_eq!(tm.busy_instance("a"), None);
        let done = tm.start_instance("a".into(), "Installing A", true, |_| Ok(Value::Null));
        wait_finished(&done);
        assert_eq!(tm.busy_instance("a"), None);
    }
}
