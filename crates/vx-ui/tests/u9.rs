//! U9: the gates around the whole UI. (a) every layout x theme x route x locale rendered headless, and the chrome compared
//! with every golden screenshot there is; (b) the recorded interactions (`golden/interactions.json`: the dialogs and bridge
//! calls of each page) have ledger rows with tests that exist, and the shell's nav clicks navigate; (c) a static
//! accessibility lint of the Slint sources (a clickable element needs a role and a name); (d) RAM: pages drawn again and
//! again must not grow the process. `VX_SOAK_SECS=1800` makes the soak the 30-minute one.
#![cfg(feature = "gui")]

use serde_json::{json, Value};
use slint::ComponentHandle;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use vx_ui::glass::Pixels;
use vx_ui::shell::ui::LayoutTheme;
use vx_ui::shell_layout::Headless;

fn root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn rss_kb() -> u64 {
    std::fs::read_to_string("/proc/self/status")
        .ok()
        .and_then(|s| {
            s.lines()
                .find(|l| l.starts_with("VmRSS:"))
                .and_then(|l| l.split_whitespace().nth(1)?.parse().ok())
        })
        .unwrap_or(0)
}

fn ledger() -> BTreeMap<String, Value> {
    let mut all = BTreeMap::new();
    for e in std::fs::read_dir(root().join("docs/native-ui/ledger")).unwrap() {
        let p = e.unwrap().path();
        if p.extension().is_some_and(|x| x == "json") {
            let rows: Vec<Value> =
                serde_json::from_str(&std::fs::read_to_string(&p).unwrap()).unwrap();
            for r in rows {
                all.insert(r["id"].as_str().unwrap().to_string(), r);
            }
        }
    }
    all
}

fn rust_sources(crate_name: &str) -> (Vec<PathBuf>, String) {
    fn walk(d: &Path, out: &mut Vec<PathBuf>) {
        if let Ok(rd) = std::fs::read_dir(d) {
            for e in rd.flatten() {
                let p = e.path();
                if p.is_dir() {
                    walk(&p, out);
                } else if p.extension().is_some_and(|x| x == "rs") {
                    out.push(p);
                }
            }
        }
    }
    let mut files = vec![];
    for d in ["src", "tests"] {
        walk(&root().join("crates").join(crate_name).join(d), &mut files);
    }
    if crate_name == "vx-ui" {
        // the leaf modules and their unit tests live in vx-ui-base and vx-ui-kit
        walk(&root().join("crates/vx-ui-base/src"), &mut files);
        walk(&root().join("crates/vx-ui-kit/src"), &mut files);
    }
    let text = files
        .iter()
        .filter_map(|f| std::fs::read_to_string(f).ok())
        .collect::<Vec<_>>()
        .join("\n");
    (files, text)
}

/// `cargo test -p <crate> [--lib | --test NAME | FILTER]` (or a bare test path) names something that exists.
fn test_exists(spec: &str, cache: &mut BTreeMap<String, (Vec<PathBuf>, String)>) -> bool {
    let spec = spec.trim();
    let spec = if spec.starts_with("cargo") {
        spec.to_string()
    } else {
        format!("cargo test -p vx-ui {spec}")
    };
    let words: Vec<&str> = spec.split_whitespace().collect();
    let crate_name = words
        .iter()
        .position(|w| *w == "-p")
        .and_then(|i| words.get(i + 1))
        .copied()
        .unwrap_or("vx-ui");
    let (files, text) = cache
        .entry(crate_name.to_string())
        .or_insert_with(|| rust_sources(crate_name));
    if let Some(i) = words.iter().position(|w| *w == "--test") {
        return words.get(i + 1).is_some_and(|n| {
            root()
                .join("crates")
                .join(crate_name)
                .join("tests")
                .join(format!("{n}.rs"))
                .exists()
        });
    }
    let positional: Vec<&&str> = words
        .iter()
        .skip(3)
        .filter(|w| !w.starts_with('-') && **w != crate_name)
        .collect();
    match positional.first() {
        None => true,
        Some(p) => {
            let seg = p.rsplit("::").next().unwrap_or(p);
            text.contains(&format!("fn {seg}"))
                || text.contains(&format!("mod {seg}"))
                || files
                    .iter()
                    .any(|f| f.file_stem().is_some_and(|s| s == seg))
        }
    }
}

