//! First-run setup state (onboarding.py): `new` (never touched), `running` (started, maybe resumed after a restart),
//! `done` (finished or skipped). The state lives in config.json under `onboarding`, so it travels with the settings when
//! the data folder moves. A copy that already has instances or accounts counts as done, so existing players never see
//! a welcome screen.

use serde_json::{json, Value};
use std::sync::Arc;
use vx_core::config::rules::ONBOARDING_STEPS as STEPS;
use vx_core::context::AppContext;
use vx_core::{VxError, VxResult};

pub struct Onboarding {
    pub ctx: Arc<AppContext>,
    pub has_data: Box<dyn Fn() -> bool + Send + Sync>,
}

impl Onboarding {
    fn write(&self, patch: Value) -> VxResult<Value> {
        Ok(self.ctx.config.update(&json!({"onboarding": patch}))?["onboarding"].clone())
    }

    pub fn view(&self) -> VxResult<Value> {
        let mut cur = self.ctx.config.get()["onboarding"].clone();
        if cur["state"] == "new" {
            // unreadable data must not trap someone in a wizard
            let existing =
                std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| (self.has_data)()))
                    .unwrap_or(true);
            if existing {
                cur = self.write(json!({"state": "done", "skipped": true}))?;
            }
        }
        Ok(
            json!({"state": cur["state"], "step": cur["step"], "steps": STEPS, "skipped": cur["skipped"],
            "show": cur["state"] != "done"}),
        )
    }

    pub fn set_step(&self, step: &str) -> VxResult<Value> {
        if !STEPS.contains(&step) {
            return Err(VxError::validation("Unknown setup step"));
        }
        self.write(json!({"state": "running", "step": step, "skipped": false}))?;
        self.view()
    }

    pub fn finish(&self, skipped: bool) -> VxResult<Value> {
        self.write(json!({"state": "done", "step": "welcome", "skipped": skipped}))?;
        self.view()
    }

    pub fn restart(&self) -> VxResult<Value> {
        self.write(json!({"state": "running", "step": "welcome", "skipped": false}))?;
        self.view()
    }
}
