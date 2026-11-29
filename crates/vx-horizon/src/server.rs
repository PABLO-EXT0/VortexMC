//! A Horizon dedicated server, driven through `horizon-server` (horizon_server.py, a stable upstream API). Its
//! supervisor keeps the server up on its own, so it outlives the launcher.

use crate::runtime::{setup_err, Horizon};
use regex::Regex;
use serde_json::{json, Value};
use std::path::PathBuf;
use std::sync::{Arc, LazyLock};
use std::time::Duration;
use vx_core::{VxError, VxResult};

static WORLD: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^[A-Za-z0-9 _-]{1,48}$").unwrap());
pub const QUICK: Duration = Duration::from_secs(30);
/// `start` waits for the game; upstream's own update timeout is 300 s
pub const START: Duration = Duration::from_secs(330);

pub struct HorizonServer {
    pub folder: PathBuf,
    pub horizon: Arc<Horizon>,
}

struct Out {
    code: i32,
    stdout: String,
    stderr: String,
}

impl HorizonServer {
    fn program(&self) -> VxResult<(PathBuf, Value)> {
        let build = self.horizon.build("")?;
        let program = self
            .horizon
            .program(build["id"].as_str().unwrap_or(""), "horizon-server")?;
        if !program.is_file() {
            return Err(setup_err("This Horizon build has no dedicated server"));
        }
        Ok((program, build))
    }

    fn run(&self, args: &[&str], timeout: Duration) -> VxResult<Out> {
        let (program, _) = self.program()?;
        std::fs::create_dir_all(&self.folder).map_err(|e| crate::fs_err(&e, &self.folder))?;
        let mut argv = vec![
            program.to_string_lossy().into_owned(),
            "--dir".into(),
            self.folder.to_string_lossy().into_owned(),
        ];
        argv.extend(args.iter().map(|a| a.to_string()));
        let ran =
            crate::run_capture(&argv, std::path::Path::new("."), timeout, None).map_err(|e| {
                if e.contains("timed out") {
                    VxError::error(format!("horizon-server {} did not finish in time", args[0]))
                } else {
                    VxError::error(format!("Could not run horizon-server: {e}"))
                }
            })?;
        Ok(Out {
            code: ran.code,
            stdout: String::from_utf8_lossy(&ran.stdout).into_owned(),
            stderr: String::from_utf8_lossy(&ran.stderr).into_owned(),
        })
    }

    fn must(&self, args: &[&str], timeout: Duration) -> VxResult<String> {
        let res = self.run(args, timeout)?;
        if res.code != 0 {
            let text = if res.stderr.is_empty() {
                &res.stdout
            } else {
                &res.stderr
            };
            let last = text.trim().lines().last().map(String::from);
            return Err(VxError::error(
                last.unwrap_or_else(|| format!("horizon-server {} failed", args[0])),
            ));
        }
        Ok(res.stdout)
    }

    pub fn configured(&self) -> bool {
        self.folder.join("server.toml").is_file()
    }

    pub fn status(&self) -> VxResult<Value> {
        let mut out = json!({"available": false, "configured": self.configured(), "phase": "stopped", "tps": null});
        match self.program() {
            Err(e) if e.code == "horizon_setup" => return Ok(out),
            Err(e) => return Err(e),
            Ok(_) => {}
        }
        out["available"] = json!(true);
        if out["configured"] != true {
            return Ok(out);
        }
        let res = self.run(&["status", "--json"], QUICK)?;
        let data: Value = if res.code == 0 {
            serde_json::from_str(&res.stdout).unwrap_or(json!({}))
        } else {
            json!({})
        };
        if data.is_object() {
            out["phase"] = json!(if vx_core::bridge::truthy(&data["phase"]) {
                crate::pystr(&data["phase"])
            } else {
                "stopped".into()
            });
            out["tps"] = if data["game"].is_object() {
                data["game"].get("tps").cloned().unwrap_or(Value::Null)
            } else {
                Value::Null
            };
        }
        Ok(out)
    }

    pub fn setup(&self, eula: bool, world: &str, port: i64, offline: bool) -> VxResult<Value> {
        if !eula {
            return Err(VxError::validation("Agree to the Minecraft EULA first"));
        }
        if !WORLD.is_match(world) {
            return Err(VxError::validation(
                "World names are letters, digits, spaces, _ or -",
            ));
        }
        let (_, build) = self.program()?;
        if build["prepared"] != true {
            return Err(setup_err("Prepare Horizon's resources first"));
        }
        let port = port.to_string();
        let mut args = vec!["init", "--eula", "--yes", "--world", world, "--port", &port];
        if offline {
            args.push("--offline");
        }
        self.must(&args, QUICK)?;
        let res = format!(
            "engine.resources={}",
            self.horizon
                .prepared_dir(build["id"].as_str().unwrap_or(""))?
                .to_string_lossy()
        );
        self.must(&["config", "set", &res], QUICK)?;
        self.status()
    }

    pub fn start(&self) -> VxResult<()> {
        self.must(&["start"], START).map(|_| ())
    }

    pub fn stop(&self) -> VxResult<()> {
        self.must(&["stop"], START).map(|_| ())
    }

    pub fn logs(&self) -> VxResult<Vec<String>> {
        Ok(vx_content::textconfig::splitlines(
            &self.run(&["logs", "-n", "200"], QUICK)?.stdout,
            false,
        ))
    }

    pub fn command(&self, text: &str) -> VxResult<String> {
        let words: Vec<&str> = text
            .trim()
            .trim_start_matches('/')
            .split_whitespace()
            .collect();
        if words.is_empty() {
            return Err(VxError::validation("Type a command"));
        }
        let mut args = vec!["cmd"];
        args.extend(words);
        self.must(&args, QUICK)
    }
}
