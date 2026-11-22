//! `cargo xtask uiram [--bin PATH] [--secs N] [--budget-mb MB] [--soak-minutes M]`: the RAM gate of the native UI on the real
//! release binary (PLAN.md section 1.6): idle Home at most 120 MB; no growth over the soak. Linux only (reads /proc); elsewhere it
//! says so and passes. Needs a display (the window opens): CI runs it under xvfb or a Wayland session.

use std::path::PathBuf;
use std::process::{Command, ExitCode, Stdio};
use std::time::{Duration, Instant};

fn rss_kb(pid: u32) -> Option<u64> {
    let s = std::fs::read_to_string(format!("/proc/{pid}/status")).ok()?;
    s.lines()
        .find(|l| l.starts_with("VmRSS:"))?
        .split_whitespace()
        .nth(1)?
        .parse()
        .ok()
}

pub fn run(
    root: &std::path::Path,
    bin: Option<&str>,
    secs: u64,
    budget_mb: u64,
    soak_minutes: u64,
) -> ExitCode {
    if !cfg!(target_os = "linux") {
        println!("uiram: skipped (reads /proc/<pid>/status; run it on Linux)");
        return ExitCode::SUCCESS;
    }
    let bin = bin
        .map(PathBuf::from)
        .unwrap_or_else(|| root.join("target/release/vortexmc"));
    if !bin.exists() {
        eprintln!(
            "uiram: {} does not exist (cargo build -p vx-shell --release)",
            bin.display()
        );
        return ExitCode::FAILURE;
    }
    let home = std::env::temp_dir().join(format!("vx-uiram-{}", std::process::id()));
    let _ = std::fs::create_dir_all(&home);
    let _ = std::fs::write(home.join("config.json"), r#"{"ui":{"theme":"dark"}}"#);
    let mut child = match Command::new(&bin)
        .args(["--native", "--home"])
        .arg(&home)
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
    {
        Ok(c) => c,
        Err(e) => {
            eprintln!("uiram: could not start {}: {e}", bin.display());
            return ExitCode::FAILURE;
        }
    };
    let pid = child.id();
    // the splash is on for 1.4 s and the first 30 s load what Home reads (release notes, pictures); the baseline is after that
    std::thread::sleep(Duration::from_secs(secs.max(45)));
    let idle = rss_kb(pid);
    // what the number is made of: file-backed (code, libraries) against anonymous (heap); a default build also maps WebKit/GTK
    // and, through them, the GPU driver (about 40 MB), which the native-only build never loads
    let roll = std::fs::read_to_string(format!("/proc/{pid}/smaps_rollup")).unwrap_or_default();
    let kb = |k: &str| {
        roll.lines()
            .find(|l| l.starts_with(k))
            .and_then(|l| l.split_whitespace().nth(1))
            .unwrap_or("?")
            .to_string()
    };
    println!(
        "uiram: Rss {} kB, Pss {} kB, Anonymous {} kB (rest is file-backed)",
        kb("Rss:"),
        kb("Pss:"),
        kb("Anonymous:")
    );
    if std::fs::read_to_string(format!("/proc/{pid}/maps"))
        .is_ok_and(|m| m.contains("libwebkit2gtk"))
    {
        println!("uiram: WARNING the binary links the webview (default features); measure the shipping build: cargo build -p vx-shell --release --no-default-features --features native");
    }
    let mut samples = vec![];
    if soak_minutes > 0 {
        let end = Instant::now() + Duration::from_secs(soak_minutes * 60);
        while Instant::now() < end {
            std::thread::sleep(Duration::from_secs(10));
            if let Some(v) = rss_kb(pid) {
                samples.push(v);
            }
        }
    } else {
        std::thread::sleep(Duration::from_secs(secs.max(6)));
        samples.extend(rss_kb(pid));
    }
    let _ = child.kill();
    let _ = child.wait();
    let _ = std::fs::remove_dir_all(&home);
    let Some(idle) = idle else {
        eprintln!("uiram: the process ended before it could be measured (no display?)");
        return ExitCode::FAILURE;
    };
    let last = samples.last().copied().unwrap_or(idle);
    let peak = samples.iter().copied().max().unwrap_or(idle).max(idle);
    println!(
        "uiram: idle Home {} MB (budget {budget_mb} MB), last {} MB, peak {} MB over {} samples",
        idle / 1024,
        last / 1024,
        peak / 1024,
        samples.len()
    );
    let mut ok = true;
    if idle / 1024 > budget_mb {
        eprintln!("uiram: FAILED, idle Home is over the budget");
        ok = false;
    }
    if last.saturating_sub(idle) / 1024 > 10 {
        eprintln!("uiram: FAILED, the process grew by more than 10 MB while idle");
        ok = false;
    }
    if ok {
        ExitCode::SUCCESS
    } else {
        ExitCode::FAILURE
    }
}
