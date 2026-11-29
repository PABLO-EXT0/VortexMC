//! Running horizon-prepare and following its progress (horizon_prepare.py).

use crate::Span;
use serde_json::Value;
use std::collections::VecDeque;
use std::io::{BufRead, BufReader};
use std::path::Path;
use std::process::{Command, Stdio};
use std::sync::{Arc, Mutex};
use std::time::Duration;
use vx_core::{VxError, VxResult};

pub const STOP_WAIT: Duration = Duration::from_secs(5);

/// Follows `--progress json`: one JSON object per stdout line, human text on stderr.
pub fn run_preparer(command: &[String], cwd: &Path, task: &Span, span: (f64, f64)) -> VxResult<()> {
    let mut cmd = Command::new(&command[0]);
    cmd.args(&command[1..])
        .current_dir(cwd)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    vx_core::proc::with_child_env(&mut cmd);
    vx_core::proc::spawn_flags(&mut cmd);
    let mut child = cmd
        .spawn()
        .map_err(|e| VxError::error(format!("Could not start horizon-prepare: {e}")))?;
    let (stdout, stderr) = (child.stdout.take().unwrap(), child.stderr.take().unwrap());
    let child = Arc::new(Mutex::new(child));
    let tail: Arc<Mutex<VecDeque<String>>> = Arc::default();
    let mut failure = String::new();
    let code = std::thread::scope(|s| {
        let t2 = tail.clone();
        let reader = s.spawn(move || {
            for line in BufReader::new(stderr).lines().map_while(Result::ok) {
                let mut t = t2.lock().unwrap();
                if t.len() == 8 {
                    t.pop_front();
                }
                t.push_back(line.trim_end().to_string());
            }
        });
        let c2 = child.clone();
        s.spawn(move || loop {
            {
                let mut c = c2.lock().unwrap();
                if !matches!(c.try_wait(), Ok(None)) {
                    return;
                }
                if task.cancelled() {
                    vx_core::proc::stop_tree(&mut c, STOP_WAIT);
                    return;
                }
            }
            std::thread::sleep(Duration::from_millis(200));
        });
        let mut out = BufReader::new(stdout);
        let mut raw = Vec::new();
        loop {
            raw.clear();
            match out.read_until(b'\n', &mut raw) {
                Ok(0) | Err(_) => break,
                Ok(_) => {}
            }
            let text = String::from_utf8_lossy(&raw);
            let Ok(Value::Object(line)) = serde_json::from_str::<Value>(&text) else {
                continue;
            };
            let progress = match line.get("fraction") {
                Some(Value::Number(n)) => n.as_f64().map(|f| span.0 + (span.1 - span.0) * f),
                _ => None,
            };
            if let Some(Value::String(e)) = line.get("error") {
                failure = e.clone();
            }
            task.update(progress, line.get("message").and_then(Value::as_str));
        }
        let code = loop {
            if let Ok(Some(st)) = child.lock().unwrap().try_wait() {
                break st.code().unwrap_or(-1);
            }
            std::thread::sleep(Duration::from_millis(20));
        };
        let _ = reader.join();
        code
    });
    if task.cancelled() {
        return Err(VxError::cancelled("Cancelled"));
    }
    if code != 0 {
        let tail = tail.lock().unwrap();
        tracing::warn!(
            "horizon-prepare exited with {code}: {}",
            tail.iter().cloned().collect::<Vec<_>>().join(" | ")
        );
        let last = tail.back().cloned();
        return Err(VxError::error(if !failure.is_empty() {
            failure
        } else {
            last.unwrap_or_else(|| format!("horizon-prepare stopped with code {code}"))
        }));
    }
    Ok(())
}
