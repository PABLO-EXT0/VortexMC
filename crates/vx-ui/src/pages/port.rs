//! The three seams every U6 flow runs through, so each flow is the JS flow line for line and testable without a window:
//! `Api` (the bridge: same method names and argument order), `Tasks` (waitTask) and `Ui` (toasts, dialogs, links).
//! Flows block, so they run on a worker thread (`Bridge::spawn` rules); the Slint layer implements `Ui` by showing the
//! dialog on the UI thread and handing the answer back over a channel.

use crate::bridge::{ApiError, Bridge};
use crate::kit::tasks::{wait_task, Waited};
use crate::kit::ui::BannerKind;
use crate::store::{AppState, Store};
use serde_json::Value;
use std::sync::Arc;

pub trait Api: Send + Sync {
    fn call(&self, name: &str, args: Vec<Value>) -> Result<Value, ApiError>;
}

impl Api for Bridge {
    fn call(&self, name: &str, args: Vec<Value>) -> Result<Value, ApiError> {
        Bridge::call(self, name, args)
    }
}

pub trait Tasks: Send + Sync {
    /// waitTask(id): block until the task is in a final state.
    fn wait(&self, id: &str) -> Waited;
    /// The task's current progress 0..1 (None: unknown).
    fn progress(&self, _id: &str) -> Option<f64> {
        None
    }
}

/// Waits on the app store by polling (the store has no blocking wait); 100 ms is below what anyone sees.
pub struct StoreTasks(pub Arc<Store<AppState>>);

