//! `cargo xtask uishot <page|all> [--layout X] [--size WxH] [--native-only|--web-only] [--bin PATH]`: real-window screenshots.
//! Native: the release binary (`--native`) runs on a headless weston (`weston --backend=headless --socket=vxw`, or the display
//! in `UISHOT_DISPLAY`), so the desktop is never touched; its own `take_snapshot` (the software renderer's pixels, the same ones
//! the window shows) is written per page by the `VORTEXMC_UI_TOUR` dev hook -> `docs/native-ui/shots/native/`.
//! Web: headless Chromium (python playwright) on `vortexmc/ui/index.html?mock=1` served locally -> `shots/web/`. Then `shots/side/` (web | native).
//! Needs `magick` (ImageMagick) for PPM->PNG and the side-by-side.

use std::path::{Path, PathBuf};
use std::process::{Command, ExitCode, Stdio};

const PAGES: [&str; 6] = [
    "home",
    "instances",
    "horizon",
    "discover",
    "accounts",
    "settings",
];

fn route(p: &str) -> String {
    match p {
        "home" => "/".into(),
        // a Native Horizon instance (the webview mock has it as seed-10; the native run gets the same one on disk)
        "horizon-native" => "/horizon?instance=seed-10".into(),
        _ => format!("/{p}"),
    }
}

/// The same page in the webview (its Horizon instance page is the instance's content tab).
fn web_route(p: &str) -> String {
    match p {
        "horizon-native" => "/instance?id=seed-10&tab=content".into(),
        _ => route(p),
    }
}

/// The instance the native run needs for the pages that name one.
fn seed(home: &Path, pages: &[&str]) -> Result<(), String> {
    if !pages.contains(&"horizon-native") {
        return Ok(());
    }
    let dir = home.join("instances/seed-10");
    std::fs::create_dir_all(dir.join("game")).map_err(|e| e.to_string())?;
    let data = serde_json::json!({"id": "seed-10", "name": "Horizon Native", "type": "horizon", "mc_version": "26.3", "created": 1.77e9,
        "last_played": null, "playtime_s": 0, "sessions": 0, "longest_session_s": 0, "memory_mb": 2048, "width": 0, "height": 0,
        "java_path": "", "jvm_args": "", "loader": "", "loader_version": "", "horizon_build": "", "horizon_channel": "native", "horizon_auto_update": false});
    std::fs::write(dir.join("instance.json"), data.to_string()).map_err(|e| e.to_string())
}

pub fn run(root: &Path, args: &[&str]) -> ExitCode {
    match go(root, args) {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("uishot: {e}");
            ExitCode::FAILURE
        }
    }
}

fn opt<'a>(a: &[&'a str], k: &str) -> Option<&'a str> {
    a.iter()
        .position(|x| *x == k)
        .and_then(|i| a.get(i + 1))
        .copied()
}

fn go(root: &Path, a: &[&str]) -> Result<(), String> {
    let page = a.first().filter(|p| !p.starts_with("--")).copied().ok_or("usage: uishot <page|all> [--layout X] [--size WxH] [--native-only|--web-only] [--bin PATH]")?;
    let pages: Vec<&str> = if page == "all" {
        PAGES.to_vec()
    } else {
        vec![page]
    };
    let layout = opt(a, "--layout").unwrap_or("vortex");
    let size = opt(a, "--size").unwrap_or("1100x760");
    let (w, h) = size
        .split_once('x')
        .and_then(|(w, h)| Some((w.parse::<u32>().ok()?, h.parse::<u32>().ok()?)))
        .ok_or("--size WxH")?;
    let tag = format!("{layout}-{size}");
    let shots = root.join("docs/native-ui/shots");
    for d in ["native", "web", "side"] {
        std::fs::create_dir_all(shots.join(d)).map_err(|e| e.to_string())?;
    }
    let name = |p: &str| format!("{p}-{tag}.png");
    if !a.contains(&"--web-only") {
        native(
            root,
            a,
            &pages,
            layout,
            (w, h),
            &shots.join("native"),
            &name,
        )?;
    }
    if !a.contains(&"--native-only") {
        web(root, &pages, layout, (w, h), &shots.join("web"), &tag)?;
    }
    for p in &pages {
        let (n, wb, s) = (
            shots.join("native").join(name(p)),
            shots.join("web").join(name(p)),
            shots.join("side").join(name(p)),
        );
        if n.exists() && wb.exists() {
            run_ok(
                Command::new("magick")
                    .arg(&wb)
                    .arg(&n)
                    .args(["-background", "#888", "-splice", "6x0+0+0", "+append"])
                    .arg(&s),
            )?;
        }
        println!(
            "{p}: native={} web={} side={}",
            n.exists(),
            wb.exists(),
            s.exists()
        );
    }
    Ok(())
}

