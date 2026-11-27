//! Automatic layout check of the redesigned (VortexMC layout) pages: the real Slint pages with a scripted backend, laid
//! out at several window sizes and scale factors, then every piece of content (text, controls, labelled pictures) is
//! checked: inside the window, inside its tile or control, and not on top of another piece of content.
//!
//! To add a page: one `Page` entry in `PAGES`, and its backend answers in `answer`.
//!
//! Layering that is meant to happen is said out loud: `LAYERS` (popups and dialogs) and `Page::allow` (one pair, with the
//! reason). Artwork needs no entry: a picture without an accessible label is not content, so text may lie on it.
//!
//! Limits: text cut without an ellipsis inside a box that is itself in place is not seen; something clipped away
//! completely is invisible to the walk (name it in `Page::must`). Slint issue 13250: a scaled or rotated element reports a
//! mapped position with an unmapped size, so the check refuses `transform-scale` in the UI (rotation is only spinners).
//! A window scale factor is not affected: both are logical there.
#![cfg(feature = "gui")]

use i_slint_backend_testing::{AccessibleRole, ElementHandle, ElementRoot};
use serde_json::{json, Value};
use slint::ComponentHandle;
use std::ops::ControlFlow;
use std::sync::Arc;
use vx_core::events::EventBus;
use vx_ui::bridge::Bridge;
use vx_ui::core::Core;
use vx_ui::shell_layout::Headless;
use vx_ui::store::AppState;
use vx_ui::ui_u4::{self, testing};

struct Page {
    route: &'static str,
    /// accessible labels that must be on screen at every size
    must: &'static [&'static str],
    /// component names that must be found (so a rename cannot silently switch a rule off)
    boxes: &'static [&'static str],
    /// (part of one element's name, part of the other's, why they may overlap)
    allow: &'static [(&'static str, &'static str, &'static str)],
}

const PAGES: &[Page] = &[Page {
    route: "home",
    // the top bar and the hero's actions
    must: &[
        "Home",
        "Instances",
        "Discover",
        "Horizon",
        "Skin",
        "Accounts",
        "Notifications",
        "Downloads",
        "Settings",
        "Launch",
        "Change skin",
    ],
    boxes: &[
        "VortexBar",
        "HeroTile",
        "PlayerTile",
        "WeekTile",
        "ModsTile",
        "RecentTile",
        "NewsTile",
        "Btn",
    ],
    allow: &[],
}];

/// Logical window sizes: the smallest supported, both sides of the top bar's two breakpoints (1060, 1240), and large.
const SIZES: &[(u32, u32)] = &[
    (900, 600),
    (1059, 700),
    (1060, 700),
    (1239, 760),
    (1240, 760),
    (1280, 800),
    (1920, 1080),
];
const SCALES: &[f32] = &[1.0, 1.25, 1.5];

/// What content may not leave. Any component name in an element's type chain.
const BOXES: &[&str] = &[
    "VortexBar",
    "Tile",
    "Card",
    "Btn",
    "VTab",
    "SearchPill",
    "ProfileChip",
];
/// What floats over the page: content inside one may cover content outside it.
const LAYERS: &[&str] = &["Scrim", "DialogFrame", "PopupWindow"];
const EPS: f32 = 1.0;

#[derive(Clone, Copy, Debug)]
struct Rect {
    x: f32,
    y: f32,
    r: f32,
    b: f32,
}

impl Rect {
    fn and(self, o: Rect) -> Rect {
        Rect {
            x: self.x.max(o.x),
            y: self.y.max(o.y),
            r: self.r.min(o.r),
            b: self.b.min(o.b),
        }
    }
    fn overlaps(self, o: Rect) -> bool {
        let i = self.and(o);
        i.r - i.x > EPS && i.b - i.y > EPS
    }
}

#[derive(Debug)]
struct El {
    name: String,
    rect: Rect,
    /// component names, outermost first
    types: Vec<String>,
    content: bool,
    /// indices of the elements this one is inside
    up: Vec<usize>,
}

impl El {
    fn is(&self, names: &[&str]) -> bool {
        self.types.iter().any(|t| names.contains(&t.as_str()))
    }
}

