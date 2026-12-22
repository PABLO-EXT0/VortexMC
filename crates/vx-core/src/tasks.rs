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
    /// The instance whose files this task installs, downloads or updates (set by `try_start_instance`).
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
               "finished": s.finished, "public": s.public, "instance_id": self.instance_id})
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

/// Whether the instance's game is running, for operations that must not change files under a live game.
pub type GameRunning<'a> = Option<&'a dyn Fn(&str) -> bool>;

/// The refusal for an instance another unfinished task holds (code "instance_busy").
fn busy_error(what: &str, task: &str) -> VxError {
    VxError::new(
        "instance_busy",
        format!("{what} is already running for this instance: {task}. Wait for it to finish."),
    )
}

#[derive(Clone)]
pub struct TaskManager {
    bus: EventBus,
    tasks: Arc<Mutex<HashMap<String, Arc<Task>>>>,
    /// Serialises every busy-lock decision (the check and the insert that follows it), so two clicks cannot both
    /// pass the check. Always taken before `tasks` or the launcher's game table, never after.
    admission: Arc<Mutex<()>>,
}

impl TaskManager {
    pub fn new(bus: EventBus) -> Self {
        Self {
            bus,
            tasks: Arc::default(),
            admission: Arc::default(),
        }
    }

    pub fn start<F>(&self, name: &str, cancellable: bool, f: F) -> Arc<Task>
    where
        F: FnOnce(&Task) -> VxResult<Value> + Send + 'static,
    {
        self.spawn(None, name, cancellable, f)
    }

    /// The busy lock. Starts `f` as a task that holds `instance_id` until it finishes, unless another unfinished
    /// task holds the instance or, when `game` is given, the instance's game is running. The check and the insert
    /// happen in one step, so of two concurrent calls on one instance exactly one succeeds. `what` names the
    /// instance in the refusal.
    pub fn try_start_instance<F>(
        &self,
        instance_id: String,
        what: &str,
        name: &str,
        cancellable: bool,
        game: GameRunning,
        f: F,
    ) -> VxResult<Arc<Task>>
    where
        F: FnOnce(&Task) -> VxResult<Value> + Send + 'static,
    {
        let task = self.admission(|| -> VxResult<Arc<Task>> {
            refuse_if_held(self, &instance_id, what, game)?;
            Ok(self.register(Some(instance_id), name, cancellable))
        })?;
        Ok(self.run(task, f))
    }

    /// Runs a quick synchronous change (delete, rename, remove) under the busy lock: it is refused like
    /// `try_start_instance` and no task can start on the instance while `op` runs. `op` must not start tasks
    /// or call `try_start_instance`, which would wait for the lock it holds.
    pub fn guard_instance<R>(
        &self,
        instance_id: &str,
        what: &str,
        game: GameRunning,
        op: impl FnOnce() -> VxResult<R>,
    ) -> VxResult<R> {
        self.admission(|| {
            refuse_if_held(self, instance_id, what, game)?;
            op()
        })
    }

    /// Runs `f` while holding the admission lock (the busy lock's own check-and-insert step).
    fn admission<R>(&self, f: impl FnOnce() -> R) -> R {
        let _gate = self.admission.lock().unwrap_or_else(|e| e.into_inner());
        f()
    }

