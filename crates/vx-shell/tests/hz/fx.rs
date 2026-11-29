//! The Python fixture builders (tools/rust_ledger/horizon_fx.py), shared by the vx-shell and vx-horizon test files.

#![allow(dead_code)]

use base64::Engine;
use serde_json::{json, Value};
use std::io::{BufRead, BufReader, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, ChildStdin, ChildStdout, Command, Stdio};
use std::sync::Mutex;

pub fn b64(b: &[u8]) -> String {
    base64::engine::general_purpose::STANDARD.encode(b)
}

pub fn unb64(v: &Value) -> Vec<u8> {
    base64::engine::general_purpose::STANDARD
        .decode(v["b64"].as_str().expect("bytes answer"))
        .unwrap()
}

pub fn sha256(b: &[u8]) -> String {
    use sha2::Digest;
    hex::encode(sha2::Sha256::digest(b))
}

/// The Python fixture builders, one process per test.
pub struct Fx {
    io: Mutex<(ChildStdin, BufReader<ChildStdout>)>,
    child: Child,
}

impl Fx {
    pub fn start() -> Option<Self> {
        let script = vx_core::testing::repo_root().join("tools/rust_ledger/horizon_fx.py");
        let mut child = match Command::new(std::env::var("VX_PYTHON").unwrap_or("python3".into()))
            .arg(script)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn()
        {
            Ok(c) => c,
            Err(e) => {
                if std::env::var("VX_REQUIRE_ORACLE").as_deref() == Ok("1") {
                    panic!("python fixtures required: {e}");
                }
                eprintln!("SKIPPING: python fixtures unavailable ({e})");
                return None;
            }
        };
        let stdin = child.stdin.take().unwrap();
        let out = BufReader::new(child.stdout.take().unwrap());
        Some(Self {
            io: Mutex::new((stdin, out)),
            child,
        })
    }

    fn ask(&self, req: Value) -> Value {
        let mut io = self.io.lock().unwrap();
        writeln!(io.0, "{req}").unwrap();
        io.0.flush().unwrap();
        let mut line = String::new();
        io.1.read_line(&mut line).unwrap();
        let v: Value = serde_json::from_str(&line)
            .unwrap_or_else(|_| panic!("fixture answer for {req}: {line}"));
        if let Some(r) = v.get("raised") {
            panic!("fixture raised for {req}: {r}");
        }
        v["r"].clone()
    }

    pub fn call(&self, module: &str, f: &str, args: Value, kwargs: Value) -> Value {
        self.ask(json!({"op": "call", "mod": module, "fn": f, "args": args, "kwargs": kwargs}))
    }

    pub fn set(&self, module: &str, name: &str, value: Value) {
        self.ask(json!({"op": "set", "mod": module, "name": name, "value": value}));
    }

    pub fn attr(&self, module: &str, name: &str) -> Value {
        self.ask(json!({"op": "attr", "mod": module, "name": name}))
    }

    /// `nativefx.hnmod(path, **kw)`
    pub fn hnmod(&self, path: &Path, kw: Value) -> PathBuf {
        self.call(
            "nativefx",
            "hnmod",
            json!([{"path": path.to_string_lossy()}]),
            kw,
        );
        path.to_path_buf()
    }

    /// `fakehorizon.sign(seed, message)`
    pub fn sign(&self, seed: &[u8], message: &[u8]) -> Vec<u8> {
        unb64(&self.call(
            "fakehorizon",
            "sign",
            json!([{"b64": b64(seed)}, {"b64": b64(message)}]),
            json!({}),
        ))
    }

    /// `fakehorizon.archive(api=..., client_options=...)`
    pub fn archive(&self, kw: Value) -> Vec<u8> {
        unb64(&self.call("fakehorizon", "archive", json!([]), kw))
    }

    pub fn public(&self) -> String {
        self.attr("fakehorizon", "PUBLIC")
            .as_str()
            .unwrap()
            .to_string()
    }

    /// `nativefx.minisig(data, **kw)`
    pub fn minisig(&self, data: &[u8], kw: Value) -> String {
        self.call("nativefx", "minisig", json!([{"b64": b64(data)}]), kw)
            .as_str()
            .unwrap()
            .to_string()
    }

    pub fn registry_entry(&self, path: &Path, mod_id: &str, url: &str, kw: Value) -> Value {
        self.call(
            "nativefx",
            "registry_entry",
            json!([{"path": path.to_string_lossy()}, mod_id, url]),
            kw,
        )
    }
}

impl Drop for Fx {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}