#[test]
fn every_done_or_verified_row_names_a_test_that_exists() {
    let rows = ledger();
    let mut cache = BTreeMap::new();
    let (mut checked, mut bad) = (0, vec![]);
    for r in rows.values() {
        if !["done", "verified"].contains(&r["status"].as_str().unwrap_or("")) {
            continue;
        }
        let t = r["test"].as_str().unwrap_or("");
        if t.is_empty() {
            bad.push(format!("{}: no test", r["id"]));
        }
        for part in t.split(';').filter(|p| !p.trim().is_empty()) {
            checked += 1;
            if !test_exists(part, &mut cache) {
                bad.push(format!("{}: {part}", r["id"]));
            }
        }
    }
    assert!(checked > 1000, "checked only {checked} test references");
    assert!(
        bad.is_empty(),
        "{} rows name a test that does not exist:\n{}",
        bad.len(),
        bad.join("\n")
    );
}

#[test]
fn the_recorded_interactions_have_ledger_rows_and_the_gaps_are_listed() {
    let rows = ledger();
    let rec: BTreeMap<String, Value> = serde_json::from_str(
        &std::fs::read_to_string(root().join("docs/native-ui/golden/interactions.json")).unwrap(),
    )
    .unwrap();
    let (mut total, mut missing, mut open) = (0, vec![], BTreeMap::<String, Vec<String>>::new());
    for (page, v) in &rec {
        for key in ["dialogs", "bridge_calls"] {
            for id in v[key]
                .as_array()
                .into_iter()
                .flatten()
                .filter_map(Value::as_str)
            {
                total += 1;
                match rows.get(id) {
                    None => missing.push(format!("{page}: {id}")),
                    Some(r) if r["status"] == "todo" => {
                        open.entry(page.clone()).or_default().push(id.to_string())
                    }
                    Some(_) => {}
                }
            }
        }
    }
    let out = root().join("target/native-ui-u9");
    std::fs::create_dir_all(&out).unwrap();
    std::fs::write(
        out.join("interaction-gaps.json"),
        serde_json::to_string_pretty(&open).unwrap(),
    )
    .unwrap();
    assert!(total > 200, "only {total} recorded interactions");
    assert!(
        missing.is_empty(),
        "recorded interactions without a ledger row: {missing:?}"
    );
}

/// (x, y, w, h) in window pixels.
type Rect = (usize, usize, usize, usize);

const TOL: i32 = 14;
const TOL_GLASS: i32 = 40;

fn read_png(path: &Path) -> Pixels {
    let mut dec = png::Decoder::new(std::io::BufReader::new(std::fs::File::open(path).unwrap()));
    dec.set_transformations(png::Transformations::EXPAND);
    let mut r = dec.read_info().unwrap();
    let mut buf = vec![0; r.output_buffer_size().unwrap()];
    let info = r.next_frame(&mut buf).unwrap();
    let ch = info.color_type.samples();
    let mut out = Pixels::new(info.width as usize, info.height as usize);
    for i in 0..(info.width * info.height) as usize {
        for c in 0..3 {
            out.data[i * 4 + c] = buf[i * ch + c.min(ch - 1)];
        }
    }
    out
}

fn mode(p: &Pixels, r: (usize, usize, usize, usize)) -> [u8; 3] {
    let mut counts: BTreeMap<[u8; 3], u32> = BTreeMap::new();
    for y in r.1..r.1 + r.3 {
        for x in r.0..r.0 + r.2 {
            let q = p.px(x, y);
            *counts.entry([q[0], q[1], q[2]]).or_default() += 1;
        }
    }
    counts
        .into_iter()
        .max_by_key(|(_, n)| *n)
        .map(|(c, _)| c)
        .unwrap()
}

