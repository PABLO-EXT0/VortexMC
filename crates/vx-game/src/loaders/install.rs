//! services/loader_install.py: a loader's version profile, from a JSON download (Fabric, Quilt) or the official
//! installer (Forge, NeoForge).

use super::meta::{display, Endpoints};
use regex::Regex;
use serde_json::{json, Value};
use std::io::{BufRead, BufReader};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::{mpsc, LazyLock};
use std::time::{Duration, Instant};
use vx_core::tasks::Task;
use vx_core::{VxError, VxResult};
use vx_net::downloader::{Downloader, Item, RunOpts};
use vx_net::net::{fetch_bytes, MAX_BYTES};

pub const INSTALLER_TIMEOUT: Duration = Duration::from_secs(30 * 60);
pub const TAIL_LINES: usize = 12;
static SHA1: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\b[0-9a-f]{40}\b").unwrap());

pub fn check_profile(data: &Value, name: &str) -> VxResult<()> {
    if !data.is_object()
        || !vx_core::bridge::truthy(&data["mainClass"])
        || !data["libraries"].is_array()
    {
        return Err(VxError::error(format!(
            "The {name} profile is damaged or unsupported"
        )));
    }
    Ok(())
}

/// The launcher profile Fabric or Quilt generates for this pair, and its raw bytes.
pub fn fetch_profile(
    ep: &Endpoints,
    loader: &str,
    mc: &str,
    version: &str,
) -> VxResult<(Value, Vec<u8>)> {
    let base = if loader == "fabric" {
        &ep.fabric
    } else {
        &ep.quilt
    };
    let name = display(loader);
    let raw = match fetch_bytes(
        &format!("{base}/versions/loader/{mc}/{version}/profile/json"),
        2,
        MAX_BYTES,
    ) {
        Ok(r) => r,
        Err(e) if e.message.contains("replied 4") => {
            return Err(VxError::not_found(format!(
                "{name} {version} is not available for Minecraft {mc}"
            )))
        }
        Err(e) => return Err(e),
    };
    let data: Value = serde_json::from_slice(&raw)
        .map_err(|_| VxError::network(format!("{name} sent an invalid profile")))?;
    check_profile(&data, name)?;
    Ok((data, raw))
}

pub fn installer_url(ep: &Endpoints, loader: &str, entry: &Value) -> String {
    let (artifact, module) = (
        entry["artifact"].as_str().unwrap_or(""),
        entry["module"].as_str().unwrap_or(""),
    );
    let base = if loader == "forge" {
        format!("{}/net/minecraftforge/forge", ep.forge_maven)
    } else {
        format!("{}/net/neoforged/{module}", ep.neo_maven)
    };
    format!("{base}/{artifact}/{module}-{artifact}-installer.jar")
}

/// NeoForge's own installer takes the dashed form; the Forge-derived ones the camel-cased form.
pub fn installer_flag(entry: &Value) -> &'static str {
    if entry["module"] == "neoforge" {
        "--install-client"
    } else {
        "--installClient"
    }
}

fn hardlink_or_copy(src: &Path, dest: &Path) -> std::io::Result<()> {
    if let Some(p) = dest.parent() {
        std::fs::create_dir_all(p)?;
    }
    if std::fs::hard_link(src, dest).is_err() {
        std::fs::copy(src, dest)?;
    }
    Ok(())
}

/// The installer is a program we are about to run, so it never runs without its published checksum.
#[doc(hidden)]
pub fn sidecar_sha1(url: &str, name: &str) -> VxResult<String> {
    let body = fetch_bytes(&format!("{url}.sha1"), 2, MAX_BYTES)?;
    let text: String = body
        .iter()
        .filter(|b| b.is_ascii())
        .map(|b| *b as char)
        .collect();
    SHA1.find(&text)
        .map(|m| m.as_str().to_string())
        .ok_or_else(|| {
            VxError::network(format!(
                "The {name} site published no valid checksum for its installer, so it was not run"
            ))
        })
}

