//! components/health.js `initHealth`: a finished job can change an instance's answer (a repair, a loader reinstall, a build).
//! The backend re-checks after the jobs it knows; this covers the rest. When a job ends (launches excepted: the launch gate
//! already checks), ask for a fresh check of the instances it names AND of every instance that is showing an alert right now,
//! since those are the badges that can go stale. Several jobs ending together become one round of checks.

use super::{call, s, Call};
use serde_json::{Map, Value};
use std::collections::BTreeSet;

pub const ROUND_DELAY_MS: u64 = 800;
const ENDED: [&str; 3] = ["done", "error", "cancelled"];

#[derive(Debug, Default)]
pub struct Watch {
    seen: BTreeSet<String>,
    named: Vec<String>,
}

impl Watch {
    /// A `task` event. True when this one should arm the round timer (it is the first of a round).
    pub fn on_task(&mut self, task: &Value) -> bool {
        let id = s(task, "id");
        if !ENDED.contains(&s(task, "state"))
            || self.seen.contains(id)
            || s(task, "name").starts_with("Launching ")
        {
            return false;
        }
        self.seen.insert(id.to_string());
        let first = self.named.is_empty();
        self.named.push(s(task, "name").to_string());
        first
    }

    /// The timer fired: the names collected so far (the next round starts empty).
    pub fn take(&mut self) -> Vec<String> {
        std::mem::take(&mut self.named)
    }
}

/// Which instances get `check_health`: those whose name a finished job mentions, and those alerting (red or amber) now.
pub fn recheck_ids(
    instances: &[Value],
    named: &[String],
    health: &Map<String, Value>,
) -> Vec<String> {
    instances
        .iter()
        .filter(|i| {
            let id = s(i, "id");
            let alerting = health
                .get(id)
                .is_some_and(|h| matches!(s(h, "worst"), "red" | "amber"));
            let name = s(i, "name");
            alerting || (!name.is_empty() && named.iter().any(|n| n.contains(name)))
        })
        .map(|i| s(i, "id").to_string())
        .collect()
}

pub fn list_call() -> Call {
    call("list_instances", vec![])
}
pub fn check_call(id: &str) -> Call {
    call("check_health", vec![id.into()])
}
pub fn summaries_call(ids: &[String]) -> Call {
    call(
        "health_summaries",
        vec![ids.iter().map(|i| Value::String(i.clone())).collect()],
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn one_round_per_burst_of_ended_jobs() {
        let mut w = Watch::default();
        assert!(!w.on_task(&json!({"id": "1", "state": "running", "name": "Repair A"})));
        assert!(
            w.on_task(&json!({"id": "1", "state": "done", "name": "Repair A"})),
            "the first ended job arms the timer"
        );
        assert!(
            !w.on_task(&json!({"id": "1", "state": "done", "name": "Repair A"})),
            "a task counts once"
        );
        assert!(
            !w.on_task(&json!({"id": "2", "state": "error", "name": "Reinstall B"})),
            "the second joins the round"
        );
        assert!(
            !w.on_task(&json!({"id": "3", "state": "done", "name": "Launching C"})),
            "launches are not re-checked"
        );
        assert_eq!(
            w.take(),
            vec!["Repair A".to_string(), "Reinstall B".to_string()]
        );
        assert!(
            w.on_task(&json!({"id": "4", "state": "cancelled", "name": "X"})),
            "a new round"
        );
    }

    #[test]
    fn named_and_alerting_instances_are_checked() {
        let list = vec![
            json!({"id": "a", "name": "Alpha"}),
            json!({"id": "b", "name": "Beta"}),
            json!({"id": "c", "name": "Gamma"}),
            json!({"id": "d", "name": ""}),
        ];
        let mut health = Map::new();
        health.insert("b".to_string(), json!({"worst": "amber"}));
        health.insert("c".to_string(), json!({"worst": "blue"}));
        let ids = recheck_ids(&list, &["Repair Alpha".to_string()], &health);
        assert_eq!(
            ids,
            vec!["a", "b"],
            "Alpha is named, Beta alerts; a tip does not count; an empty name matches nothing"
        );
    }

    #[test]
    fn calls_match_the_js() {
        for n in ["list_instances", "check_health", "health_summaries"] {
            assert!(
                crate::u7::testing::js_calls("components/health.js", n),
                "{n}"
            );
        }
        assert_eq!(check_call("x").args, vec![json!("x")]);
        assert_eq!(summaries_call(&["a".into()]).args, vec![json!(["a"])]);
        assert_eq!(list_call().name, "list_instances");
    }
}