fn findings(els: &[El], win: (f32, f32), allow: &[(&str, &str, &str)]) -> Vec<String> {
    let mut out = Vec::new();
    // the part of each piece of content that is on screen (a scroll area cuts what is scrolled away)
    let mut shown: Vec<(usize, Rect)> = Vec::new();
    for (i, e) in els.iter().enumerate().filter(|(_, e)| e.content) {
        let r = e.rect;
        if r.r - r.x < 1.0 || r.b - r.y < 1.0 {
            out.push(format!("{} is squashed to nothing", e.name));
            continue;
        }
        let scrolls: Vec<usize> =
            e.up.iter()
                .copied()
                .filter(|&u| els[u].is(&["Flickable"]))
                .collect();
        if r.x < -EPS
            || r.r > win.0 + EPS
            || (scrolls.is_empty() && (r.y < -EPS || r.b > win.1 + EPS))
        {
            out.push(format!("{} leaves the window {}x{}", e.name, win.0, win.1));
        }
        for &u in e.up.iter().filter(|&&u| els[u].is(BOXES)) {
            let b = els[u].rect;
            // a scroll area inside the box: what is below its edge is reached by scrolling
            let scrolled = scrolls.iter().any(|&s| els[s].up.contains(&u));
            if r.x < b.x - EPS
                || r.r > b.r + EPS
                || (!scrolled && (r.y < b.y - EPS || r.b > b.b + EPS))
            {
                out.push(format!("{} is cut off by {}", e.name, els[u].name));
            }
        }
        let seen = scrolls.iter().fold(r, |a, &s| a.and(els[s].rect));
        if seen.r - seen.x > EPS && seen.b - seen.y > EPS {
            shown.push((i, seen));
        }
    }
    for (n, &(i, a)) in shown.iter().enumerate() {
        for &(j, b) in &shown[n + 1..] {
            let (p, q) = (&els[i], &els[j]);
            if !a.overlaps(b) || p.up.contains(&j) || q.up.contains(&i) {
                continue;
            }
            let layer = |e: &El| e.is(LAYERS) || e.up.iter().any(|&u| els[u].is(LAYERS));
            if layer(p) != layer(q) {
                continue;
            }
            if allow.iter().any(|(x, y, _)| {
                (p.name.contains(x) && q.name.contains(y))
                    || (p.name.contains(y) && q.name.contains(x))
            }) {
                continue;
            }
            out.push(format!("{} overlaps {}", p.name, q.name));
        }
    }
    out
}

/// Same element, as far as the walk can tell (`ElementHandle` has no public equality).
type Key = (Vec<String>, String, [i32; 4]);

fn read(e: &ElementHandle) -> (Key, El) {
    let (p, s) = (e.absolute_position(), e.size());
    let types: Vec<String> = e
        .type_name()
        .into_iter()
        .chain(e.bases().into_iter().flatten())
        .map(|t| t.to_string())
        .collect();
    let label = e.accessible_label().unwrap_or_default().to_string();
    // content has a role and a name. One item may stand for several merged elements: only the first answers with a name,
    // the others still carry their component names (boxes, scroll areas).
    use AccessibleRole as Role;
    let content = !label.is_empty()
        && matches!(
            e.accessible_role(),
            Some(
                Role::Button
                    | Role::Checkbox
                    | Role::Combobox
                    | Role::Slider
                    | Role::Spinbox
                    | Role::Switch
                    | Role::RadioButton
                    | Role::Tab
                    | Role::TextInput
                    | Role::ProgressIndicator
                    | Role::Text
                    | Role::Image
            )
        );
    let rect = Rect {
        x: p.x,
        y: p.y,
        r: p.x + s.width,
        b: p.y + s.height,
    };
    let name = format!(
        "{} \"{}\" [{:.0},{:.0} {:.0}x{:.0}]",
        types.first().map_or("?", String::as_str),
        label.chars().take(40).collect::<String>(),
        p.x,
        p.y,
        s.width,
        s.height
    );
    let key = (
        types.clone(),
        label,
        [p.x, p.y, s.width, s.height].map(|v| (v * 4.0).round() as i32),
    );
    (
        key,
        El {
            name,
            rect,
            types,
            content,
            up: vec![],
        },
    )
}

/// Every visible element of the window, each knowing which containers (scroll areas, boxes, layers, controls) hold it.
fn walk(root: &impl ElementRoot) -> Vec<El> {
    let mut handles = Vec::new();
    let mut keys: Vec<Key> = Vec::new();
    let mut els: Vec<El> = Vec::new();
    root.root_element().visit_descendants(|h| {
        let (key, el) = read(&h);
        handles.push(h);
        keys.push(key);
        els.push(el);
        ControlFlow::<()>::Continue(())
    });
    for i in 0..els.len() {
        let holds =
            els[i].content || els[i].is(BOXES) || els[i].is(LAYERS) || els[i].is(&["Flickable"]);
        if !holds {
            continue;
        }
        handles[i].visit_descendants(|h| {
            let key = read(&h).0;
            if let Some(j) = keys.iter().position(|k| *k == key) {
                if j != i && !els[j].up.contains(&i) {
                    els[j].up.push(i);
                }
            }
            ControlFlow::<()>::Continue(())
        });
    }
    els
}

const LONG: &str = "Create: Above and Beyond, the Very Long Edition With Extra Everything";

/// The scripted backend: enough for every tile to be full, with long names to stress the text.
fn answer(name: &str) -> Value {
    let data = match name {
        "list_instances" => {
            let list: Vec<Value> = (0..7)
                .map(|i| {
                    json!({"id": format!("i{i}"), "name": if i < 3 { format!("{LONG} {i}") } else { format!("World {i}") },
                        "mc_version": "1.21.4", "loader": "neoforge", "loader_version": "21.4.111-beta",
                        "last_played": 1_700_000_000 - i * 90_000, "playtime_s": 7300})
                })
                .collect();
            json!({"instances": list})
        }
        "get_home_stats" => {
            json!({"playtime_s": 7300, "instances": 7, "launches": 90, "mods": 1214})
        }
        "get_release_notes" => {
            return json!({"ok": false, "error": {"code": "network", "message": "offline"}})
        }
        "list_mods" => json!({"mods": vec![json!({}); 1214]}),
        "check_mod_updates" => json!({"updates": vec![json!({}); 137]}),
        "list_home_servers" => json!([]),
        "get_integrations" | "horizon_status" => json!({}),
        _ => json!([]),
    };
    json!({"ok": true, "data": data})
}