fn mean(p: &Pixels, r: (usize, usize, usize, usize)) -> [u8; 3] {
    let mut acc = [0u64; 3];
    for y in r.1..r.1 + r.3 {
        for x in r.0..r.0 + r.2 {
            let q = p.px(x, y);
            for c in 0..3 {
                acc[c] += q[c] as u64;
            }
        }
    }
    let n = (r.2 * r.3) as u64;
    [(acc[0] / n) as u8, (acc[1] / n) as u8, (acc[2] / n) as u8]
}

fn diff(a: [u8; 3], b: [u8; 3]) -> i32 {
    (0..3)
        .map(|i| (a[i] as i32 - b[i] as i32).abs())
        .max()
        .unwrap()
}

fn ui_for(layout: &str, theme: &str) -> Value {
    let mut m = vx_ui::layouts::pick(layout);
    if layout == "vortex" {
        m.insert("colors".into(), json!({}));
    }
    m.insert("theme".into(), json!(theme));
    m.insert("theme_id".into(), json!(theme));
    Value::Object(m)
}

const THEMES: [&str; 6] = [
    "dark",
    "light",
    "glass-dark",
    "glass-light",
    "amoled",
    "high-contrast",
];
const SCREENS: [&str; 9] = [
    "accounts",
    "design",
    "discover",
    "home",
    "horizon",
    "instances",
    "security",
    "settings",
    "trash",
];