fn run_ok(c: &mut Command) -> Result<(), String> {
    match c.status() {
        Ok(s) if s.success() => Ok(()),
        Ok(s) => Err(format!("{c:?} exited {s}")),
        Err(e) => Err(format!("{c:?}: {e}")),
    }
}

fn native(
    root: &Path,
    a: &[&str],
    pages: &[&str],
    layout: &str,
    (w, h): (u32, u32),
    out: &Path,
    name: &dyn Fn(&str) -> String,
) -> Result<(), String> {
    let bin = opt(a, "--bin")
        .map(PathBuf::from)
        .unwrap_or_else(|| root.join("target/release/vortexmc"));
    if !bin.exists() {
        return Err(format!(
            "{} missing (cargo build --release -p vx-shell)",
            bin.display()
        ));
    }
    let display = std::env::var("UISHOT_DISPLAY").unwrap_or_else(|_| "vxw".into());
    let sock =
        PathBuf::from(std::env::var("XDG_RUNTIME_DIR").unwrap_or_else(|_| "/run/user/1000".into()))
            .join(&display);
    if !sock.exists() {
        return Err(format!("no Wayland socket {}: run `weston --backend=headless --socket={display} --width=2000 --height=2400 &`", sock.display()));
    }
    let tmp = std::env::temp_dir().join(format!("vx-uishot-{}", std::process::id()));
    let (home, raw) = (tmp.join("home"), tmp.join("raw"));
    std::fs::create_dir_all(&home)
        .and(std::fs::create_dir_all(&raw))
        .map_err(|e| e.to_string())?;
    let cfg = serde_json::json!({"ui": {"theme": "dark", "layout": layout, "splash": false}, "window": {"width": w, "height": h}, "onboarding": {"state": "done", "step": "welcome", "skipped": true}});
    std::fs::write(home.join("config.json"), cfg.to_string()).map_err(|e| e.to_string())?;
    seed(&home, pages)?;
    let tour = pages.iter().map(|p| route(p)).collect::<Vec<_>>().join(",");
    let mut child = Command::new(&bin)
        .args(["--native", "--no-splash", "--home"])
        .arg(&home)
        .env("WAYLAND_DISPLAY", &display)
        .env_remove("DISPLAY")
        .env("VORTEXMC_UI_TOUR", &tour)
        .env("VORTEXMC_UI_TOUR_DIR", &raw)
        .env(
            "VORTEXMC_UI_TOUR_MS",
            std::env::var("UISHOT_MS").unwrap_or_else(|_| "4000".into()),
        )
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|e| e.to_string())?;
    let _ = child.wait(); // the tour quits the loop after the last page
    for (i, p) in pages.iter().enumerate() {
        let ppm = raw.join(format!("{i:02}-{}.ppm", route(p).replace(['/', '#'], "_")));
        if ppm.exists() {
            run_ok(Command::new("magick").arg(&ppm).arg(out.join(name(p))))?;
        }
    }
    let _ = std::fs::remove_dir_all(&tmp);
    Ok(())
}

fn web(
    root: &Path,
    pages: &[&str],
    layout: &str,
    (w, h): (u32, u32),
    out: &Path,
    tag: &str,
) -> Result<(), String> {
    let mut c = Command::new("python3");
    c.arg("-c")
        .arg(include_str!("uishot_web.py"))
        .arg(root.join("vortexmc/ui"))
        .arg(out)
        .arg(w.to_string())
        .arg(h.to_string())
        .arg(layout)
        .arg(tag);
    c.args(pages.iter().map(|p| format!("{p}={}", web_route(p))));
    run_ok(&mut c)
}