fn run(
    mut cmd: Command,
    cwd: &Path,
    task: &Task,
    span: (f64, f64),
    name: &str,
    timeout: Duration,
) -> VxResult<()> {
    cmd.current_dir(cwd)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    vx_core::proc::with_child_env(&mut cmd);
    vx_core::proc::spawn_flags(&mut cmd);
    let mut child = cmd.spawn().map_err(|e| {
        VxError::error(format!(
            "Could not start Java for the {name} installer: {e}"
        ))
    })?;
    let (tx, rx) = mpsc::channel::<Option<String>>();
    let mut pumps = 0;
    for stream in [
        child
            .stdout
            .take()
            .map(|s| Box::new(s) as Box<dyn std::io::Read + Send>),
        child
            .stderr
            .take()
            .map(|s| Box::new(s) as Box<dyn std::io::Read + Send>),
    ]
    .into_iter()
    .flatten()
    {
        let tx = tx.clone();
        pumps += 1;
        std::thread::spawn(move || {
            for line in BufReader::new(stream).split(b'\n').map_while(Result::ok) {
                let _ = tx.send(Some(String::from_utf8_lossy(&line).trim_end().to_string()));
            }
            let _ = tx.send(None);
        });
    }
    drop(tx);
    let mut tail: Vec<String> = vec![];
    let (mut seen, deadline, mut done) = (0u32, Instant::now() + timeout, 0);
    let result = (|| -> VxResult<()> {
        while done < pumps {
            task.check_cancelled()?;
            if Instant::now() > deadline {
                return Err(VxError::error(format!(
                    "The {name} installer took too long and was stopped"
                )));
            }
            match rx.recv_timeout(Duration::from_millis(500)) {
                Err(mpsc::RecvTimeoutError::Timeout) => continue,
                Err(_) => break,
                Ok(None) => done += 1,
                Ok(Some(line)) => {
                    if line.is_empty() {
                        continue;
                    }
                    seen += 1;
                    tail.push(line.clone());
                    if tail.len() > TAIL_LINES {
                        tail.remove(0);
                    }
                    task.update(
                        Some(span.0 + (span.1 - span.0) * (1.0 - 0.97f64.powi(seen as i32))),
                        Some(&line.chars().take(90).collect::<String>()),
                        None,
                    );
                }
            }
        }
        Ok(())
    })();
    if let Err(e) = result {
        vx_core::proc::kill_tree(&mut child);
        let _ = child.wait();
        return Err(e);
    }
    let status = child.wait().map_err(|e| VxError::error(e.to_string()))?;
    if !status.success() {
        let last: Vec<&str> = tail
            .iter()
            .rev()
            .take(4)
            .rev()
            .map(String::as_str)
            .collect();
        return Err(VxError::error(format!(
            "The {name} installer failed (exit code {}): {}",
            status.code().unwrap_or(-1),
            last.join(" | ")
        ))
        .with_details(json!({"output": tail})));
    }
    Ok(())
}

/// Merge a library tree into the shared one, replacing files whose size differs.
pub fn copy_new(src: &Path, dest: &Path) -> std::io::Result<()> {
    if !src.is_dir() {
        return Ok(());
    }
    let mut stack = vec![src.to_path_buf()];
    while let Some(d) = stack.pop() {
        for e in std::fs::read_dir(&d)?.flatten() {
            let p = e.path();
            if p.is_dir() {
                stack.push(p);
                continue;
            }
            let target = dest.join(p.strip_prefix(src).unwrap());
            if std::fs::metadata(&target).is_ok_and(|m| {
                m.is_file() && m.len() == std::fs::metadata(&p).map(|x| x.len()).unwrap_or(u64::MAX)
            }) {
                continue;
            }
            if let Some(parent) = target.parent() {
                std::fs::create_dir_all(parent)?;
            }
            std::fs::copy(&p, &target)?;
        }
    }
    Ok(())
}

