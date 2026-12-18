//! The status lines of a watched task: the line while it runs, and the line for one that did not finish.
use serde_json::Value;

/// The line under the row while a task runs: its message, with the percentage when it has one.
pub fn progress_line(event: &Value) -> String {
    let message = event["message"]
        .as_str()
        .map(str::trim)
        .filter(|m| !m.is_empty())
        .unwrap_or("Working");
    match event["progress"].as_f64() {
        Some(p) => format!("{message} ({:.0}%)", (p * 100.0).clamp(0.0, 100.0)),
        None => format!("{message}…"),
    }
}

/// The line for a task that did not finish: its error, else the fallback. A cancelled task says so.
pub fn failure_line(event: &Value, fallback: &str) -> String {
    if event["state"].as_str() == Some("cancelled") {
        return "Cancelled.".into();
    }
    match event["error"].as_str().map(str::trim) {
        Some(e) if !e.is_empty() && e.ends_with(['.', '!', '?']) => e.into(),
        Some(e) if !e.is_empty() => format!("{e}."),
        _ => fallback.into(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn progress_and_failure_lines_read_the_task() {
        assert_eq!(
            progress_line(&json!({"message": "Reading the new version", "progress": 0.25})),
            "Reading the new version (25%)"
        );
        assert_eq!(progress_line(&json!({"message": " "})), "Working…");
        assert_eq!(
            failure_line(&json!({"state": "cancelled"}), "Fallback."),
            "Cancelled."
        );
        assert_eq!(
            failure_line(
                &json!({"state": "error", "error": "Stop the game first"}),
                "Fallback."
            ),
            "Stop the game first."
        );
        assert_eq!(
            failure_line(&json!({"state": "error"}), "Could not update."),
            "Could not update."
        );
    }
}