    /// The name of the unfinished task holding this instance, if one runs. Only tasks started by `try_start_instance`
    /// hold an instance. A paused task has finished (it ends as "cancelled" and keeps its progress), so it does not
    /// count.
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
        let task = self.register(instance_id, name, cancellable);
        self.run(task, f)
    }

    /// Records a new unfinished task (it holds its instance from here on) without starting it.
    fn register(&self, instance_id: Option<String>, name: &str, cancellable: bool) -> Arc<Task> {
        let mut new_task = Task::new(name, self.bus.clone(), cancellable);
        new_task.instance_id = instance_id;
        let task = Arc::new(new_task);
        {
            let mut tasks = self.tasks.lock().unwrap();
            tasks.insert(task.id.clone(), task.clone());
            prune(&mut tasks);
        }
        task
    }

    /// Announces a registered task and runs `f` on its own thread. Event handlers run on this thread, so this is
    /// never called while the admission lock is held.
    fn run<F>(&self, task: Arc<Task>, f: F) -> Arc<Task>
    where
        F: FnOnce(&Task) -> VxResult<Value> + Send + 'static,
    {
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

fn refuse_if_held(
    tm: &TaskManager,
    instance_id: &str,
    what: &str,
    game: GameRunning,
) -> VxResult<()> {
    if let Some(task) = tm.busy_instance(instance_id) {
        return Err(busy_error(what, &task));
    }
    if game.is_some_and(|running| running(instance_id)) {
        return Err(VxError::new(
            "instance_running",
            format!("{what}: stop the game for this instance first."),
        ));
    }
    Ok(())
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
            Some(i) => tm
                .try_start_instance(i.to_string(), i, name, true, None, work)
                .unwrap(),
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
        let failing = tm
            .try_start_instance("a".into(), "A", "Installing A", true, None, |_| {
                Err(VxError::error("download failed"))
            })
            .unwrap();
        wait_finished(&failing);
        assert_eq!(tm.busy_instance("a"), None);
        let done = tm
            .try_start_instance("a".into(), "A", "Installing A", true, None, |_| {
                Ok(Value::Null)
            })
            .unwrap();
        wait_finished(&done);
        assert_eq!(tm.busy_instance("a"), None);
    }

    #[test]
    fn concurrent_starts_on_one_instance_admit_exactly_one() {
        let tm = TaskManager::new(EventBus::new());
        let barrier = Arc::new(std::sync::Barrier::new(2));
        let mut gates = vec![];
        let mut handles = vec![];
        for n in 0..2 {
            let (tx, rx) = mpsc::channel::<()>();
            gates.push(tx);
            let (tm, barrier) = (tm.clone(), barrier.clone());
            handles.push(std::thread::spawn(move || {
                barrier.wait();
                tm.try_start_instance(
                    "a".into(),
                    "A",
                    &format!("Task {n}"),
                    true,
                    None,
                    move |_| {
                        let _ = rx.recv();
                        Ok(Value::Null)
                    },
                )
            }));
        }
        let results: Vec<VxResult<Arc<Task>>> =
            handles.into_iter().map(|h| h.join().unwrap()).collect();
        let admitted: Vec<&Arc<Task>> = results.iter().filter_map(|r| r.as_ref().ok()).collect();
        let refused: Vec<&VxError> = results.iter().filter_map(|r| r.as_ref().err()).collect();
        assert_eq!(admitted.len(), 1, "exactly one start wins");
        assert_eq!(refused.len(), 1);
        assert_eq!(refused[0].code, "instance_busy");
        assert_eq!(
            refused[0].message,
            format!(
                "A is already running for this instance: {}. Wait for it to finish.",
                admitted[0].name
            )
        );
        for g in &gates {
            let _ = g.send(());
        }
        wait_finished(admitted[0]);
    }

    #[test]
    fn a_cancelled_task_releases_the_instance() {
        let tm = TaskManager::new(EventBus::new());
        let t = tm
            .try_start_instance("a".into(), "A", "Modpack update", true, None, |_| {
                Err(VxError::cancelled("Cancelled"))
            })
            .unwrap();
        wait_finished(&t);
        assert_eq!(t.state(), "cancelled");
        assert_eq!(tm.busy_instance("a"), None);
        assert!(tm.guard_instance("a", "A", None, || Ok(())).is_ok());
    }

    #[test]
    fn the_game_rule_refuses_a_start_while_the_game_runs() {
        let tm = TaskManager::new(EventBus::new());
        let running = |_: &str| true;
        let Err(err) = tm.try_start_instance(
            "a".into(),
            "A",
            "Removing a mod",
            true,
            Some(&running),
            |_| Ok(Value::Null),
        ) else {
            panic!("the game rule should refuse the start");
        };
        assert_eq!(err.code, "instance_running");
        assert!(tm.list().is_empty(), "a refused start starts nothing");
        let idle = |_: &str| false;
        let t = tm
            .try_start_instance("a".into(), "A", "Removing a mod", true, Some(&idle), |_| {
                Ok(Value::Null)
            })
            .unwrap();
        wait_finished(&t);
    }

    #[test]
    fn a_guarded_quick_change_is_refused_while_busy_and_runs_when_idle() {
        let tm = TaskManager::new(EventBus::new());
        let (task, go) = blocked_task(&tm, Some("a"), "Installing mods");
        let mut ran = false;
        let err = tm
            .guard_instance("a", "A", None, || {
                ran = true;
                Ok(())
            })
            .unwrap_err();
        assert_eq!(err.code, "instance_busy");
        assert!(!ran, "the change does not run while the instance is busy");
        go.send(()).unwrap();
        wait_finished(&task);
        assert_eq!(tm.guard_instance("a", "A", None, || Ok(5)).unwrap(), 5);
    }
}
