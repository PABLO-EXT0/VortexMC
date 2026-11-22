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

const SECTIONS: [&str; 11] = [
    "appearance",
    "layout",
    "home",
    "motion",
    "launcher",
    "java",
    "downloads",
    "storage",
    "security",
    "updates",
    "about",
];

const ONBOARDING: [&str; 7] = [
    "welcome", "look", "folder", "profile", "import", "instance", "done",
];

const TABS: [&str; 8] = [
    "overview",
    "mods",
    "worlds",
    "screenshots",
    "console",
    "health",
    "settings",
    "appearance",
];

fn route(p: &str) -> String {
    if p == "home" || p.starts_with("onboarding-") {
        "/".into()
    } else if let Some(a) = p.strip_prefix("ui-") {
        format!("ui:{a}") // a page state: `ui-capes`, `ui-mine` (skin page)
    } else if let Some(a) = p.strip_prefix("act-") {
        format!("act:{a}") // a bar action (a dialog): `act-new-instance`, with --native-only
    } else if p == "instance-addons" {
        "/instance?id=seed-1&tab=mods&view=addons".into() // the View addons dialog (Crit, Leather)
    } else if p == "big-addons" {
        "/instance?id=seed-11&tab=mods&view=addons".into() // 300 mods in the View addons dialog
    } else if let Some(t) = p.strip_prefix("instance-") {
        format!("/instance?id=seed-1&tab={t}")
    } else if let Some(t) = p.strip_prefix("settings-") {
        format!("/settings?section={t}")
    } else if p == "instance" {
        "/instance?id=seed-1".into()
    } else if let Some(m) = p.strip_prefix("menu-") {
        format!("menu:{m}") // a toolbar or instance-bar menu, open over the page before it (`instances,menu-folders`)
    } else if let Some(t) = p.strip_prefix("hz-") {
        format!("/instance?id=seed-9&tab={t}") // the Horizon Nightly instance
    } else if let Some(t) = p.strip_prefix("big-") {
        format!("/instance?id=seed-11&tab={t}")
    } else {
        format!("/{p}")
    }
}

