//! theme.js: how a change of look reaches the backend. `preview` shows a change at once without saving (a slider, a
//! colour picker mid-drag); `commit` shows it and queues a save; rapid commits merge into one `set_config({ui: batch})`
//! write after 200 ms; `adopt` replaces local state with a config the backend already saved and drops queued edits.
//! A failed save puts back what the backend has. Pure: the host owns the timer and the bridge call.

use serde_json::{Map, Value};

pub const SAVE_DELAY_MS: u64 = 200;

#[derive(Debug, Default)]
pub struct Appearance {
    /// The look on screen (`config.ui`).
    pub ui: Value,
    pending: Option<Map<String, Value>>,
    saving: bool,
    generation: u64,
}

/// What the host should do next.
#[derive(Debug, PartialEq)]
pub enum Effect {
    None,
    /// Arm (or re-arm) the save timer for `SAVE_DELAY_MS`.
    Timer,
    /// Call `set_config({"ui": batch})`; report back with `saved` or `failed`.
    Save(Map<String, Value>, u64),
}

impl Appearance {
    pub fn new(ui: Value) -> Self {
        Appearance {
            ui,
            ..Default::default()
        }
    }

    fn merge(&mut self, patch: &Map<String, Value>) {
        if !self.ui.is_object() {
            self.ui = Value::Object(Map::new());
        }
        for (k, v) in patch {
            self.ui[k] = v.clone();
        }
    }

    /// Show a change at once without saving it.
    pub fn preview(&mut self, patch: &Map<String, Value>) {
        self.merge(patch);
    }

    /// Show a change and save it. Rapid changes merge into one write.
    pub fn commit(&mut self, patch: Map<String, Value>) -> Effect {
        self.merge(&patch);
        self.pending.get_or_insert_with(Map::new).extend(patch);
        Effect::Timer
    }

    /// The timer fired.
    pub fn flush(&mut self) -> Effect {
        if self.saving {
            return Effect::None;
        }
        match self.pending.take() {
            Some(batch) => {
                self.saving = true;
                Effect::Save(batch, self.generation)
            }
            None => Effect::None,
        }
    }

    /// The backend accepted the batch and returned its config `ui`. Newer queued edits keep winning.
    pub fn saved(&mut self, generation: u64, config_ui: Value) -> Effect {
        self.saving = false;
        if self.pending.is_none() && generation == self.generation {
            self.ui = config_ui;
        }
        if self.pending.is_some() {
            Effect::Timer
        } else {
            Effect::None
        }
    }

    /// The save failed: the caller shows the error and fetches `get_config`; `adopt` that. Returns the generation.
    pub fn failed(&mut self) -> u64 {
        self.saving = false;
        self.generation
    }

    /// Replace local state with a config the backend already saved. Queued edits are superseded.
    pub fn adopt(&mut self, config_ui: Value) {
        self.generation += 1;
        self.pending = None;
        self.ui = config_ui;
    }

    /// Resolves when nothing is queued or in flight (for a call that needs to find what was just committed).
    pub fn idle(&self) -> bool {
        self.pending.is_none() && !self.saving
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn p(v: Value) -> Map<String, Value> {
        v.as_object().unwrap().clone()
    }

    #[test]
    fn rapid_commits_merge_into_one_write_and_preview_never_saves() {
        let mut a = Appearance::new(json!({"accent": "#f7a830", "radius": 12}));
        a.preview(&p(json!({"radius": 2})));
        assert_eq!(a.ui["radius"], 2);
        assert_eq!(a.flush(), Effect::None, "a preview queues nothing");
        assert_eq!(a.commit(p(json!({"accent": "#111111"}))), Effect::Timer);
        assert_eq!(
            a.commit(p(json!({"accent": "#222222", "radius": 4}))),
            Effect::Timer
        );
        let Effect::Save(batch, g) = a.flush() else {
            panic!()
        };
        assert_eq!(batch, p(json!({"accent": "#222222", "radius": 4})));
        assert_eq!(a.flush(), Effect::None, "one write in flight at a time");
        // an edit made while saving is saved next, and the reply does not overwrite it
        a.commit(p(json!({"radius": 8})));
        assert_eq!(
            a.saved(g, json!({"accent": "#222222", "radius": 4})),
            Effect::Timer
        );
        assert_eq!(a.ui["radius"], 8);
        let Effect::Save(b2, g2) = a.flush() else {
            panic!()
        };
        assert_eq!(b2, p(json!({"radius": 8})));
        assert_eq!(
            a.saved(g2, json!({"accent": "#222222", "radius": 8})),
            Effect::None
        );
        assert!(a.idle());
    }

    #[test]
    fn adopt_supersedes_queued_edits_and_a_failure_can_be_recovered() {
        let mut a = Appearance::new(json!({"radius": 12}));
        a.commit(p(json!({"radius": 1})));
        a.adopt(json!({"radius": 12, "theme": "light"}));
        assert_eq!(a.flush(), Effect::None);
        assert_eq!(a.ui["theme"], "light");
        a.commit(p(json!({"radius": 5})));
        let Effect::Save(_, g) = a.flush() else {
            panic!()
        };
        assert_eq!(a.failed(), g);
        assert!(a.idle());
        a.adopt(json!({"radius": 12}));
        assert_eq!(a.ui["radius"], 12);
        // a reply from before an adopt is stale
        let mut b = Appearance::new(json!({"x": 1}));
        b.commit(p(json!({"x": 2})));
        let Effect::Save(_, g) = b.flush() else {
            panic!()
        };
        b.adopt(json!({"x": 9}));
        b.saved(g, json!({"x": 2}));
        assert_eq!(b.ui["x"], 9);
    }
}