impl Tasks for StoreTasks {
    fn wait(&self, id: &str) -> Waited {
        loop {
            if let Some(w) = wait_task(&self.0.get().tasks, id) {
                return w;
            }
            std::thread::sleep(std::time::Duration::from_millis(100));
        }
    }
    fn progress(&self, id: &str) -> Option<f64> {
        self.0.get().tasks.get(id)?.get("progress")?.as_f64()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ToastKind {
    Info,
    Success,
    Error,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ButtonKind {
    Plain,
    Primary,
    Danger,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Button {
    pub id: &'static str,
    pub label: String,
    pub kind: ButtonKind,
    /// false: drawn, but asleep (Horizon's export with nothing to export).
    pub enabled: bool,
}

impl Button {
    pub fn new(id: &'static str, label: String, kind: ButtonKind) -> Self {
        Self {
            id,
            label,
            kind,
            enabled: true,
        }
    }
    pub fn asleep(mut self, asleep: bool) -> Self {
        self.enabled = !asleep;
        self
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Item {
    pub title: String,
    pub sub: String,
    /// Small notes at the end of the row ("Required by it", "Replaces the installed version").
    pub notes: Vec<String>,
    /// The project this row stands for (the picture comes through the cached endpoint).
    pub source: String,
    pub project_id: String,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Block {
    /// Plain text; `dim` is the quiet style, `warn` the `badge-warn` one.
    Text {
        text: String,
        dim: bool,
        warn: bool,
    },
    Banner {
        kind: BannerKind,
        title: Option<String>,
        body: String,
    },
    List {
        label: String,
        items: Vec<Item>,
    },
    /// A select (the world picker): `options`, chosen `value` index.
    Select {
        label: String,
        options: Vec<String>,
    },
    /// "Type the name to confirm": the confirm button wakes only when the text equals `word`.
    TypeToConfirm {
        label: String,
        word: String,
    },
    /// A checkbox. `required`: the confirming button stays asleep until it is ticked (the Horizon trust gate: never on by default).
    Check {
        id: &'static str,
        label: String,
        hint: String,
        required: bool,
    },
    /// A row that answers the dialog when pressed (`Reply::button` is its id).
    Choice {
        id: String,
        label: String,
        hint: String,
        enabled: bool,
    },
    /// Code, a hash or a path: monospace, selectable, plain text.
    Mono {
        text: String,
    },
    /// A multi-line text box (a config file): the answer is in `Reply::inputs` under `id`.
    Area {
        id: &'static str,
        label: String,
        initial: String,
    },
    /// A one-line text box; the answer is in `Reply::inputs` under `id`.
    Input {
        id: &'static str,
        label: String,
        initial: String,
    },
}

#[derive(Debug, Clone, PartialEq)]
pub struct Ask {
    pub title: String,
    pub blocks: Vec<Block>,
    /// Left to right after Cancel/Close, which the dialog adds itself.
    pub buttons: Vec<Button>,
    /// Confirm present: the first button is "Cancel"; absent: "Close".
    pub has_confirm: bool,
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct Reply {
    /// The id of the button pressed; None: closed (Cancel, Esc, the X).
    pub button: Option<String>,
    /// For a `Select` block: the chosen option.
    pub selected: usize,
    /// For a `TypeToConfirm` block: what was typed.
    pub text: String,
    /// The ids of the `Check` blocks that were ticked when the button was pressed.
    pub checks: Vec<String>,
    /// The text of every `Input` block when the button was pressed: (id, text).
    pub inputs: Vec<(String, String)>,
}

impl Reply {
    pub fn input(&self, id: &str) -> Option<&str> {
        self.inputs
            .iter()
            .find(|(k, _)| k == id)
            .map(|(_, v)| v.as_str())
    }
    pub fn ticked(&self, id: &str) -> bool {
        self.checks.iter().any(|c| c == id)
    }
    pub fn pressed(&self, id: &str) -> bool {
        self.button.as_deref() == Some(id)
    }
}

pub trait Ui: Send + Sync {
    fn toast(&self, kind: ToastKind, message: &str);
    /// A toast with one action (Undo, Use, Turn on...). `run` is called if the action is pressed.
    fn toast_action(
        &self,
        kind: ToastKind,
        message: &str,
        label: &str,
        run: Box<dyn FnOnce() + Send>,
    );
    fn ask(&self, ask: Ask) -> Reply;
    /// The pack/zip import review dialog: the review in, the install options out (None: cancelled).
    fn review(&self, review: &Value) -> Option<Value>;
    /// `location.hash = ...`
    fn navigate(&self, hash: &str);
    /// openPage(url): the confirm-then-open flow of components/external.js.
    fn open_page(&self, url: &str);
    /// Screen-reader announcement.
    fn announce(&self, _text: &str) {}
}

/// A confirm/cancel question: true when the confirm button was pressed.
pub fn confirm(ui: &dyn Ui, title: &str, body: &str, confirm: &str, danger: bool) -> bool {
    let a = Ask {
        title: title.into(),
        blocks: vec![Block::Text {
            text: body.into(),
            dim: true,
            warn: false,
        }],
        buttons: vec![Button::new(
            "confirm",
            confirm.into(),
            if danger {
                ButtonKind::Danger
            } else {
                ButtonKind::Primary
            },
        )],
        has_confirm: true,
    };
    ui.ask(a).pressed("confirm")
}

pub fn s<'a>(v: &'a Value, k: &str) -> &'a str {
    v.get(k).and_then(Value::as_str).unwrap_or("")
}
pub fn arr<'a>(v: &'a Value, k: &str) -> &'a [Value] {
    v.get(k)
        .and_then(Value::as_array)
        .map_or(&[][..], Vec::as_slice)
}

#[cfg(test)]
pub mod testkit {
    use super::*;
    use serde_json::json;
    use std::collections::{BTreeMap, VecDeque};
    use std::sync::Mutex;

    /// Scripted backend: per method a queue of answers (the last one repeats). Records every call.
    #[derive(Default)]
    pub struct FakeApi {
        pub script: Mutex<BTreeMap<String, VecDeque<Result<Value, ApiError>>>>,
        pub log: Mutex<Vec<(String, Vec<Value>)>>,
    }
    pub fn err(code: &str, message: &str) -> ApiError {
        ApiError {
            code: code.into(),
            message: message.into(),
            details: json!({}),
        }
    }
    impl FakeApi {
        pub fn new() -> Self {
            Self::default()
        }
        pub fn on(&self, name: &str, answer: Result<Value, ApiError>) -> &Self {
            self.script
                .lock()
                .unwrap()
                .entry(name.into())
                .or_default()
                .push_back(answer);
            self
        }
        /// Replace every scripted answer of `name` (the next calls get this one).
        pub fn set(&self, name: &str, answer: Result<Value, ApiError>) -> &Self {
            let mut sc = self.script.lock().unwrap();
            let q = sc.entry(name.into()).or_default();
            q.clear();
            q.push_back(answer);
            self
        }
        pub fn ok(&self, name: &str, v: Value) -> &Self {
            self.on(name, Ok(v))
        }
        pub fn calls(&self, name: &str) -> Vec<Vec<Value>> {
            self.log
                .lock()
                .unwrap()
                .iter()
                .filter(|(n, _)| n == name)
                .map(|(_, a)| a.clone())
                .collect()
        }
        pub fn names(&self) -> Vec<String> {
            self.log
                .lock()
                .unwrap()
                .iter()
                .map(|(n, _)| n.clone())
                .collect()
        }
    }
    impl Api for FakeApi {
        fn call(&self, name: &str, args: Vec<Value>) -> Result<Value, ApiError> {
            self.log.lock().unwrap().push((name.into(), args));
            let mut sc = self.script.lock().unwrap();
            let q = sc
                .get_mut(name)
                .unwrap_or_else(|| panic!("unscripted call {name}"));
            if q.len() > 1 {
                q.pop_front().unwrap()
            } else {
                q.front().cloned().unwrap()
            }
        }
    }

    pub struct FakeTasks(pub Mutex<BTreeMap<String, Waited>>);
    impl FakeTasks {
        pub fn done() -> Self {
            Self(Mutex::new(BTreeMap::new()))
        }
        pub fn set(&self, id: &str, state: &str, error: Option<&str>, result: Option<Value>) {
            self.0.lock().unwrap().insert(
                id.into(),
                Waited {
                    state: state.into(),
                    error: error.map(Into::into),
                    result,
                },
            );
        }
    }
    impl Tasks for FakeTasks {
        fn wait(&self, id: &str) -> Waited {
            self.0.lock().unwrap().remove(id).unwrap_or(Waited {
                state: "done".into(),
                error: None,
                result: None,
            })
        }
    }

    /// Scripted dialogs: `answers` are popped for each `ask` (default: closed). Records everything shown.
    #[derive(Default)]
    pub struct FakeUi {
        pub toasts: Mutex<Vec<(ToastKind, String)>>,
        pub actions: Mutex<Vec<(String, Box<dyn FnOnce() + Send>)>>,
        pub asked: Mutex<Vec<Ask>>,
        pub answers: Mutex<VecDeque<Reply>>,
        pub review_answer: Mutex<Option<Value>>,
        pub reviewed: Mutex<Vec<Value>>,
        pub hashes: Mutex<Vec<String>>,
        pub pages: Mutex<Vec<String>>,
    }
    impl FakeUi {
        pub fn press(&self, id: &str) -> &Self {
            self.answers.lock().unwrap().push_back(Reply {
                button: Some(id.into()),
                selected: 0,
                text: String::new(),
                checks: vec![],
                inputs: vec![],
            });
            self
        }
        /// Press `id` with these `Check` blocks ticked.
        pub fn ticked(&self, id: &str, checks: &[&str]) -> &Self {
            self.answers.lock().unwrap().push_back(Reply {
                button: Some(id.into()),
                selected: 0,
                text: String::new(),
                checks: checks.iter().map(|c| c.to_string()).collect(),
                inputs: vec![],
            });
            self
        }
        pub fn typed(&self, id: &str, text: &str) -> &Self {
            self.answers.lock().unwrap().push_back(Reply {
                button: Some(id.into()),
                selected: 0,
                text: text.into(),
                checks: vec![],
                inputs: vec![],
            });
            self
        }
        pub fn pick(&self, id: &str, selected: usize) -> &Self {
            self.answers.lock().unwrap().push_back(Reply {
                button: Some(id.into()),
                selected,
                text: String::new(),
                checks: vec![],
                inputs: vec![],
            });
            self
        }
        pub fn toast_texts(&self) -> Vec<String> {
            self.toasts
                .lock()
                .unwrap()
                .iter()
                .map(|t| t.1.clone())
                .collect()
        }
    }
    impl Ui for FakeUi {
        fn toast(&self, kind: ToastKind, m: &str) {
            self.toasts.lock().unwrap().push((kind, m.into()));
        }
        fn toast_action(
            &self,
            kind: ToastKind,
            m: &str,
            label: &str,
            run: Box<dyn FnOnce() + Send>,
        ) {
            self.toasts.lock().unwrap().push((kind, m.into()));
            self.actions.lock().unwrap().push((label.into(), run));
        }
        fn ask(&self, a: Ask) -> Reply {
            self.asked.lock().unwrap().push(a);
            self.answers.lock().unwrap().pop_front().unwrap_or_default()
        }
        fn review(&self, r: &Value) -> Option<Value> {
            self.reviewed.lock().unwrap().push(r.clone());
            self.review_answer.lock().unwrap().take()
        }
        fn navigate(&self, h: &str) {
            self.hashes.lock().unwrap().push(h.into());
        }
        fn open_page(&self, u: &str) {
            self.pages.lock().unwrap().push(u.into());
        }
    }
}