/// The instances of the webview mock (`?seed=many`), written as real instance.json files so both builds show the same shelf.
fn seed_instances(home: &Path) -> Result<(), String> {
    let base = |id: &str,
                name: &str,
                kind: &str,
                mc: &str,
                loader: &str,
                lv: &str,
                play: u64,
                sess: u64,
                last: f64| {
        serde_json::json!({"id": id, "name": name, "type": kind, "mc_version": mc, "loader": loader, "loader_version": lv,
            "horizon_build": "", "created": 1.7e9, "last_played": if last > 0.0 { serde_json::json!(last) } else { serde_json::Value::Null },
            "playtime_s": play, "sessions": sess, "longest_session_s": 0, "memory_mb": 4096, "width": 0, "height": 0, "java_path": "", "jvm_args": ""})
    };
    let mut all = vec![
        base(
            "seed-1",
            "Fabric Daily",
            "vanilla",
            "1.21.11",
            "fabric",
            "0.16.9",
            7200,
            0,
            1.79e9,
        ),
        base(
            "seed-2",
            "Plain Survival",
            "vanilla",
            "26.3",
            "",
            "",
            7200,
            0,
            0.0,
        ),
        base(
            "seed-3",
            "Old School",
            "vanilla",
            "1.12.2",
            "forge",
            "52.0.2",
            7200,
            0,
            0.0,
        ),
        base(
            "seed-4",
            "Create: Above and Beyond",
            "vanilla",
            "1.20.1",
            "forge",
            "47.3.0",
            412000,
            96,
            1.792e9,
        ),
        base(
            "seed-5",
            "Hardcore with Lena",
            "vanilla",
            "1.21.4",
            "",
            "",
            58200,
            21,
            1.791e9,
        ),
        base(
            "seed-6",
            "Quilted Skies",
            "vanilla",
            "1.21.1",
            "quilt",
            "0.26.4",
            9600,
            7,
            1.78e9,
        ),
        base(
            "seed-7",
            "NeoForge Tech",
            "vanilla",
            "1.21.1",
            "neoforge",
            "21.1.77",
            131000,
            40,
            1.7905e9,
        ),
        base(
            "seed-8",
            "Beta Nostalgia",
            "vanilla",
            "b1.7.3",
            "",
            "",
            1800,
            2,
            1.75e9,
        ),
        base(
            "seed-9",
            "Horizon Nightly",
            "horizon",
            "26.3",
            "",
            "",
            3000,
            4,
            1.77e9,
        ),
        base(
            "seed-10",
            "Horizon Native",
            "horizon",
            "26.3",
            "",
            "",
            0,
            0,
            0.0,
        ),
    ];
    all[8]["horizon_channel"] = "nightly".into();
    all[9]["horizon_channel"] = "native".into();
    for i in &all {
        let id = i["id"].as_str().unwrap_or_default();
        let d = home.join("instances").join(id);
        let mc = d.join("minecraft");
        std::fs::create_dir_all(mc.join("mods")).map_err(|e| e.to_string())?;
        std::fs::create_dir_all(mc.join("saves/New World")).map_err(|e| e.to_string())?;
        std::fs::write(d.join("instance.json"), i.to_string()).map_err(|e| e.to_string())?;
    }
    // real worlds (a gzipped level.dat with the few tags the launcher reads) and a big pack for the list/RAM checks
    for (name, kind, hard) in [
        ("Cozy Hills", 0, 0),
        ("Build Plot", 1, 0),
        ("Iron Run", 0, 1),
    ] {
        let d = home.join("instances/seed-1/minecraft/saves").join(name);
        std::fs::create_dir_all(&d).map_err(|e| e.to_string())?;
        run_ok(Command::new("python3").arg("-c").arg(r#"
import gzip, struct, sys, time
name, d, kind, hard = sys.argv[1], sys.argv[2], int(sys.argv[3]), int(sys.argv[4])
def s(n): b = n.encode(); return struct.pack('>H', len(b)) + b
def tag(t, n, payload): return bytes([t]) + s(n) + payload
data = tag(8, 'LevelName', s(name)) + tag(4, 'LastPlayed', struct.pack('>q', int(time.time() * 1000) - 86400000))      + tag(3, 'GameType', struct.pack('>i', kind)) + tag(1, 'hardcore', bytes([hard])) + bytes([0])
root = tag(10, '', tag(10, 'Data', data) + bytes([0]))
open(d + '/level.dat', 'wb').write(gzip.compress(root))
"#).args([name, &d.display().to_string(), &kind.to_string(), &hard.to_string()]))?;
    }
    let shots = home.join("instances/seed-1/minecraft/screenshots");
    std::fs::create_dir_all(&shots).map_err(|e| e.to_string())?;
    for (i, (a, b)) in [
        ("#c0392b", "#6b6b1f"),
        ("#a8842c", "#1f6b3a"),
        ("#3aa04a", "#1f6b6b"),
        ("#2c7fb8", "#1f2f6b"),
        ("#8e44ad", "#2c3e50"),
        ("#d35400", "#1f6b3a"),
        ("#16a085", "#1f2f6b"),
    ]
    .into_iter()
    .enumerate()
    {
        let day = if i == 0 { 17 } else { 16 };
        let f = shots.join(format!("2026-11-{day}_10.{i:02}.00.png"));
        run_ok(
            Command::new("magick")
                .args(["-size", "1280x720", &format!("gradient:{a}-{b}")])
                .arg(&f),
        )?;
        let _ = std::fs::File::open(&f).and_then(|h| {
            h.set_modified(
                std::time::SystemTime::now()
                    - std::time::Duration::from_secs(if i == 0 {
                        3600
                    } else {
                        90_000 + i as u64 * 60
                    }),
            )
        });
    }
    let big = home.join("instances/seed-11");
    std::fs::create_dir_all(big.join("minecraft/mods")).map_err(|e| e.to_string())?;
    std::fs::write(
        big.join("instance.json"),
        base(
            "seed-11", "Big Pack", "vanilla", "1.20.1", "fabric", "0.16.9", 100, 1, 1.79e9,
        )
        .to_string(),
    )
    .map_err(|e| e.to_string())?;
    for i in 0..300 {
        std::fs::write(
            big.join(format!("minecraft/mods/mod-{i:03}-1.0.jar")),
            b"PK",
        )
        .map_err(|e| e.to_string())?;
    }
    let mods = home.join("instances/seed-1/minecraft/mods");
    for n in [
        "lumen-1.4.0",
        "pathfinder-2.1.0",
        "quiet-caves-0.9.2",
        "tidy-inventory-3.0.1",
        "skyline-maps-1.2.0",
    ] {
        std::fs::write(mods.join(format!("{n}.jar")), b"PK").map_err(|e| e.to_string())?;
    }
    // two mods that came from Modrinth: View addons shows their open-page and change-version buttons
    std::fs::write(
        home.join("instances/seed-1/content.json"),
        serde_json::json!({"version": 1, "files": {
            "mods/lumen-1.4.0.jar": {"source": "modrinth", "project_id": "lumen", "version_id": "v151", "title": "", "role": "primary"},
            "mods/pathfinder-2.1.0.jar": {"source": "modrinth", "project_id": "pathfinder", "version_id": "p210", "title": "", "role": "primary"}
        }})
        .to_string(),
    )
    .map_err(|e| e.to_string())?;
    // the builds the change-version view lists (VORTEXMC_UI_FIXTURE_VERSIONS): installed, compatible, wrong game, wrong loader
    let b = |id: &str, name: &str, ok: bool, mcs: &[&str], date: &str| {
        serde_json::json!({"id": id, "name": name, "compatible": ok, "mc_versions": mcs, "downloadable": true,
            "file": {"name": format!("lumen-{name}.jar")}, "date": format!("{date}T10:00:00Z")})
    };
    std::fs::write(
        home.join("versions.json"),
        serde_json::json!([
            b(
                "v151",
                "15.1-Universal",
                true,
                &["1.21.11", "1.21.10"],
                "2026-10-11"
            ),
            b(
                "v150",
                "15.0.1-Universal",
                true,
                &["1.21.10", "1.21.11"],
                "2026-06-21"
            ),
            b(
                "v149",
                "15.0-Universal",
                true,
                &["1.21.10", "1.21.11"],
                "2026-06-20"
            ),
            b("v1428", "14.28-Universal", false, &["1.21"], "2026-04-05"),
            b("v1427", "14.28-Quilt", false, &["1.21.11"], "2026-04-02")
        ])
        .to_string(),
    )
    .map_err(|e| e.to_string())?;
    Ok(())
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

/// `uishot check [--bin PATH]`: every page, settings section and instance tab at 900/1000/1100/1400/1920 wide and scale
/// 1.0/1.25/1.5/2.0, in a binary built with `--features uicheck` and `SLINT_EMIT_DEBUG_INFO=1`; any element that leaves the
/// window or its Card sideways is listed and the run fails. `--quick` = widths 900,1100 at scales 1.0,1.5.
fn check(root: &Path, a: &[&str]) -> Result<(), String> {
    let quick = a.contains(&"--quick");
    let widths: &[u32] = if quick {
        &[900, 1100]
    } else {
        &[900, 1000, 1100, 1400, 1920]
    };
    let scales: &[&str] = if quick {
        &["1.0", "1.5"]
    } else {
        &["1.0", "1.25", "1.5", "2.0"]
    };
    let mut pages: Vec<String> = PAGES.iter().map(|p| p.to_string()).collect();
    pages.extend(SECTIONS.iter().map(|t| format!("settings-{t}")));
    pages.extend(TABS.iter().map(|t| format!("instance-{t}")));
    let _ = std::fs::create_dir_all(std::env::temp_dir().join("vx-uicheck-shots"));
    if std::env::var("UISHOT_MS").is_err() {
        std::env::set_var("UISHOT_MS", "1500");
    }
    let mut bad = 0;
    let file = std::env::temp_dir().join(format!("vx-uicheck-{}.tsv", std::process::id()));
    for &w in widths {
        for &sc in scales {
            let _ = std::fs::remove_file(&file);
            std::env::set_var("VORTEXMC_UI_CHECK", &file);
            std::env::set_var("SLINT_SCALE_FACTOR", sc);
            std::env::set_var("VORTEXMC_UI_CHECK_W", w.to_string());
            let k: f32 = sc.parse().unwrap_or(1.0);
            let (pw, ph) = (
                (w as f32 * k) as u32,
                ((w * 3 / 4).max(600) as f32 * k) as u32,
            );
            let refs: Vec<&str> = pages.iter().map(|s| s.as_str()).collect();

            native(
                root,
                a,
                &refs,
                "vortex",
                (pw, ph),
                &std::env::temp_dir().join("vx-uicheck-shots"),
                &|p| format!("{p}.png"),
            )?;
            let txt = std::fs::read_to_string(&file).unwrap_or_default();
            let n = txt.lines().count();
            println!("{w} logical @{sc}: {n} findings");
            for l in txt.lines() {
                println!("  {l}");
            }
            bad += n;
        }
    }
    std::env::remove_var("VORTEXMC_UI_CHECK");
    std::env::remove_var("SLINT_SCALE_FACTOR");
    if bad > 0 {
        Err(format!("{bad} layout findings"))
    } else {
        Ok(())
    }
}

fn go(root: &Path, a: &[&str]) -> Result<(), String> {
    if a.first() == Some(&"check") {
        return check(root, a);
    }
    if let Some(s) = opt(a, "--scale") {
        std::env::set_var("SLINT_SCALE_FACTOR", s);
    }
    let page = a.first().filter(|p| !p.starts_with("--")).copied().ok_or("usage: uishot <page|all> [--layout X] [--size WxH] [--native-only|--web-only] [--bin PATH]")?;
    let pages: Vec<&str> = if page == "all" {
        PAGES.to_vec()
    } else if page == "settings-all" {
        SECTIONS
            .iter()
            .map(|t| &*Box::leak(format!("settings-{t}").into_boxed_str()))
            .collect()
    } else if page == "onboarding-all" {
        ONBOARDING
            .iter()
            .map(|t| &*Box::leak(format!("onboarding-{t}").into_boxed_str()))
            .collect()
    } else if page == "instance-all" {
        TABS.iter()
            .map(|t| &*Box::leak(format!("instance-{t}").into_boxed_str()))
            .collect()
    } else {
        // `instances,act-new-instance`: a tour in order, so a dialog opens over the page before it
        page.split(',')
            .map(|t| &*Box::leak(t.to_string().into_boxed_str()))
            .collect()
    };
    let layout = opt(a, "--layout").unwrap_or("vortex");
    let size = opt(a, "--size").unwrap_or("1100x760");
    let (w, h) = size
        .split_once('x')
        .and_then(|(w, h)| Some((w.parse::<u32>().ok()?, h.parse::<u32>().ok()?)))
        .ok_or("--size WxH")?;
    // UISHOT_THEME=light: both builds in that theme, files named ...-light
    let tag = match std::env::var("UISHOT_THEME") {
        Ok(t) if t != "dark" => format!("{layout}-{size}-{t}"),
        _ => format!("{layout}-{size}"),
    };
    let shots = root.join("docs/native-ui/shots");
    for d in ["native", "web", "side"] {
        std::fs::create_dir_all(shots.join(d)).map_err(|e| e.to_string())?;
    }
    let name = |p: &str| format!("{p}-{tag}.png");
    if !a.contains(&"--web-only") {
        // the first-run step is part of the config, so each onboarding step is its own launch
        let (steps, rest): (Vec<&str>, Vec<&str>) =
            pages.iter().partition(|p| p.starts_with("onboarding-"));
        if !rest.is_empty() {
            native(root, a, &rest, layout, (w, h), &shots.join("native"), &name)?;
        }
        for p in steps {
            std::env::set_var("UISHOT_STEP", p.trim_start_matches("onboarding-"));
            native(root, a, &[p], layout, (w, h), &shots.join("native"), &name)?;
        }
        std::env::remove_var("UISHOT_STEP");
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
        .unwrap_or_else(|| root.join("target/fastrel/vortexmc"));
    if !bin.exists() {
        return Err(format!(
            "{} missing (cargo build --profile fastrel -p vx-shell)",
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
    let cfg = serde_json::json!({"version": 7, "ui": {"theme": std::env::var("UISHOT_THEME").unwrap_or_else(|_| "dark".into()), "accent": "#f7a830", "preset_id": "ember", "layout": layout, "splash": false}, "window": {"width": w, "height": h}, "onboarding": {"state": "done", "step": "welcome", "skipped": true}});
    let mut cfg = cfg;
    // UISHOT_LOOK=1: what picking the layout does (layouts::pick): its look, nav and density replace the ember default
    if std::env::var("UISHOT_LOOK").is_ok() {
        let reg: serde_json::Value =
            serde_json::from_str(include_str!("../../vx-ui/data/layout_registry.json"))
                .map_err(|e| e.to_string())?;
        let e = &reg["entries"];
        let entry = e.get(layout).cloned().or_else(|| {
            e.as_array()
                .and_then(|a| a.iter().find(|x| x["id"] == layout).cloned())
        });
        if let (Some(entry), Some(ui)) = (entry, cfg["ui"].as_object_mut()) {
            for (k, v) in entry["look"].as_object().cloned().unwrap_or_default() {
                ui.insert(k, v);
            }
            ui.remove("preset_id");
            ui.insert("nav".into(), entry["nav"].clone());
            ui.insert("density".into(), entry["density"].clone());
            if layout == "leatherlayout" {
                ui.insert("instances_view".into(), "list".into());
            }
        }
    }
    // UISHOT_ACCENT=#efebef: the accent the player picked (Crit's references use a light one on most pages)
    if let (Ok(a), Some(ui)) = (std::env::var("UISHOT_ACCENT"), cfg["ui"].as_object_mut()) {
        ui.insert("accent".into(), a.into());
    }
    // UISHOT_VIEW=list: the Instances page as rows
    if let (Ok(v), Some(ui)) = (std::env::var("UISHOT_VIEW"), cfg["ui"].as_object_mut()) {
        ui.insert("instances_view".into(), v.into());
    }
    if let Ok(step) = std::env::var("UISHOT_STEP") {
        cfg["onboarding"] = serde_json::json!({"state": "running", "step": step, "skipped": false});
    }
    std::fs::write(home.join("config.json"), cfg.to_string()).map_err(|e| e.to_string())?;
    seed_instances(&home)?;
    // the webview mock's player, so both builds show the same Accounts page
    let acct = serde_json::json!({"accounts": [{"id": "seed-a", "type": "offline", "name": "Steve_Mock", "uuid": "0".repeat(32)}], "active": "seed-a"});
    std::fs::write(home.join("accounts.json"), acct.to_string()).map_err(|e| e.to_string())?;
    let tour = pages.iter().map(|p| route(p)).collect::<Vec<_>>().join(",");
    let mut child = Command::new(&bin)
        .args(["--native", "--no-splash", "--home"])
        .arg(&home)
        .env("WAYLAND_DISPLAY", &display)
        .env_remove("DISPLAY")
        .env("VORTEXMC_UI_TOUR", &tour)
        .env("VORTEXMC_UI_TOUR_DIR", &raw)
        .env("VORTEXMC_UI_FIXTURE_VERSIONS", home.join("versions.json"))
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
        let pre = format!("{i:02}-");
        let ppm = std::fs::read_dir(&raw)
            .ok()
            .and_then(|d| {
                d.flatten().map(|e| e.path()).find(|f| {
                    f.file_name()
                        .is_some_and(|n| n.to_string_lossy().starts_with(&pre))
                })
            })
            .unwrap_or_default();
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
    c.args(pages.iter().map(|p| format!("{p}={}", route(p))));
    run_ok(&mut c)
}