pub struct InstallerArgs<'a> {
    pub ep: &'a Endpoints,
    pub loader: &'a str,
    pub entry: &'a Value,
    pub mc: &'a str,
    pub work: PathBuf,
    pub installers: PathBuf,
    pub libraries: PathBuf,
    pub vanilla_json: PathBuf,
    pub vanilla_jar: PathBuf,
    pub java: &'a str,
    pub dl: &'a Downloader,
    pub span: (f64, f64),
    pub timeout: Duration,
}

/// Run the official installer headless in a scratch folder; keep its libraries and version JSON.
pub fn run_installer(a: InstallerArgs, task: &Task) -> VxResult<(Value, Vec<u8>)> {
    let name = display(a.loader);
    let (lo, hi) = a.span;
    let url = installer_url(a.ep, a.loader, a.entry);
    let jar = a.installers.join(url.rsplit('/').next().unwrap());
    task.update(
        Some(lo),
        Some(&format!("Downloading the {name} installer")),
        None,
    );
    let sha = sidecar_sha1(&url, name)?;
    a.dl.run_urgent(
        &[Item {
            url: url.clone(),
            dest: jar.clone(),
            sha1: Some(sha),
            ..Default::default()
        }],
        Some(task),
        RunOpts {
            label: &format!("{name} installer"),
            span: (lo, lo + (hi - lo) * 0.1),
            ..Default::default()
        },
    )?;
    let cleanup = || {
        let _ = std::fs::remove_dir_all(&a.work);
        let _ = std::fs::remove_file(&jar);
    };
    let r = (|| -> VxResult<(Value, Vec<u8>)> {
        let prep = || -> std::io::Result<()> {
            let _ = std::fs::remove_dir_all(&a.work);
            let vd = a.work.join("versions").join(a.mc);
            std::fs::create_dir_all(&vd)?;
            std::fs::copy(&a.vanilla_json, vd.join(format!("{}.json", a.mc)))?;
            hardlink_or_copy(&a.vanilla_jar, &vd.join(format!("{}.jar", a.mc)))?;
            Ok(())
        };
        prep().map_err(|e| VxError::fs(format!("Could not prepare the installer folder: {e}")))?;
        vx_core::fsutil::write_json(
            &a.work.join("launcher_profiles.json"),
            &json!({"profiles": {}, "version": 3}),
            false,
        )
        .map_err(|e| {
            VxError::fs(format!(
                "Could not prepare the installer folder: {}",
                e.message
            ))
        })?;
        let mut cmd = Command::new(a.java);
        cmd.arg("-jar")
            .arg(&jar)
            .arg(installer_flag(a.entry))
            .arg(&a.work);
        run(
            cmd,
            &a.work,
            task,
            (lo + (hi - lo) * 0.1, hi - (hi - lo) * 0.05),
            name,
            a.timeout,
        )?;
        let mut found: Vec<PathBuf> = std::fs::read_dir(a.work.join("versions"))
            .map(|rd| rd.flatten().map(|e| e.path()).collect())
            .unwrap_or_default();
        found.sort();
        let found: Vec<PathBuf> = found
            .into_iter()
            .filter(|d| {
                let n = d.file_name().unwrap().to_string_lossy().to_string();
                n != a.mc && d.join(format!("{n}.json")).is_file()
            })
            .collect();
        if found.len() != 1 {
            return Err(VxError::error(format!(
                "The {name} installer finished but did not create a version profile"
            )));
        }
        let n = found[0].file_name().unwrap().to_string_lossy().to_string();
        let raw = std::fs::read(found[0].join(format!("{n}.json")))?;
        let profile: Value = serde_json::from_slice(&raw)
            .map_err(|_| VxError::error(format!("The {name} installer wrote a damaged profile")))?;
        check_profile(&profile, name)?;
        task.update(Some(hi - (hi - lo) * 0.05), Some("Saving libraries"), None);
        copy_new(&a.work.join("libraries"), &a.libraries)
            .map_err(|e| VxError::fs(format!("Could not save the {name} libraries: {e}")))?;
        Ok((profile, raw))
    })();
    cleanup();
    r
}
