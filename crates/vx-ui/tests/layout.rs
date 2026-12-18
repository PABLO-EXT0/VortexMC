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
use slint::{ComponentHandle, Model};
use std::cell::RefCell;
use std::ops::ControlFlow;
use std::sync::Arc;
use std::sync::Mutex;
use vx_core::events::EventBus;
use vx_ui::bridge::{ApiError, Bridge};
use vx_ui::core::Core;
use vx_ui::pages::dialogs::AskForm;
use vx_ui::pages::discover::{Discover, Memory, Mount, Route};
use vx_ui::pages::hz::{project, server};
use vx_ui::pages::install;
use vx_ui::pages::port::{Api, Ask, Reply, StoreTasks, ToastKind, Ui};
use vx_ui::pages::snap::{discover_options, discover_snap, Snap};
use vx_ui::pages_u5;
use vx_ui::shell::ui::{AppWindow, IData, U6Act, U6Data, U4};
use vx_ui::shell_layout::Headless;
use vx_ui::store::AppState;
use vx_ui::u6host;
use vx_ui::u6view::{self, Icons};
use vx_ui::ui_u4::{self, testing};

struct Page {
    route: &'static str,
    /// "" is the route as it starts; anything else is a state `stage` puts it in (Discover's tabs and dialogs)
    state: &'static str,
    /// accessible labels that must be on screen at every size
    must: &'static [&'static str],
    /// labels that must be on screen in a window at least 700 high (shorter ones fold them away)
    tall: &'static [&'static str],
    /// component names that must be found (so a rename cannot silently switch a rule off)
    boxes: &'static [&'static str],
    /// (part of one element's name, part of the other's, why they may overlap)
    allow: &'static [(&'static str, &'static str, &'static str)],
}

const HOME: Page = Page {
    route: "home",
    state: "",
    tall: &[],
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
};

const PLACEHOLDER: (&str, &str, &str) = (
    "Text \"Search…\"",
    "TextInput \"Search\"",
    "an empty field shows its hint inside the input",
);

/// Discover (VortexMC layout): the search page and its filter card, and each dialog it asks with. A dialog's page needs
/// only the dialog itself.
const DISCOVER: Page = Page {
    route: "discover",
    state: "mods",
    // the target picker and the filters sit above the results at every size, or behind "Filters" when short
    must: &[
        "Discover",
        "Mods",
        "Modpacks",
        "Shaders",
        "Resource packs",
        "Data packs",
        "Horizon mods",
    ],
    tall: &[
        "Any loader",
        "Fabric",
        "Quilt",
        "Forge",
        "NeoForge",
        "Horizon",
        "Show incompatible results",
    ],
    // the filter card is folded away in short windows: "filters-open" asks for it
    boxes: &["VortexBar", "Pills", "SortBtn", "U6CardView", "Field"],
    allow: &[PLACEHOLDER],
};

const fn state(
    name: &'static str,
    must: &'static [&'static str],
    tall: &'static [&'static str],
) -> Page {
    Page {
        route: "discover",
        state: name,
        must,
        tall,
        boxes: &[],
        allow: &[
            PLACEHOLDER,
            (
                "TouchArea \"Close\"",
                "Text",
                "a menu's click-outside-to-close layer lies behind its rows",
            ),
        ],
    }
}

