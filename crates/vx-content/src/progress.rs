//! What long jobs report through: a task, or one stage of a task (`SubTask`).

use vx_core::tasks::{SubTask, Task};
use vx_core::VxResult;

pub trait Progress {
    fn update(&self, progress: Option<f64>, message: Option<&str>, step: Option<&str>);
    fn check(&self) -> VxResult<()>;
}

impl Progress for Task {
    fn update(&self, p: Option<f64>, m: Option<&str>, s: Option<&str>) {
        Task::update(self, p, m, s)
    }
    fn check(&self) -> VxResult<()> {
        self.check_cancelled()
    }
}

impl Progress for SubTask<'_> {
    fn update(&self, p: Option<f64>, m: Option<&str>, s: Option<&str>) {
        SubTask::update(self, p, m, s)
    }
    fn check(&self) -> VxResult<()> {
        self.check_cancelled()
    }
}

/// For work done inline with nothing listening (tests, the world trash moving a folder).
pub struct Quiet;

impl Progress for Quiet {
    fn update(&self, _: Option<f64>, _: Option<&str>, _: Option<&str>) {}
    fn check(&self) -> VxResult<()> {
        Ok(())
    }
}