/// One window for the whole matrix (Slint wants one thread and one platform per process); the RSS gates run in the same test.
#[test]
fn the_shell_renders_everywhere_matches_every_golden_and_navigates_and_the_soak_stays_flat() {
    let h = Headless::new(1100, 800).unwrap();
    vx_ui::i18n::set_locale("en");
    let gold = root().join("docs/native-ui/golden");
    let nav_routes: Vec<&str> = SCREENS.to_vec();
    let (mut renders, mut compared, mut failures) = (0, 0, vec![]);
    let mut report = vec![];
    let start = rss_kb();

    // navigation: every item of every layout's rail leads to the page the layout's own rail.js links to
    let hashes = std::rc::Rc::new(std::cell::RefCell::new(vec![]));
    let hh = hashes.clone();
    vx_ui::shell_layout::install(h.window(), move |hash| hh.borrow_mut().push(hash));

    for layout in vx_ui::layouts::IDS {
        for theme in THEMES {
            let ui = ui_for(layout, theme);
            let mut th = vx_ui::theme::Theme::new();
            th.apply(&ui);
            let ch = vx_ui::layouts::chrome(&ui, &th);
            let mut by_route: BTreeMap<&str, Pixels> = BTreeMap::new();
            for route in &nav_routes {
                let img = h.show(&ui, route);
                assert_eq!((img.w, img.h), (1100, 800));
                by_route.insert(route, img);
                renders += 1;
            }
            // different pages, different bar title or selected item
            assert_ne!(
                by_route["home"].data, by_route["settings"].data,
                "{layout}/{theme}: pages are told apart"
            );
            // the pseudo-locale lengthens every label: the chrome must still draw (no panic) and differ
            vx_ui::i18n::set_pseudo(true);
            let pseudo = h.show(&ui, "home");
            vx_ui::i18n::set_pseudo(false);
            renders += 1;
            if ch.labels || ch.title_in_bar || !ch.rail {
                assert_ne!(
                    pseudo.data, by_route["home"].data,
                    "{layout}/{theme}: the pseudo-locale changes the labels"
                );
            } // an icon-only rail (XMCL) has no words to lengthen
              // every golden screen of this layout x theme
            let name = layout;
            for screen in SCREENS {
                let file = gold.join(format!("{name}-{theme}-en-1100x800-{screen}.png"));
                if !file.exists() {
                    continue;
                }
                let golden = read_png(&file);
                let native = &by_route[screen];
                let (rw, tb, st) = (ch.rail_w as usize, ch.top_h as usize, ch.status_h as usize);
                let glass = th.attr("glass") == Some("on");
                let mut regions: Vec<(&str, Rect)> = vec![];
                if rw > 0 {
                    let y0 = if ch.bar_full { tb } else { 0 };
                    regions.push((
                        "rail",
                        (
                            4,
                            y0 + 800 * 3 / 5 - y0 / 2,
                            rw.saturating_sub(10).max(1),
                            160,
                        ),
                    ));
                }
                if tb > 0 {
                    let x0 = if ch.bar_full { 0 } else { rw };
                    // a tab strip (Prism) fills the left of the bar: sample the quiet right end
                    let bx = if ch.rail { x0 + 440 } else { 760 };
                    regions.push(("bar", (bx, 4, 140, tb.saturating_sub(8).max(1))));
                }
                if st > 0 {
                    regions.push((
                        "status",
                        (366, 800 - st + 3, 366, st.saturating_sub(5).max(1)),
                    ));
                }
                for (rname, r) in regions {
                    // Leather's Settings dims the bar and rail like Crit's (Crit/Reference/Settings.png); the webview mock the golden
                    // comes from does not, so only the page body is compared there
                    if layout == "leatherlayout" && screen == "settings" && rname != "status" {
                        continue;
                    }
                    let (a, b) = if glass {
                        (mean(native, r), mean(&golden, r))
                    } else {
                        (mode(native, r), mode(&golden, r))
                    };
                    let d = diff(a, b);
                    let tol = if glass { TOL_GLASS } else { TOL };
                    compared += 1;
                    report.push(json!({"layout": layout, "theme": theme, "screen": screen, "region": rname, "diff": d, "tolerance": tol}));
                    if d > tol {
                        failures.push(format!(
                            "{layout}/{theme}/{screen}/{rname}: {a:?} vs {b:?} diff {d}"
                        ));
                    }
                }
            }
        }
        // nav clicks on a solid look of this layout
        let ui = ui_for(layout, "dark");
        h.show(&ui, "home");
        let mut th = vx_ui::theme::Theme::new();
        th.apply(&ui);
        let ch = vx_ui::layouts::chrome(&ui, &th);
        for item in ch.items.iter().chain(ch.foot.iter()) {
            hashes.borrow_mut().clear();
            h.window()
                .global::<LayoutTheme>()
                .invoke_navigate(item.id.clone().into());
            let want = vx_ui::layouts::href_for_in(layout, &item.id);
            assert_eq!(
                *hashes.borrow(),
                vec![want.clone()],
                "{layout}: clicking {} goes to {want}",
                item.id
            );
            assert!(want.starts_with("#/"), "{want}");
        }
    }
    let out = root().join("target/native-ui-u9");
    std::fs::create_dir_all(&out).unwrap();
    std::fs::write(
        out.join("matrix-report.json"),
        serde_json::to_string_pretty(&report).unwrap(),
    )
    .unwrap();
    assert!(renders >= 5 * 6 * 10, "rendered only {renders}");
    // 264: the VortexMC layout is a top bar only since the redesign, so it has no rail region
    assert!(compared >= 264, "compared only {compared} regions");
    assert!(
        failures.is_empty(),
        "{} regions off:\n{}",
        failures.len(),
        failures.join("\n")
    );

    // RAM: switching layouts and themes for a while must not grow the process (the soak; VX_SOAK_SECS for the 30-minute run)
    let secs: u64 = std::env::var("VX_SOAK_SECS")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(15);
    let until = std::time::Instant::now() + std::time::Duration::from_secs(secs);
    let mut i = 0usize;
    let mut warm = 0;
    while std::time::Instant::now() < until || i < 60 {
        let layout = vx_ui::layouts::IDS[i % 5];
        let theme = THEMES[(i / 5) % 6];
        h.show(&ui_for(layout, theme), nav_routes[i % nav_routes.len()]);
        i += 1;
        if i == 40 {
            warm = rss_kb();
        }
    }
    let end = rss_kb();
    let report = json!({"renders": i, "rss_kb_start": start, "rss_kb_warm": warm, "rss_kb_end": end, "soak_secs": secs});
    std::fs::write(
        out.join("soak.json"),
        serde_json::to_string_pretty(&report).unwrap(),
    )
    .unwrap();
    eprintln!("soak: {report}");
    assert!(
        end.saturating_sub(warm) < 24 * 1024,
        "RSS grew {} kB over {i} renders after warm-up",
        end.saturating_sub(warm)
    );
}