const PAGES: &[Page] = &[
    HOME,
    DISCOVER,
    Page {
        boxes: &["Pills", "FilterPanel"],
        ..state(
            "filters-open",
            &["Mods", "Horizon mods", "Fabric", "Horizon"],
            &[],
        )
    },
    state("modpacks", &["Modpacks create a new instance"], &[]),
    state("horizon", &["Horizon mods", "Install"], &["Horizon"]),
    state("target", &["Mods"], &[]),
    state("dialog-install-to", &["Close"], &[]),
    state("dialog-refused-version", &["Cancel", "Add anyway"], &[]),
    state("dialog-refused-loader", &["Close"], &[]),
    state("dialog-rebuild", &["Close", "Open instance"], &[]),
    hz(
        "overview",
        &["Overview", "Dedicated server", "Check for a new build"],
    ),
    hz("unreachable", &["Overview", "Dedicated server"]),
    hz("server", &["Overview", "Dedicated server", "Stop"]),
    hz("dialog-server-setup", &["Set up server"]),
    hz("dialog-server-delete", &["Cancel"]),
    inst("overview", &["Open Health"]),
    inst("mods", &["Mods 40", "Data packs 2"]),
    inst(
        "horizon",
        &[
            "Mods 3",
            "Add mods",
            // the header and the build panel say the same, and the profile choice is in reach
            "Needs rebuild",
            "Rebuild",
            "Performance",
            "Dev",
            "Release",
        ],
    ),
    inst("resourcepacks", &["Resource packs 2"]),
    inst("shaderpacks", &["Shaders 1"]),
    inst("datapacks", &["Data packs 2", "Add data packs"]),
    inst("worlds", &["Worlds", "Screenshots", "Servers"]),
    inst("screenshots", &["Screenshots"]),
    inst("servers", &["Servers"]),
    inst("console", &["Console"]),
    inst("health", &["Health 1"]),
    inst("settings", &["Appearance"]),
    inst("appearance", &["Appearance"]),
    inst("dialog-icon", &["Grass block", "Cancel", "Use this icon"]),
    plain(
        "instances",
        "grid",
        &["Instances", "Import", "New instance"],
    ),
    plain(
        "instances",
        "list",
        &["Instances", "Import", "New instance"],
    ),
    plain("accounts", "", &["Accounts"]),
    plain("accounts", "dialog-ms", &["Open sign-in page", "Cancel"]),
    plain("accounts", "dialog-ely", &["Sign in", "Cancel"]),
    plain("accounts", "dialog-confirm", &["Remove", "Cancel"]),
    plain("accounts", "dialog-server", &["Save", "Cancel"]),
    plain("skin", "", &["Accounts"]),
    plain("settings", "appearance", &["Appearance"]),
    plain("settings", "layout", &["Interface"]),
    plain("settings", "launcher", &["Launcher"]),
    plain("settings", "java", &["Java"]),
    plain("settings", "storage", &["Storage"]),
    plain("settings", "about", &["About"]),
];

/// The other pages: the real controller over the scripted backend, in the state it starts in.
const fn plain(route: &'static str, state: &'static str, must: &'static [&'static str]) -> Page {
    Page {
        route,
        state,
        must,
        tall: &[],
        boxes: &["VortexBar"],
        allow: &[PLACEHOLDER],
    }
}