#[test]
fn pages_have_nothing_overlapping_cut_off_or_outside_the_window() {
    // Slint issue 13250, see the top of this file
    for f in std::fs::read_dir(concat!(env!("CARGO_MANIFEST_DIR"), "/ui")).unwrap() {
        let p = f.unwrap().path();
        let src = std::fs::read_to_string(&p).unwrap_or_default();
        assert!(
            !src.contains("transform-scale"),
            "{}: scaled elements report wrong rectangles (Slint 13250); teach tests/layout.rs about them first",
            p.display()
        );
    }
    let accounts = json!({"accounts": [{"id": "ms1", "type": "microsoft", "name": "WWWWWWWWWWWWWWWW", "owner": true}], "active": "ms1"});
    let bridge = Bridge::new(
        Arc::new(|n, _| answer(n)),
        Arc::new(EventBus::new()),
        vec![],
    );
    let core = Core::new(bridge);
    let ui = json!({"theme": "dark", "layout": "vortex", "hero": true, "hero_skin": true});
    core.store.set(|s| AppState {
        info: Some(json!({"version": "1.1.0", "features": {}, "configured": {}})),
        config: Some(json!({"ui": ui})),
        accounts: accounts.clone(),
        ..s.clone()
    });
    let mut h = Headless::new(1280, 800).unwrap();
    ui_u4::install(h.window(), core.clone(), |_| {});
    testing::sync_calls(true);
    vx_ui::shell_layout::set_accounts(&accounts);

    let mut bad = Vec::new();
    for page in PAGES {
        testing::navigate(page.route, &[]);
        for &(w, hh) in SIZES {
            for &scale in SCALES {
                h.resize(w, hh, scale);
                // twice: `changed` handlers run after the first frame
                h.show(&ui, page.route);
                h.show(&ui, page.route);
                assert_eq!(h.window().window().scale_factor(), scale);
                let els = walk(h.window());
                let at = format!("{} {w}x{hh} @{scale}", page.route);
                for b in page.boxes {
                    assert!(els.iter().any(|e| e.is(&[b])), "{at}: no {b} found");
                }
                for m in page.must {
                    if !els
                        .iter()
                        .any(|e| e.content && e.name.contains(&format!(" \"{m}\" [")))
                    {
                        bad.push(format!("{at}: \"{m}\" is not on screen"));
                    }
                }
                bad.extend(
                    findings(&els, (w as f32, hh as f32), page.allow)
                        .into_iter()
                        .map(|f| format!("{at}: {f}")),
                );
            }
        }
    }
    assert!(
        bad.is_empty(),
        "{} layout findings:\n{}",
        bad.len(),
        bad.join("\n")
    );
}

/// The rules themselves, on made-up rectangles: a check that finds nothing must still be able to find something.
#[test]
fn the_rules_catch_overlaps_cuts_and_leaving_the_window() {
    let el =
        |name: &str, x: f32, y: f32, w: f32, h: f32, ty: &str, content: bool, up: &[usize]| El {
            name: name.into(),
            rect: Rect {
                x,
                y,
                r: x + w,
                b: y + h,
            },
            types: vec![ty.into()],
            content,
            up: up.to_vec(),
        };
    let els = vec![
        el("tile", 0.0, 0.0, 100.0, 100.0, "Tile", false, &[]),
        el("cut", 80.0, 10.0, 40.0, 10.0, "Text", true, &[0]),
        el("a", 10.0, 40.0, 30.0, 20.0, "Btn", true, &[0]),
        el("b", 30.0, 50.0, 30.0, 20.0, "Text", true, &[0]),
        el("a-label", 12.0, 42.0, 10.0, 10.0, "Text", true, &[0, 2]),
        el("out", 190.0, 0.0, 30.0, 10.0, "Text", true, &[]),
        el("scroll", 0.0, 100.0, 100.0, 50.0, "Flickable", false, &[]),
        el("below", 0.0, 160.0, 30.0, 10.0, "Text", true, &[6]),
        el("dialog", 0.0, 0.0, 100.0, 100.0, "DialogFrame", false, &[]),
        el("over", 10.0, 40.0, 30.0, 20.0, "Text", true, &[8]),
    ];
    let f = findings(&els, (200.0, 200.0), &[]);
    assert_eq!(
        f,
        [
            "cut is cut off by tile",
            "out leaves the window 200x200",
            "a overlaps b"
        ]
    );
    assert_eq!(
        findings(&els, (200.0, 200.0), &[("a", "b", "test")]).len(),
        2
    );
}
