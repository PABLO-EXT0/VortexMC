//! Shared by the Horizon test files: the Python fixtures (tools/rust_ledger/horizon_fx.py), the fake file server, the
//! wired app, and the conftest-style setup of tests/test_horizon.py and tests/nativefx_api.py.

#![allow(dead_code)]

use base64::Engine;
use serde_json::{json, Value};
use sha2::Digest;
use std::io::{BufRead, BufReader, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, ChildStdin, ChildStdout, Command, Stdio};
use std::sync::{Arc, Mutex};
use vx_shell::app::App;

#[path = "../../../vx-net/tests/fake/mod.rs"]
pub mod fake;

pub fn b64(b: &[u8]) -> String {
    base64::engine::general_purpose::STANDARD.encode(b)
}

pub fn unb64(v: &Value) -> Vec<u8> {
    base64::engine::general_purpose::STANDARD
        .decode(v["b64"].as_str().expect("bytes answer"))
        .unwrap()
}

pub fn sha256(b: &[u8]) -> String {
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

/// Like Python's conftest: Microsoft sign-in off unless a test turns it on, and never the real keychain.
pub fn app(home: &Path) -> App {
    std::env::set_var("VORTEX_MS_LOGIN", "0");
    std::env::set_var("VORTEXMC_TOKEN_STORE", "memory");
    App::build(vx_core::context::AppContext::create(Some(home.to_path_buf())).unwrap())
}

pub fn call(app: &App, method: &str, args: Value) -> Value {
    vx_shell::dispatch::dispatch(&app.registry, method, args.as_array().unwrap().clone())
}

/// `data` of a successful call.
pub fn ok(app: &App, method: &str, args: Value) -> Value {
    let r = call(app, method, args);
    assert_eq!(r["ok"], true, "{method}: {r}");
    r["data"].clone()
}

/// The error of a failed call.
pub fn err(app: &App, method: &str, args: Value) -> Value {
    let r = call(app, method, args);
    assert_eq!(r["ok"], false, "{method} should fail: {r}");
    r["error"].clone()
}

pub fn wait(app: &App, task: &Value) -> Arc<vx_core::tasks::Task> {
    let t = app.ctx.tasks.get(task["id"].as_str().unwrap()).unwrap();
    for _ in 0..1200 {
        if t.finished() {
            return t;
        }
        std::thread::sleep(std::time::Duration::from_millis(25));
    }
    panic!("task never finished");
}

/// A Python-script program the tests run.
pub fn script(path: &Path, body: &str) {
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(path, body).unwrap();
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o755)).unwrap();
    }
}

/// `nativefx.base_build`: an installed, prepared base without going through a release.
pub fn base_build(app: &App, fx: &Fx, build_id: &str) -> Value {
    let h = &app.horizon.horizon;
    let folder = h.build_dir(build_id).unwrap();
    std::fs::create_dir_all(&folder).unwrap();
    script(
        &folder.join("horizon-client"),
        "#!/bin/sh\necho plain game\n",
    );
    std::fs::write(folder.join("horizon-server"), "server").unwrap();
    let options: Vec<Value> = fx
        .attr("fakehorizon", "CLIENT_OPTIONS")
        .as_array()
        .unwrap()
        .iter()
        .map(|n| json!({"name": n}))
        .collect();
    let meta = json!({"id": build_id, "title": "Nightly 2026-11-03", "installed": 1.0, "horizon": "0.2", "launch_api": "0.1.0",
        "minecraft": "26.3", "java_major": 25, "client": {"options": options}, "prepare": {}});
    std::fs::write(folder.join("vortexmc-build.json"), meta.to_string()).unwrap();
    let prepared = h.prepared_dir(build_id).unwrap();
    std::fs::create_dir_all(&prepared).unwrap();
    std::fs::write(prepared.join("horizon-resources.json"), "{}").unwrap();
    meta
}

pub const BASE: &str = "nightly-2026-11-03-abc1234";
pub const A: &str = "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa";
pub const B: &str = "bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb";
pub const MIX: &str = "cccccccccccccccccccccccccccccccccccccccc";

/// tests/nativefx_api.py `hz`: the app around a fake toolchain, a prepared base, no GitHub and an empty registry.
pub struct Hz {
    pub dir: tempfile::TempDir,
    pub app: App,
    pub fx: Fx,
    pub base: Value,
}

