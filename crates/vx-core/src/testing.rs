//! Test support shared by every crate: the Python oracle (tools/rust_ledger/py_oracle.py) for contract tests.
//!
//! Contract tests send the same input to Python and Rust and require identical output. When `python3` (or the
//! `vortexmc` package) is missing, `Oracle::start` returns None and the test prints why and passes vacuously, unless
//! `VX_REQUIRE_ORACLE=1` (set in CI) makes that a failure.

use serde_json::Value;
use std::io::{BufRead, BufReader, Write};
use std::path::PathBuf;
use std::process::{Child, ChildStdin, ChildStdout, Command, Stdio};

pub struct Oracle {
    child: Child,
    stdin: ChildStdin,
    stdout: BufReader<ChildStdout>,
}

/// The repository root (crates/<name>/.. /..).
pub fn repo_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .canonicalize()
        .unwrap()
}

impl Oracle {
    pub fn start() -> Option<Self> {
        let script = repo_root().join("tools/rust_ledger/py_oracle.py");
        let python = std::env::var("VX_PYTHON").unwrap_or_else(|_| "python3".into());
        let spawned = Command::new(python)
            .arg(script)
            .env("PYTHONIOENCODING", "utf-8")
            .env("LOGNAME", "vxtester")
            .env("USER", "vxtester")
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::inherit())
            .spawn();
        match spawned {
            Ok(mut child) => {
                let stdin = child.stdin.take().unwrap();
                let stdout = BufReader::new(child.stdout.take().unwrap());
                let mut o = Oracle {
                    child,
                    stdin,
                    stdout,
                };
                if o.try_call(&serde_json::json!({"op": "defaults"})).is_some() {
                    return Some(o);
                }
                Self::missing("the Python oracle did not answer")
            }
            Err(e) => Self::missing(&e.to_string()),
        }
    }

    fn missing(why: &str) -> Option<Self> {
        if std::env::var("VX_REQUIRE_ORACLE").as_deref() == Ok("1") {
            panic!("Python oracle required but unavailable: {why}");
        }
        eprintln!("SKIPPING contract test: Python oracle unavailable ({why})");
        None
    }

    fn try_call(&mut self, req: &Value) -> Option<Value> {
        writeln!(self.stdin, "{}", serde_json::to_string(req).ok()?).ok()?;
        self.stdin.flush().ok()?;
        let mut line = String::new();
        self.stdout.read_line(&mut line).ok()?;
        serde_json::from_str(&line).ok()
    }

    /// The oracle's result (`r`), panicking if Python raised.
    pub fn call(&mut self, req: Value) -> Value {
        let out = self.try_call(&req).expect("oracle answered");
        if let Some(r) = out.get("raised") {
            panic!("oracle raised for {req}: {r}");
        }
        out["r"].clone()
    }
}

impl Drop for Oracle {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

/// Deterministic xorshift for fuzzed inputs (same sequence on every run and platform).
pub struct Rng(pub u64);

impl Rng {
    pub fn next_u64(&mut self) -> u64 {
        let mut x = self.0;
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        self.0 = x;
        x
    }
    pub fn below(&mut self, n: usize) -> usize {
        (self.next_u64() % n as u64) as usize
    }
    pub fn pick<'a, T>(&mut self, xs: &'a [T]) -> &'a T {
        &xs[self.below(xs.len())]
    }
    pub fn chance(&mut self, pct: u64) -> bool {
        self.next_u64() % 100 < pct
    }
}
