//! tests/fakemsa.py and tests/fakeely.py, driven through tools/rust_ledger/fake_ctl.py.

#![allow(dead_code)]

use serde_json::{json, Value};
use std::io::{BufRead, BufReader, Write};
use std::process::{Child, ChildStdin, ChildStdout, Command, Stdio};
use std::sync::Mutex;

pub struct Fake {
    pub first: Value,
    io: Mutex<(ChildStdin, BufReader<ChildStdout>)>,
    child: Child,
}

impl Fake {
    pub fn start(kind: &str) -> Option<Self> {
        let script = vx_core::testing::repo_root().join("tools/rust_ledger/fake_ctl.py");
        let mut child = match Command::new("python3")
            .arg(script)
            .arg(kind)
            .env("NO_PROXY", "127.0.0.1")
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn()
        {
            Ok(c) => c,
            Err(e) => {
                if std::env::var("VX_REQUIRE_ORACLE").as_deref() == Ok("1") {
                    panic!("python fakes required: {e}");
                }
                eprintln!("SKIPPING: python fakes unavailable ({e})");
                return None;
            }
        };
        let stdin = child.stdin.take().unwrap();
        let mut out = BufReader::new(child.stdout.take().unwrap());
        let mut line = String::new();
        out.read_line(&mut line).ok()?;
        vx_net::hosts::allow_loopback_for_tests(true);
        Some(Self {
            first: serde_json::from_str(&line).ok()?,
            io: Mutex::new((stdin, out)),
            child,
        })
    }

    pub fn base(&self) -> String {
        self.first["base"].as_str().unwrap().to_string()
    }

    fn cmd(&self, v: Value) -> Value {
        let mut io = self.io.lock().unwrap();
        writeln!(io.0, "{v}").unwrap();
        io.0.flush().unwrap();
        let mut line = String::new();
        io.1.read_line(&mut line).unwrap();
        serde_json::from_str(&line).unwrap()
    }

    pub fn set(&self, attr: &str, value: Value) {
        self.cmd(json!({"op": "set", "attr": attr, "value": value}));
    }
    pub fn get(&self, attr: &str) -> Value {
        self.cmd(json!({"op": "get", "attr": attr}))["value"].clone()
    }
    pub fn add(&self, attr: &str, value: Value) {
        self.cmd(json!({"op": "add", "attr": attr, "value": value}));
    }
    pub fn setitem(&self, attr: &str, key: &str, value: Value) {
        self.cmd(json!({"op": "setitem", "attr": attr, "key": key, "value": value}));
    }
    /// Ely.by's skin becomes a picture of this size.
    pub fn png(&self, w: u32, h: u32) {
        self.cmd(json!({"op": "png", "w": w, "h": h}));
    }
    /// The network goes away (Python's `msa.stop()`).
    pub fn stop(&self) {
        self.cmd(json!({"op": "stop"}));
    }
    pub fn users(&self, value: Value) {
        self.cmd(json!({"op": "users", "value": value}));
    }
}

impl Drop for Fake {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}