/// The Horizon page (VortexMC layout), its tabs and the dedicated server's two dialogs.
const fn hz(name: &'static str, must: &'static [&'static str]) -> Page {
    Page {
        route: "horizon",
        state: name,
        must,
        tall: &[],
        boxes: &[],
        allow: &[PLACEHOLDER],
    }
}

/// The instance page's groups; `must` adds what the tab itself has to show at every size.
const fn inst(name: &'static str, must: &'static [&'static str]) -> Page {
    Page {
        route: "instance",
        state: name,
        must,
        tall: &[
            "Overview",
            "Content",
            "Saves",
            "Diagnostics",
            "Settings",
            "More actions",
        ],
        boxes: &["VortexBar"],
        allow: &[PLACEHOLDER],
    }
}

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
const SCALES: &[f32] = &[1.0, 1.5];

/// What content may not leave. Any component name in an element's type chain.
const BOXES: &[&str] = &[
    "VortexBar",
    "Tile",
    "Card",
    "Btn",
    "VTab",
    "SearchPill",
    "ProfileChip",
    "Pills",
    "SortBtn",
    "FilterPanel",
    "U6CardView",
    "Field",
    "Hero",
    "SubTabs",
    "DialogFrame",
];
/// The most empty height a dialog may have between two pieces of content, or under the last one (its padding is 28).
const DIALOG_GAP: f32 = 64.0;
/// What floats over the page: content inside one may cover content outside it.
const LAYERS: &[&str] = &["Scrim", "DialogFrame", "PopupWindow", "AnchoredPopup"];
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
    // a dialog is as tall as its content: no stretched rows, no empty tail
    for (d, dialog) in els
        .iter()
        .enumerate()
        .filter(|(_, e)| e.is(&["DialogFrame"]))
    {
        let mut inside: Vec<Rect> = shown
            .iter()
            .filter(|(i, _)| els[*i].up.contains(&d))
            .map(|(_, r)| *r)
            .collect();
        if inside.is_empty() {
            continue;
        }
        inside.sort_by(|a, b| a.y.total_cmp(&b.y));
        let mut low = inside[0].b;
        for r in &inside[1..] {
            if r.y - low > DIALOG_GAP {
                out.push(format!(
                    "{} has an empty band of {:.0} at y {low:.0}",
                    dialog.name,
                    r.y - low
                ));
            }
            low = low.max(r.b);
        }
        if dialog.rect.b - low > DIALOG_GAP {
            out.push(format!(
                "{} is {:.0} taller than its content",
                dialog.name,
                dialog.rect.b - low
            ));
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
            // an empty field draws its hint inside the input, from the same corner
            let hint = |t: &El, i: &El| {
                t.name.starts_with("Text ")
                    && i.name.starts_with("TextInput ")
                    && (t.rect.x - i.rect.x).abs() < EPS
                    && (t.rect.y - i.rect.y).abs() < EPS
            };
            if hint(p, q) || hint(q, p) {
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

/// The scripted backend, as the pages' `Api`.
struct Scripted;
impl Api for Scripted {
    fn call(&self, name: &str, args: Vec<Value>) -> Result<Value, ApiError> {
        Ok(answer_for(name, &args)["data"].clone())
    }
}

thread_local! {
    /// Every call the pages made on this worker thread, for `instance_wiring`.
    /// Per thread, so parallel test workers cannot clear each other's calls.
    static CALLS: RefCell<Vec<(String, Vec<Value>)>> = const { RefCell::new(Vec::new()) };
}

/// `answer`, and the one call whose answer depends on what is asked for.
fn answer_for(name: &str, args: &[Value]) -> Value {
    CALLS.with(|c| c.borrow_mut().push((name.into(), args.to_vec())));
    if name != "get_instance" {
        return answer(name);
    }
    let list = answer("list_instances")["data"]["instances"].clone();
    let want = args.first().cloned().unwrap_or_default();
    let found = list.as_array().unwrap().iter().find(|i| i["id"] == want);
    json!({"ok": true, "data": found})
}

/// Keeps the dialog a flow asks with, and closes it.
#[derive(Default)]
struct Asked(Mutex<Option<Ask>>);
impl Ui for Asked {
    fn toast(&self, _: ToastKind, _: &str) {}
    fn toast_action(&self, _: ToastKind, _: &str, _: &str, _: Box<dyn FnOnce() + Send>) {}
    fn ask(&self, ask: Ask) -> Reply {
        *self.0.lock().unwrap() = Some(ask);
        Reply::default()
    }
    fn review(&self, _: &Value) -> Option<Value> {
        None
    }
    fn navigate(&self, _: &str) {}
    fn open_page(&self, _: &str) {}
}

/// Put the instance page into `state`: the real controller loads it over the scripted backend; packs and Horizon mods
/// are drawn by the U6 host's own snapshot code.
fn stage_instance(win: &AppWindow, state: &str, w: u32, h: u32) {
    u6view::apply_form(win, None);
    u6view::apply(win, &Snap::default(), 0.0, 0.0, 0.0, &mut Icons::default());
    win.global::<U6Data>().set_embedded(false);
    pages_u5::testing::close_dialog();
    let id = if state == "horizon" { "hz" } else { "i0" };
    let tab = match state {
        "horizon" => "mods",
        "dialog-icon" => "overview",
        t => t,
    };
    pages_u5::testing::open(id, tab, w as f32);
    if matches!(state, "horizon" | "resourcepacks" | "shaderpacks") {
        u6host::draw_embedded(
            win,
            Arc::new(Scripted),
            Arc::new(Asked::default()),
            tab,
            id,
            // the results area: the window less the page's padding, and what is left under the header and tabs
            // less the packs card's padding
            w as f32 - if tab == "mods" { 48.0 } else { 82.0 },
            h as f32 - 360.0,
        );
    }
    if state == "dialog-icon" {
        pages_u5::testing::icon_dialog(id);
    }
}

/// Put the Horizon page into `state`: its snapshot code over the scripted backend; a dialog is the one its flow asks.
fn stage_horizon(win: &AppWindow, state: &str, w: u32, h: u32) {
    u6view::apply_form(win, None);
    win.global::<U6Data>().set_pick_open(false);
    let api = Arc::new(Scripted);
    let tab = if state.contains("server") {
        "server"
    } else {
        "runtime"
    };
    let gone =
        (state == "unreachable").then_some("Could not reach api.github.com: server replied 404");
    u6host::draw_horizon(
        win,
        api,
        Arc::new(Asked::default()),
        tab,
        gone,
        w as f32 - 48.0,
        h as f32 - 220.0,
    );
    let asked = Asked::default();
    let mut srv = server::Server::new(true);
    match state {
        "dialog-server-setup" => drop(srv.ask_setup(&asked)),
        "dialog-server-delete" => {
            srv.folder = Some(std::path::PathBuf::from(format!(
                "/nowhere/{LONG}/horizon/server"
            )));
            let tasks = StoreTasks(vx_ui::store::Store::new(AppState::default()));
            assert!(
                !srv.delete(&Scripted, &asked, &tasks),
                "nothing was confirmed"
            );
        }
        _ => return,
    }
    let ask = asked.0.lock().unwrap().take().expect("the flow asked");
    let form = AskForm::new(ask, std::sync::mpsc::channel().0);
    u6view::apply_form(win, Some(&form));
}

/// The Instances and Settings pages, drawn by their own controllers.
fn stage_plain(win: &AppWindow, route: &str, state: &str, w: u32) {
    u6view::apply_form(win, None);
    u6view::apply(win, &Snap::default(), 0.0, 0.0, 0.0, &mut Icons::default());
    stage_account_dialog(win, state.strip_prefix("dialog-").unwrap_or("none"));
    match route {
        "instances" => {
            let list = answer("list_instances")["data"]["instances"].clone();
            pages_u5::testing::instances(list.as_array().unwrap().clone(), w as f32);
            win.global::<IData>()
                .invoke_choose("view".into(), i32::from(state == "list"));
        }
        "settings" => vx_ui::pages_u7::testing::mount("settings", &[("section", state)]),
        _ => {}
    }
}

/// The Accounts dialogs, filled with the strings the app gives them.
fn stage_account_dialog(win: &AppWindow, which: &str) {
    let u = win.global::<U4>();
    let t = vx_ui::i18n::t;
    u.set_dialog(which.into());
    u.set_close_label("Close".into());
    u.set_cancel_label("Cancel".into());
    u.set_dialog_title(t("elyby.intro").into());
    u.set_ms_view("code".into());
    u.set_ms_steps(slint::ModelRc::new(slint::VecModel::from(vec![
        slint::SharedString::from("Open the sign-in page https://www.microsoft.com/link"),
        "Enter this code".into(),
        "Approve VortexMC with your Microsoft account".into(),
    ])));
    u.set_ms_code("QBFC8ZWV".into());
    u.set_ms_open_label("Open sign-in page".into());
    u.set_ms_copy_label("Copy code".into());
    u.set_ms_timer_text("Expires in 14:58".into());
    u.set_ms_timer_share(0.9);
    u.set_ms_status("Waiting for you to finish in the browser\u{2026}".into());
    u.set_ms_again_visible(false);
    u.set_ely_intro(t("elyby.intro").into());
    u.set_ely_user_label(t("elyby.username").into());
    u.set_ely_pass_label("Password".into());
    u.set_ely_code_label("Two-factor code".into());
    u.set_ely_code_hint(LONG.into());
    u.set_ely_need_code(true);
    u.set_ely_error(LONG.into());
    u.set_ely_submit("Sign in".into());
    u.set_confirm_body(LONG.into());
    u.set_confirm_label("Remove".into());
    u.set_server_name_label("Name".into());
    u.set_server_address_label("Address".into());
    u.set_server_hint(LONG.into());
    u.set_server_error(LONG.into());
    u.set_server_save("Save".into());
}

/// The grouped instance page's controller: groups and sub-tabs, counts, removing a data pack. Run from the layout
/// check, which owns this process's only headless window.
fn instance_wiring(win: &AppWindow) {
    let d = win.global::<IData>();
    let subs = || -> Vec<(String, i32)> {
        d.get_subs()
            .iter()
            .map(|t| (t.id.to_string(), t.count))
            .collect()
    };
    let want = |list: &[(&str, i32)]| -> Vec<(String, i32)> {
        list.iter().map(|(i, n)| (i.to_string(), *n)).collect()
    };

    pages_u5::testing::open("i0", "overview", 1280.0);
    assert!(d.get_grouped());
    assert_eq!(
        (d.get_tab(), d.get_group()),
        ("overview".into(), "overview".into())
    );
    assert_eq!(d.get_groups().row_count(), 5);
    assert!(subs().is_empty(), "a group of one tab has no sub-tabs");

    pages_u5::testing::tab("datapacks");
    assert_eq!(
        (d.get_tab(), d.get_group()),
        ("datapacks".into(), "mods".into())
    );
    let content = [
        ("mods", 40),
        ("resourcepacks", 2),
        ("shaderpacks", 1),
        ("datapacks", 2),
    ];
    assert_eq!(subs(), want(&content));
    // a heading for each of the two worlds, a row for each of their packs
    assert_eq!(d.get_pack_rows().row_count(), 4);
    for tab in ["resourcepacks", "shaderpacks", "mods"] {
        pages_u5::testing::tab(tab);
        assert_eq!((d.get_tab(), d.get_group()), (tab.into(), "mods".into()));
        assert_eq!(subs(), want(&content));
    }
    pages_u5::testing::tab("health");
    assert_eq!(d.get_group(), "console");
    assert_eq!(subs(), want(&[("console", -1), ("health", 1)]));

    pages_u5::testing::tab("datapacks");
    CALLS.with(|c| c.borrow_mut().clear());
    pages_u5::testing::act("datapacks", "Skylands/tweaks", "remove");
    let calls = CALLS.with(|c| c.borrow().clone());
    let at = calls
        .iter()
        .position(|c| c.0 == "remove_datapack")
        .expect("remove_datapack was not called");
    assert_eq!(
        calls[at].1,
        [json!("i0"), json!("Skylands"), json!("tweaks")]
    );
    assert!(
        calls[at..].iter().any(|c| c.0 == "list_datapacks"),
        "the list is read again after a removal"
    );
    assert!(d.get_toast_open() && !d.get_toast_undo().is_empty());
    // the pages checked next must not have this toast over them
    d.set_toast_open(false);

    // Horizon: no data packs or servers, and no Mods tile on the Overview
    pages_u5::testing::open("hz", "overview", 1280.0);
    assert!(d.get_horizon());
    assert!(d.get_tiles().iter().all(|t| t.tab != "mods"));
    pages_u5::testing::tab("mods");
    assert_eq!(
        subs(),
        want(&[("mods", 3), ("resourcepacks", 2), ("shaderpacks", 1)])
    );
    pages_u5::testing::leave();
}

/// Put Discover into `state` the way the app does: the real controller and flows over the scripted backend, drawn
/// through the same view code as the running window.
fn stage(win: &AppWindow, state: &str, w: u32, h: u32) {
    let data = win.global::<U6Data>();
    data.set_pick_open(false);
    u6view::apply_form(win, None);
    data.set_filters_open(state == "filters-open");
    let mut memory = Memory::default();
    let route = Route {
        unified: true,
        ..Route::default()
    };
    let Ok(Mount::Page(mut d)) = Discover::mount(&Scripted, &mut memory, &route, None, true) else {
        panic!("Discover did not mount");
    };
    match state {
        "modpacks" => d.set_kind("modpack"),
        "horizon" => d.pick_target("hz"),
        _ => {}
    }
    let (token, method, args) = d.begin_call(true);
    let found = Scripted.call(method, args);
    d.apply(token, true, found);
    let sn = discover_snap(&d, 1_800_000_000, 0, &|_| None);
    // the results area: the window less the page's padding, and what is left under the controls
    u6view::apply(
        win,
        &sn,
        0.0,
        w as f32 - 48.0,
        h as f32 - 200.0,
        &mut Icons::default(),
    );
    data.set_field_text("".into());
    if state == "target" {
        let (title, options) = discover_options(&d, "target");
        data.set_pick_title(title.into());
        data.set_pick_ax(w as f32 - 460.0);
        data.set_pick_ay(80.0);
        data.set_pick_aw(440.0);
        data.set_pick_ah(48.0);
        data.set_pick_row_h(52.0);
        let rows: Vec<U6Act> = options
            .into_iter()
            .map(|(id, label, _)| U6Act {
                id: id.into(),
                label: label.into(),
                enabled: true,
                ..Default::default()
            })
            .collect();
        data.set_pick_options(slint::ModelRc::new(slint::VecModel::from(rows)));
        data.set_pick_open(true);
    }
    let asked = Asked::default();
    let hit = d.hits[1].clone(); // Fabric, Minecraft 1.20.1
    let target = d.targets[0].clone(); // NeoForge
    let mut older = hit.clone();
    older["loaders"] = json!(["neoforge"]);
    match state {
        "dialog-install-to" => drop(install::choose_instance(&asked, &hit, &d.targets)),
        "dialog-refused-version" => drop(install::guard(&asked, &target, &older)),
        "dialog-refused-loader" => drop(install::guard(&asked, &target, &hit)),
        "dialog-rebuild" => project::rebuild_alert(
            &asked,
            d.targets.last().unwrap(),
            &json!({"kind": "native-mod", "title": LONG}),
        ),
        _ => return,
    }
    let ask = asked.0.lock().unwrap().take().expect("the flow asked");
    let form = AskForm::new(ask, std::sync::mpsc::channel().0);
    u6view::apply_form(win, Some(&form));
}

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
            let mut list: Vec<Value> = list;
            list.push(json!({"id": "hz", "name": format!("{LONG} Horizon"), "type": "horizon", "horizon_channel": "native", "mc_version": "26.3"}));
            json!({"instances": list})
        }
        "list_versions" => json!({"versions": [{"id": "1.21.4", "type": "release"}]}),
        "search_content" => {
            let hits: Vec<Value> = (0..12)
                .map(|i| {
                    json!({"source": "modrinth", "id": format!("p{i}"), "kind": "mod", "title": format!("{LONG} {i}"),
                        "author": "An author with a rather long name", "downloads": 12_345_678, "updated": "2026-01-02T03:04:05Z",
                        "summary": format!("{LONG}. {LONG}. {LONG}."), "loaders": [if i % 2 == 0 { "neoforge" } else { "fabric" }],
                        "mc_versions": [if i % 3 == 0 { "1.21.4" } else { "1.20.1" }], "page": "https://modrinth.com/mod/x"})
                })
                .collect();
            json!({"hits": hits, "total": 123_456, "has_more": true})
        }
        "horizon_registry_search" => {
            let hits: Vec<Value> = (0..6)
                .map(|i| {
                    json!({"id": format!("h{i}"), "kind": "native-mod", "title": format!("{LONG} {i}"), "author": "Horizon",
                        "summary": LONG, "version": "12.0.0-beta.4", "license": "Apache-2.0", "signed": i % 2 == 0, "official": true,
                        "downloads": 8123, "permission": "Compiled into the game."})
                })
                .collect();
            json!({"hits": hits, "categories": ["decoration"]})
        }
        "list_content_categories" => json!([{"slug": "t", "name": "Technology"}]),
        "get_home_stats" => {
            json!({"playtime_s": 7300, "instances": 7, "launches": 90, "mods": 1214})
        }
        "get_release_notes" => {
            return json!({"ok": false, "error": {"code": "network", "message": "offline"}})
        }
        "list_mods" => {
            let mods: Vec<Value> = (0..40)
                .map(|i| {
                    json!({"path": format!("mods/m{i}.jar"), "file": format!("{LONG}-{i}.jar"), "name": format!("{LONG} {i}"),
                        "version": "21.4.111-beta+neoforge", "enabled": i % 3 != 0, "level": if i % 5 == 0 { "red" } else { "" }})
                })
                .collect();
            json!({"mods": mods})
        }
        "packs_view" => {
            let pack = |id: &str| json!({"id": id, "title": format!("{LONG} {id}"), "file": format!("{LONG}.zip"), "enabled": true, "version": "1", "size": 10, "tracked": false, "source": "manual", "prov": {"state": "manual"}, "icon": false, "active": false, "description": LONG});
            json!({"resource": [pack("a"), pack("b")], "shader": [pack("s")], "history": [], "presets": [], "previous": "", "active": "", "active_listed": true, "type": "java", "mc_version": "1.21.4", "format": 46, "engine": {"state": "ready", "engine": "iris", "offer": ""}})
        }
        "remove_datapack" => json!({"id": "t1"}),
        "list_datapacks" => json!([
            {"world": LONG, "file": format!("{LONG}.zip"), "size": 4_200_000},
            {"world": "Skylands", "file": "tweaks", "size": 0}
        ]),
        "horizon_native_view" => {
            let mods: Vec<Value> = (0..3)
                .map(|i| {
                    json!({"file": format!("m{i}.hnmod"), "name": format!("{LONG} {i}"), "kind": "native", "author": "Horizon", "size": 4096, "source": "registry", "signature": "minisign", "toggle": true, "enabled": true})
                })
                .collect();
            json!({"mods": mods, "java_mods": [], "profile": "performance", "prerequisites": null,
                "status": {"state": "needs_rebuild", "why": "profile", "built_profile": "dev"}})
        }
        "list_worlds" => {
            json!([{"folder": "w1", "name": LONG, "size": 128_000_000, "last_played": 1_700_000_000, "game_mode": "survival", "hardcore": true}])
        }
        "list_servers" => {
            json!([{"index": 0, "name": LONG, "address": "a-very-long-server-address.example.net:25566"}])
        }
        "check_health" => {
            json!({"findings": [{"id": "f1", "title": LONG, "detail": LONG, "severity": "amber", "fixes": []}], "ignored": [], "summary": {"worst": "amber", "amber": 1}})
        }
        "check_mod_updates" => json!({"updates": vec![json!({}); 137]}),
        "list_home_servers" => json!([]),
        "get_integrations" => json!({}),
        "horizon_status" => json!({"step": "ready", "owner": true, "supported": true, "builds": [
            {"id": "n1", "title": LONG, "horizon": "a1b2c3d", "minecraft": "26.3", "launch_api": 4, "prepared": true},
            {"id": "n2", "title": "Nightly 2026-10-27", "horizon": "", "minecraft": "26.3", "launch_api": 4, "prepared": false}]}),
        "horizon_server_status" => {
            json!({"available": true, "configured": true, "phase": "running", "tps": 20.0})
        }
        "horizon_server_logs" => json!([LONG, "Done"]),
        "get_paths" => json!({"data": "/nowhere"}),
        "get_storage_usage" => {
            json!({"free": 39_000_000_000u64, "categories": [{"key": "horizon", "size": 6_400_000_000u64}], "instances": [{"id": "hz", "size": 1_200_000_000u64}]})
        }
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
    let ui = json!({"theme": "dark", "layout": "vortex", "hero": true, "hero_skin": true});
    let workers = std::thread::available_parallelism()
        .map(|n| n.get().min(4))
        .unwrap_or(2)
        .min(PAGES.len().max(1));

    let bad: Vec<String> = std::thread::scope(|scope| {
        let accounts = &accounts;
        let ui = &ui;
        let handles: Vec<_> = (0..workers)
            .map(|tid| {
                scope.spawn(move || {
                    let bridge = Bridge::new(
                        Arc::new(|n, a| answer_for(n, &a)),
                        Arc::new(EventBus::new()),
                        vec![],
                    );
                    let core = Core::new(bridge);
                    core.store.set(|s| AppState {
                        info: Some(json!({"version": "1.1.0", "features": {}, "configured": {}})),
                        config: Some(json!({"ui": ui.clone()})),
                        accounts: accounts.clone(),
                        ..s.clone()
                    });
                    let mut h = Headless::new(1280, 800).unwrap();
                    ui_u4::install(h.window(), core.clone(), |_| {});
                    testing::sync_calls(true);
                    let data = tempfile::tempdir().unwrap();
                    pages_u5::testing::install_on(h.window(), core.clone(), data.path().into());
                    vx_ui::shell_layout::set_accounts(accounts);

                    instance_wiring(h.window());

                    let mut local_bad = Vec::new();
                    for (_, page) in PAGES.iter().enumerate().filter(|(i, _)| i % workers == tid) {
                        if page.state.is_empty() {
                            u6view::apply(
                                h.window(),
                                &Snap::default(),
                                0.0,
                                0.0,
                                0.0,
                                &mut Icons::default(),
                            );
                        }
                        if page.route != "instance" {
                            pages_u5::testing::leave();
                            testing::navigate(page.route, &[]);
                        } else {
                            testing::navigate(page.route, &[("id", "i0")]);
                        }
                        for &(w, hh) in SIZES {
                            for &scale in SCALES {
                                h.resize(w, hh, scale);
                                // twice: `changed` handlers run after the first frame
                                h.show(ui, page.route);
                                if page.route == "instance" {
                                    stage_instance(h.window(), page.state, w, hh);
                                } else if page.route == "horizon" {
                                    stage_horizon(h.window(), page.state, w, hh);
                                } else if matches!(
                                    page.route,
                                    "instances" | "accounts" | "skin" | "settings"
                                ) {
                                    stage_plain(h.window(), page.route, page.state, w);
                                } else if !page.state.is_empty() {
                                    stage(h.window(), page.state, w, hh);
                                }
                                h.show(ui, page.route);
                                h.frame();
                                assert_eq!(h.window().window().scale_factor(), scale);
                                let els = walk(h.window());
                                let at = format!("{} {} {w}x{hh} @{scale}", page.route, page.state);
                                for b in page.boxes {
                                    assert!(els.iter().any(|e| e.is(&[b])), "{at}: no {b} found");
                                }
                                let tall = if hh >= 700 { page.tall } else { &[] };
                                for m in page.must.iter().chain(tall) {
                                    if !els.iter().any(|e| {
                                        e.content && e.name.contains(&format!(" \"{m}\" ["))
                                    }) {
                                        local_bad.push(format!("{at}: \"{m}\" is not on screen"));
                                    }
                                }
                                local_bad.extend(
                                    findings(&els, (w as f32, hh as f32), page.allow)
                                        .into_iter()
                                        .map(|f| format!("{at}: {f}")),
                                );
                            }
                        }
                    }
                    local_bad
                })
            })
            .collect();
        handles
            .into_iter()
            .flat_map(|handle| handle.join().unwrap())
            .collect()
    });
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
    let stretched = [
        el("tall", 0.0, 0.0, 100.0, 300.0, "DialogFrame", false, &[]),
        el("title", 10.0, 10.0, 30.0, 20.0, "Text", true, &[0]),
        el("field", 10.0, 120.0, 30.0, 20.0, "Text", true, &[0]),
        el("timer", 90.0, 150.0, 40.0, 10.0, "Text", true, &[0]),
    ];
    assert_eq!(
        findings(&stretched, (400.0, 400.0), &[]),
        [
            "timer is cut off by tall",
            "tall has an empty band of 90 at y 30",
            "tall is 140 taller than its content"
        ]
    );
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