/// Static accessibility lint of the Slint sources: an element that handles a click must be (or sit in) an element that says
/// what it is and is named, or a screen reader finds nothing. A ratchet: the count may only go down.
#[test]
fn clickable_elements_have_a_role_and_a_name() {
    let dir = root().join("crates/vx-ui-slint/ui");
    let mut findings = vec![];
    let mut touch_areas = 0;
    for e in std::fs::read_dir(dir).unwrap() {
        let p = e.unwrap().path();
        if p.extension().is_none_or(|x| x != "slint") {
            continue;
        }
        let text = std::fs::read_to_string(&p).unwrap();
        let bytes = text.as_bytes();
        // block starts: (index of '{', index of matching '}', header text before it)
        let mut stack = vec![];
        let mut blocks: Vec<(usize, usize)> = vec![];
        for (i, c) in text.char_indices() {
            match c {
                '{' => stack.push(i),
                '}' => {
                    if let Some(s) = stack.pop() {
                        blocks.push((s, i));
                    }
                }
                _ => {}
            }
        }
        let mut from = 0;
        while let Some(at) = text[from..].find("TouchArea") {
            let pos = from + at;
            from = pos + 9;
            // a TouchArea declaration is followed by `{` (possibly after `name :=`); its block must handle a click
            let Some(open) = text[pos..].find('{').map(|o| pos + o) else {
                continue;
            };
            if text[pos..open].contains(';')
                || text[pos..open].contains('\n')
                    && !text[pos..open].trim().is_empty()
                    && !text[pos..open].contains(":=")
                    && text[pos..open].trim() != "TouchArea"
            {
                continue;
            }
            let Some(&(_, close)) = blocks.iter().find(|(s, _)| *s == open) else {
                continue;
            };
            let body = &text[open..close];
            if !(body.contains("clicked")
                || body.contains("pointer-event")
                || body.contains("double-clicked"))
            {
                continue;
            }
            touch_areas += 1;
            // climb up to three enclosing blocks looking for an accessible role
            let mut enclosing: Vec<&(usize, usize)> = blocks
                .iter()
                .filter(|(s, e)| *s < open && *e > close)
                .collect();
            enclosing.sort_by_key(|(s, _)| std::cmp::Reverse(*s));
            // pointer-only window plumbing and click-outside scrims: the OS or the Esc key serve these
            let exempt = [
                "-resize",
                "begin-drag",
                "dismiss()",
                "-close()",
                "\"pick\", \"close\"",
            ]
            .iter()
            .any(|m| body.contains(m));
            let named = exempt
                || enclosing.iter().take(3).any(|(s, e)| {
                    // only the element's own properties count: the text of the block without its nested blocks
                    let mut depth = 0;
                    let own: String = text[*s..*e]
                        .chars()
                        .filter(|c| match c {
                            '{' => {
                                depth += 1;
                                false
                            }
                            '}' => {
                                depth -= 1;
                                false
                            }
                            _ => depth == 1,
                        })
                        .collect();
                    own.contains("accessible-role") || own.contains("accessible-action-default")
                })
                || body.contains("accessible-");
            if !named {
                let line = bytes[..pos].iter().filter(|b| **b == b'\n').count() + 1;
                findings.push(format!(
                    "{}:{line}",
                    p.file_name().unwrap().to_string_lossy()
                ));
            }
        }
    }
    let out = root().join("target/native-ui-u9");
    std::fs::create_dir_all(&out).unwrap();
    std::fs::write(out.join("a11y-lint.txt"), findings.join("\n")).unwrap();
    assert!(touch_areas > 30, "found only {touch_areas} clickable areas");
    // ratchet: lower this when findings are fixed, never raise it
    assert!(
        findings.is_empty(),
        "{} clickable areas without a role and a name:\n{}",
        findings.len(),
        findings.join("\n")
    );
    eprintln!(
        "a11y lint: {} of {touch_areas} clickable areas lack a role or a name",
        findings.len()
    );
}