impl Hz {
    pub fn tmp(&self) -> PathBuf {
        self.dir.path().join("t")
    }
    pub fn native(&self) -> &Arc<vx_horizon::native::HorizonNative> {
        &self.app.horizon.native
    }
    pub fn make(&self, name: &str) -> String {
        self.make_on(name, "native")
    }
    pub fn make_on(&self, name: &str, channel: &str) -> String {
        let made = self
            .app
            .launch
            .instances
            .create(vx_game::instances::CreateSpec {
                name: &json!(name),
                mc_version: "26.3",
                memory_mb: &json!(4096),
                kind: "horizon",
                loader: "",
                loader_version: "",
                channel,
                fast: false,
            })
            .unwrap();
        made["id"].as_str().unwrap().to_string()
    }
    pub fn game(&self, iid: &str) -> PathBuf {
        self.app.launch.instances.folder(iid).unwrap()
    }
    pub fn store(&self, iid: &str) -> vx_horizon::store::ModStore {
        vx_horizon::store::ModStore::new(self.game(iid))
    }
    /// `add_mod(hz, iid, mod_id, **kw)`
    pub fn add_mod(&self, iid: &str, mod_id: &str, kw: Value) -> vx_horizon::bundle::Info {
        let mut kw = kw;
        kw["mod_id"] = json!(mod_id);
        let path = self
            .fx
            .hnmod(&self.tmp().join(format!("{mod_id}-src.hnmod")), kw);
        self.store(iid)
            .add(&path, &json!({"source": "local"}), "")
            .unwrap()
    }
    pub fn index(&self, projects: Value, revoked: Value) {
        *self.native().registry.index_override.lock().unwrap() =
            Some(json!({"schema": 1, "projects": projects, "revoked": revoked}));
    }
    pub fn token(&self, iid: &str) -> String {
        let review = ok(&self.app, "horizon_native_review", json!([iid]));
        ok(
            &self.app,
            "horizon_native_confirm",
            json!([review["review_id"], review["fingerprint"], true]),
        )
        .as_str()
        .unwrap()
        .to_string()
    }
    /// Review, confirm, build, wait: the task and its result.
    pub fn build(&self, iid: &str) -> Arc<vx_core::tasks::Task> {
        let t = self.token(iid);
        let started = ok(&self.app, "horizon_native_build", json!([iid, t]));
        wait(&self.app, &started)
    }
    pub fn layout(&self) -> vx_horizon::pipeline::Layout {
        self.native().builder.at.clone()
    }
    pub fn versions(&self) -> Vec<PathBuf> {
        let mut v: Vec<PathBuf> = std::fs::read_dir(self.layout().versions())
            .map(|r| r.flatten().map(|e| e.path()).collect())
            .unwrap_or_default();
        v.sort();
        v
    }
    pub fn mode(&self, mode: &str) {
        std::fs::write(self.layout().root.join("fake-mode"), mode).unwrap();
    }
    pub fn tool_log(&self) -> Vec<Value> {
        std::fs::read_to_string(self.layout().root.join("tools.log"))
            .unwrap_or_default()
            .lines()
            .map(|l| serde_json::from_str(l).unwrap())
            .collect()
    }
}

/// `nativefx.install_fake_toolchain` + the `hz` fixture.
pub fn hz() -> Option<Hz> {
    let fx = Fx::start()?;
    let dir = tempfile::tempdir().unwrap();
    std::fs::create_dir_all(dir.path().join("t")).unwrap();
    let app = app(&dir.path().join("home"));
    let base = base_build(&app, &fx, BASE);
    let h = &app.horizon;
    *h.horizon.check_hook.lock().unwrap() = Some(Box::new(|_| Ok(None)));
    let native = &h.native;
    *native.toolchains.target.lock().unwrap() = Some("x86_64-unknown-linux-gnu".into());
    let chain = native.toolchains.dir();
    script(
        &chain.join("bin").join("cargo"),
        &format!(
            "#!/usr/bin/env python3\n{}",
            fx.attr("nativefx", "FAKE_CARGO").as_str().unwrap()
        ),
    );
    std::fs::write(chain.join(".installed"), "1.99.1").unwrap();
    *native.toolchains.prereq_hook.lock().unwrap() = Some(Box::new(|| None));
    *native.admin.lock().unwrap() = Box::new(|| false);
    *native.builder.commit_tree_hook.lock().unwrap() = Some(Box::new(|_repo, _commit, folder| {
        std::fs::create_dir_all(folder.join("crates").join("horizon-mixins-cli")).unwrap();
        std::fs::write(
            folder.join("Cargo.toml"),
            "[workspace]\n[profile.fast]\ninherits = \"release\"\n",
        )
        .unwrap();
        std::fs::write(folder.join("Cargo.lock"), "version = 4\n").unwrap();
        Ok(folder.to_path_buf())
    }));
    *native.commit_of.lock().unwrap() = Box::new(|_, _| {
        Ok(json!({"sha": A, "commit": {"committer": {"date": "2026-01-01T00:00:00Z"}}}))
    });
    *native.registry.index_override.lock().unwrap() =
        Some(json!({"schema": 1, "projects": [], "revoked": []}));
    Some(Hz { dir, app, fx, base })
}

#[macro_export]
macro_rules! hz {
    () => {
        match hz::hz() {
            Some(h) => h,
            None => return,
        }
    };
}
