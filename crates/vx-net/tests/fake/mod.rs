//! The Python test suite's fake server (tests/fakeserver.py), driven through tools/rust_ledger/fakeserver_ctl.py, so
//! the Rust tests run against exactly the fixture the Python tests use.

#![allow(dead_code)]

use base64::Engine;
use serde_json::{json, Value};
use std::io::{BufRead, BufReader, Write};
use std::process::{Child, ChildStdin, ChildStdout, Command, Stdio};
use std::sync::Mutex;

pub struct FakeServer {
    pub base: String,
    io: Mutex<(ChildStdin, BufReader<ChildStdout>)>,
    child: Child,
}

impl FakeServer {
    pub fn start() -> Option<Self> {
        let script = vx_core::testing::repo_root().join("tools/rust_ledger/fakeserver_ctl.py");
        let mut child = match Command::new(std::env::var("VX_PYTHON").unwrap_or("python3".into()))
            .arg(script)
            .env("NO_PROXY", "127.0.0.1,localhost")
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn()
        {
            Ok(c) => c,
            Err(e) => {
                if std::env::var("VX_REQUIRE_ORACLE").as_deref() == Ok("1") {
                    panic!("python fake server required: {e}");
                }
                eprintln!("SKIPPING: python fake server unavailable ({e})");
                return None;
            }
        };
        let stdin = child.stdin.take().unwrap();
        let mut out = BufReader::new(child.stdout.take().unwrap());
        let mut line = String::new();
        out.read_line(&mut line).ok()?;
        let base = serde_json::from_str::<Value>(&line).ok()?["base"]
            .as_str()?
            .to_string();
        vx_net::hosts::allow_loopback_for_tests(true);
        Some(Self {
            base,
            io: Mutex::new((stdin, out)),
            child,
        })
    }

    fn cmd(&self, v: Value) -> Value {
        let mut io = self.io.lock().unwrap();
        writeln!(io.0, "{v}").unwrap();
        io.0.flush().unwrap();
        let mut line = String::new();
        io.1.read_line(&mut line).unwrap();
        serde_json::from_str(&line).unwrap()
    }

    pub fn file(&self, path: &str, body: &[u8]) {
        self.cmd(json!({"op": "file", "path": path, "b64": base64::engine::general_purpose::STANDARD.encode(body)}));
    }
    pub fn faults(&self, path: &str, faults: Value) {
        self.cmd(json!({"op": "fault", "path": path, "faults": faults}));
    }
    pub fn etag(&self, path: &str, tag: &str) {
        self.cmd(json!({"op": "etag", "path": path, "tag": tag}));
    }
    pub fn redirect(&self, path: &str, to: &str) {
        self.cmd(json!({"op": "redirect", "path": path, "to": to}));
    }
    pub fn latency(&self, seconds: f64) {
        self.cmd(json!({"op": "latency", "seconds": seconds}));
    }
    pub fn post(&self, path: &str, reply: Value) {
        self.cmd(json!({"op": "post", "path": path, "reply": reply}));
    }
    pub fn reset_seen(&self) {
        self.cmd(json!({"op": "reset_seen"}));
    }
    pub fn state(&self) -> Value {
        self.cmd(json!({"op": "state"}))
    }
    /// Every request the server saw: (path with query, lower-cased headers).
    pub fn seen(&self) -> Vec<(String, Value)> {
        self.state()["seen"]
            .as_array()
            .unwrap()
            .iter()
            .map(|p| (p[0].as_str().unwrap().to_string(), p[1].clone()))
            .collect()
    }
    pub fn hits(&self, path: &str) -> i64 {
        self.state()["hits"][path].as_i64().unwrap_or(0)
    }
    pub fn ranges(&self) -> Vec<String> {
        self.state()["ranges"]
            .as_array()
            .unwrap()
            .iter()
            .map(|r| r.as_str().unwrap().to_string())
            .collect()
    }
}

impl Drop for FakeServer {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

#[macro_export]
macro_rules! server {
    () => {
        match fake::FakeServer::start() {
            Some(s) => s,
            None => return,
        }
    };
}
