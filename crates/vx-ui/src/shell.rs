//! The native window (Slint, software renderer): title bar and controls, splash, theme applied from the token
//! table, window state reported to the shell, and the boot sequence of app.js. Everything here runs on the UI
//! thread; the backend is reached through `Bridge::spawn` (plain std threads) and results come back through
//! `invoke_from_event_loop`. The page bodies arrive in later phases; this is the empty shell.

use crate::core::Core;
use crate::host::{NativeHost, Placement, WindowCmd, WindowEvent};
use crate::i18n::t;
use crate::router::{Navigation, Router};
use crate::routes::{self, ROUTES};
use crate::session::{self, Session};
use crate::splash::{Gate, Reveal, Tracker, START_CAP_MS, START_MIN_MS};
use crate::startup::{self, Marks};
use crate::theme::{self, Theme as TokenTheme};
use serde_json::{json, Value};
use slint::winit_030::{winit, EventResult, WinitWindowAccessor};
use slint::{
    CloseRequestResponse, ComponentHandle, Image, LogicalPosition, LogicalSize, Timer, TimerMode,
};
use std::cell::RefCell;
use std::rc::Rc;
use std::sync::Arc;
use std::time::Duration;

pub mod ui {
    slint::include_modules!();
}
use ui::{AppWindow, Motion, Theme as SlintTheme};

const LEAVE_MS: u64 = 250;
static MARK: &str = include_str!("../../../vortexmc/ui/assets/mark.svg");

type Host = Arc<HostParts>;

struct HostParts {
    on_event: Arc<dyn Fn(WindowEvent) + Send + Sync>,
    on_close_request: Arc<dyn Fn() -> bool + Send + Sync>,
}

struct Shell {
    win: AppWindow,
    core: Arc<Core>,
    host: Host,
    tracker: Tracker,
    gate: Option<Gate>,
    router: Router,
    session: Session,
    start: std::time::Instant,
    first_paint: Option<u64>,
    ready_at: Option<u64>,
    splash_shown: bool,
    marker: std::path::PathBuf,
    timer: Timer,
    leave_timer: Timer,
    onboarding: Option<Value>,
}

thread_local! {
    static SHELL: RefCell<Option<Rc<RefCell<Shell>>>> = const { RefCell::new(None) };
}

fn with_shell<R>(f: impl FnOnce(&mut Shell) -> R) -> Option<R> {
    SHELL
        .with(|s| s.borrow().clone())
        .map(|s| f(&mut s.borrow_mut()))
}

/// Navigate from a page (U5): deferred to the event loop, so a page can ask while it holds its own state.
pub fn go(hash: &str) {
    let h = hash.to_string();
    let _ = slint::invoke_from_event_loop(move || {
        with_shell(|s| {
            if let Some(n) = s.router.go(&crate::shell_layout::landing(&h)) {
                s.navigated(&n);
            }
        });
    });
}

fn color(t: &TokenTheme, name: &str, fallback: slint::Color) -> slint::Color {
    t.color(name)
        .map(|c| {
            let [r, g, b, a] = c.to_u8();
            slint::Color::from_argb_u8(a, r, g, b)
        })
        .unwrap_or(fallback)
}

fn len(t: &TokenTheme, name: &str, fallback: f32) -> f32 {
    t.px(name).map(|v| v as f32).unwrap_or(fallback)
}

/// The first family of a font stack that the app bundles or the system names; generic keywords give "" (default).
fn first_family(stack: &str) -> String {
    stack
        .split(',')
        .map(|f| f.trim().trim_matches('"').trim_matches('\'').to_string())
        .find(|f| {
            !f.is_empty()
                && !matches!(
                    f.as_str(),
                    "system-ui"
                        | "-apple-system"
                        | "sans-serif"
                        | "serif"
                        | "monospace"
                        | "ui-monospace"
                )
        })
        .map(|f| crate::fonts::native_family(&f).to_string())
        .unwrap_or_default()
}

/// Write the token table into the Slint `Theme` global: a theme switch is this one batch of properties.
pub(crate) fn paint(win: &AppWindow, t: &TokenTheme) {
    let g = win.global::<SlintTheme>();
    let d = slint::Color::from_rgb_u8(0, 0, 0);
    g.set_bg(color(t, "--bg", d));
    g.set_surface_1(color(t, "--surface-1", d));
    g.set_surface_2(color(t, "--surface-2", d));
    g.set_surface_3(color(t, "--surface-3", d));
    g.set_border(color(t, "--border", d));
    g.set_text_1(color(t, "--text-1", d));
    g.set_text_2(color(t, "--text-2", d));
    g.set_text_3(color(t, "--text-3", d));
    g.set_accent(color(t, "--accent", d));
    g.set_on_accent(color(t, "--on-accent", d));
    g.set_danger(color(t, "--status-danger", d));
    g.set_focus(color(t, "--focus", d));
    g.set_accent_text(color(t, "--accent-text", d));
    g.set_accent_soft_strong(color(t, "--accent-soft-strong", d));
    g.set_on_danger(color(t, "--on-danger", d));
    g.set_titlebar_h(len(t, "--titlebar-h", 32.0));
    g.set_window_btn_w(len(t, "--window-btn-w", 44.0));
    g.set_fs_xs(len(t, "--fs-xs", 12.0));
    g.set_radius(if crate::skin::prism_on() {
        0.0
    } else {
        len(t, "--radius", 12.0)
    });
    g.set_space_2(len(t, "--space-2", 8.0));
    g.set_space_3(len(t, "--space-3", 12.0));
    g.set_space_4(len(t, "--space-4", 16.0));
    // Prism's Qt text is about 12 px (Home.png: "Create Shortcut" is 88 px wide; Onest at 13 px gives 95)
    let qt = if crate::skin::prism_on() { 1.0 } else { 0.0 };
    g.set_fs_sm(len(t, "--fs-sm", 13.0) - qt);
    g.set_fs_md(len(t, "--fs-md", 14.0) - qt);
    g.set_fs_xl(len(t, "--fs-xl", 20.0));
    g.set_fs_2xl(len(t, "--fs-2xl", 28.0));
    g.set_ok(color(t, "--status-success", d));
    g.set_warn(color(t, "--status-warning", d));
    g.set_info(color(t, "--status-info", d));
    g.set_ok_soft(color(t, "--status-success-soft", d));
    g.set_warn_soft(color(t, "--status-warning-soft", d));
    g.set_info_soft(color(t, "--status-info-soft", d));
    g.set_danger_soft(color(t, "--status-danger-soft", d));
    g.set_accent_soft(color(t, "--accent-soft", d));
    g.set_overlay(color(t, "--overlay", d));
    g.set_radius_sm(if crate::skin::prism_on() {
        0.0
    } else {
        len(t, "--radius-sm", 8.0)
    });
    g.set_radius_lg(if crate::skin::prism_on() {
        0.0
    } else {
        len(t, "--radius-lg", 16.0)
    });
    g.set_space_1(len(t, "--space-1", 4.0));
    g.set_space_5(len(t, "--space-5", 20.0));
    g.set_space_6(len(t, "--space-6", 24.0));
    g.set_fs_lg(len(t, "--fs-lg", 16.0));
    g.set_control_h(len(t, "--control-h", 36.0));
    g.set_control_h_sm(len(t, "--control-h-sm", 28.0));
    g.set_control_h_lg(len(t, "--control-h-lg", 44.0));
    g.set_focus_width(len(t, "--focus-width", 2.0));
    g.set_font_sans(first_family(&t.text("--font-sans").unwrap_or_default()).into());
    g.set_font_display(first_family(&t.text("--font-display").unwrap_or_default()).into());
    // reduced motion zeroes every duration (--motion-scale: 0)
    let scale = crate::motion::motion_scale(t, false); // Lite halves it
    let ms = |name: &str, fb: f64| -> i64 {
        let v = match t.token(name) {
            Some(theme::Css::Time(v)) => v,
            _ => fb,
        };
        (v * scale) as i64
    };
    g.set_dur_1(ms("--dur-1", 90.0));
    g.set_dur_2(ms("--dur-2", 150.0));
    g.set_dur_3(ms("--dur-3", 220.0));
    g.set_dur_4(ms("--dur-4", 360.0));
    win.set_spin(scale > 0.0);
    win.global::<Motion>()
        .set_rich(crate::motion::rich_motion(t));
    win.global::<Motion>()
        .set_still(t.ui()["motion_mode"] == "motionless");
    // every look change (the "UI scale" slider too) comes through here; no winit window (headless) = nothing to zoom
    if let Some(os) = os_scale(win.window()) {
        let size = win.window().size();
        apply_zoom(win.window(), t, os, size);
    }
    crate::ui_u4::figure_rescale(); // the CPU-drawn player is made in screen pixels
    crate::shell_layout::paint_chrome(win, t); // U3: rail, bars, glass
}

fn svg_image(svg: Option<String>) -> Image {
    svg.and_then(|s| Image::load_from_svg_data(s.as_bytes()).ok())
        .unwrap_or_default()
}

fn set_icons(win: &AppWindow, maximized: bool, color: &str) {
    win.set_icon_minimize(svg_image(crate::icons::svg("minus", 16, color)));
    win.set_icon_maximize(svg_image(crate::icons::svg(
        if maximized { "copy" } else { "square" },
        16,
        color,
    )));
    win.set_icon_close(svg_image(crate::icons::svg("x", 16, color)));
    win.set_is_maximized(maximized);
    win.set_maximize_label(
        t(if maximized {
            "shell.restore_window"
        } else {
            "shell.maximize_window"
        })
        .into(),
    );
}

impl Shell {
    fn now(&self) -> u64 {
        self.start.elapsed().as_millis() as u64
    }

    fn hash(&self) -> String {
        self.router.current().to_hash()
    }

    /// Everything that is due, then arm one timer for the next deadline (no polling while nothing is pending).
    fn tick(&mut self) {
        let now = self.now();
        if self.first_paint.is_none() {
            self.first_paint = Some(now);
        }
        if let Some(r) = self.gate.as_mut().and_then(|g| g.poll(now)) {
            self.reveal(r);
        }
        let ready = self.core.store.get().config.is_some();
        let (hash, scroll) = (self.hash(), 0.0);
        self.session.poll(now, &hash, scroll, ready);
        self.core.toasts.lock().unwrap().tick(now);
        self.arm();
    }

    fn arm(&mut self) {
        let now = self.now();
        let next = [
            self.gate.as_ref().and_then(Gate::deadline),
            self.session.deadline(),
            self.core.toasts.lock().unwrap().deadline(),
        ]
        .into_iter()
        .flatten()
        .min();
        match next {
            Some(at) => self.timer.start(
                TimerMode::SingleShot,
                Duration::from_millis(at.saturating_sub(now).max(1)),
                || {
                    with_shell(|s| s.tick());
                },
            ),
            None => self.timer.stop(),
        }
    }

    fn step(&mut self, id: &'static str) {
        let label = self.tracker.finish(id);
        self.win.set_status(label.into());
    }

    fn reveal(&mut self, r: Reveal) {
        tracing::debug!(target: "vortexmc", "splash left after {} ms ({:?})", r.elapsed, r.reason);
        self.win.set_splash_leaving(true);
        let weak = self.win.as_weak();
        self.leave_timer.start(
            TimerMode::SingleShot,
            Duration::from_millis(LEAVE_MS),
            move || {
                if let Some(w) = weak.upgrade() {
                    w.set_splash_visible(false);
                }
            },
        );
        self.report(r.elapsed);
    }

    /// startup.js `reportStartup`: the same marks, to `report_startup`.
    fn report(&mut self, splash_ms: u64) {
        let now = self.now();
        let m = Marks {
            first_paint: self.first_paint,
            revealed_at: now,
            ready_at: self.ready_at.unwrap_or(now),
            splash_shown: self.splash_shown,
            splash_ms,
        };
        let v = startup::marks_value(&m, startup::kind(&self.marker));
        self.core.bridge.spawn("report_startup", vec![v], |_| {});
    }

    /// Crit's rail lists the instances and Skins opens for the active profile: refreshed on every page change, redrawn only
    /// when what the rail shows changed (`layout_pages::rail_signature`).
    fn refresh_rail(&mut self) {
        crate::shell_layout::set_accounts(&self.core.store.get().accounts);
        let layout = crate::layouts::layout_of(self.core.theme.lock().unwrap().ui());
        if layout != "critlayout" && layout != "xmcllayout" {
            return;
        }
        self.core.bridge.spawn("list_instances", vec![], |r| {
            let list = r
                .ok()
                .and_then(|v| v["instances"].as_array().cloned())
                .unwrap_or_default();
            let _ = slint::invoke_from_event_loop(move || {
                with_shell(|s| {
                    if crate::shell_layout::set_instances(list) {
                        crate::shell_layout::paint_chrome(&s.win, &s.core.theme.lock().unwrap());
                    }
                });
            });
        });
    }

    fn navigated(&mut self, nav: &Navigation) {
        self.session.navigated(self.now());
        let layout = crate::layouts::layout_of(self.core.theme.lock().unwrap().ui());
        let title = nav
            .route
            .map(|r| {
                // Crit and Leather name Discover "Addons" and Skin "Skins" (layout_pages::page_label_key)
                crate::layout_pages::page_label_key(layout, r.id)
                    .map(t)
                    .unwrap_or_else(|| r.label())
            })
            .unwrap_or_else(|| t("states.page_not_found"));
        crate::shell_layout::set_route(nav.route.map_or("", |r| r.id), &title);
        self.core.route_changed(
            nav.route.map_or("", |r| r.id),
            nav.location.query.get("id").map(String::as_str),
        );
        // `view=addons` opens the View addons dialog of Crit and Leather (the row button's shot hook)
        if nav.location.query.get("view").map(String::as_str) == Some("addons") {
            crate::layout_leather::set_addons_view(true);
        }
        crate::u6host::route_changed(nav.route.map_or("", |r| r.id), &nav.location.query);
        crate::ui_u4::navigated(nav.route.map_or("", |r| r.id), &nav.location.query);
        let q = nav
            .location
            .query
            .iter()
            .map(|(k, v)| format!("{k}={}", crate::router::percent_encode(v)))
            .collect::<Vec<_>>()
            .join("&");
        crate::shell_layout::visited(&if q.is_empty() {
            format!("#{}", nav.location.path)
        } else {
            format!("#{}?{q}", nav.location.path)
        });
        self.refresh_rail();
        crate::shell_layout::paint_chrome(&self.win, &self.core.theme.lock().unwrap());
        self.win.set_page_title(title.into());
        crate::pages_u5::navigated(nav.route.map_or("", |r| r.id), &nav.location.query); // the Instances and Instance pages
        self.arm();
    }

    fn booted(&mut self, result: Result<(), crate::bridge::ApiError>) {
        self.step("profiles");
        match result {
            Err(e) => {
                tracing::error!("boot failed: {}", e.message);
                // app.js: no_backend gets its own state; anything else the generic error state with its code
                let (title, body) = if e.code == "no_backend" {
                    (t("states.vortexmc_is_not_connected"), e.message.clone())
                } else {
                    (
                        t("states.something_went_wrong"),
                        format!(
                            "{}\n{}",
                            e.message,
                            crate::i18n::t_with("states.code_code", &[("code", &e.code)])
                        ),
                    )
                };
                self.win.set_error_title(title.into());
                self.win.set_error_text(body.into());
                self.win.set_page_title("".into());
                // retries are exhausted: let the splash go so the message is visible
                let now = self.now();
                self.ready_at = Some(now);
                if let Some(g) = self.gate.as_mut() {
                    g.ready(now);
                }
                self.step("caches");
                self.step("home");
                self.finish_without_splash();
                self.arm();
            }
            Ok(()) => {
                let state = self.core.store.get();
                let cfg = state.config.clone().unwrap_or(Value::Null);
                paint(&self.win, &self.core.theme.lock().unwrap());
                {
                    // the tint layer changes the theme off the UI thread: repaint on it
                    let w = self.win.as_weak();
                    self.core.start_auto_tint(move || {
                        let w = w.clone();
                        let _ = slint::invoke_from_event_loop(move || {
                            if let (Some(win), Some(core)) =
                                (w.upgrade(), with_shell(|s| s.core.clone()))
                            {
                                paint(&win, &core.theme.lock().unwrap());
                                crate::shell_layout::paint_chrome(
                                    &win,
                                    &core.theme.lock().unwrap(),
                                );
                            }
                        });
                    });
                }
                if let Some(v) = state.info.as_ref().and_then(|i| i["version"].as_str()) {
                    self.win.set_version(format!("v{v}").into());
                }
                let first = session::start_route(&cfg, ROUTES, "").unwrap_or_default();
                // Prism's main window is the instance list (a saved last page such as Home or an instance window would
                // open blank or a hero): Prism always starts there
                let first = if cfg["ui"]["layout"] == "prismlayout" {
                    "#/instances".to_string()
                } else {
                    first
                };
                let nav = self.router.start(&first);
                self.navigated(&nav);
                self.step("home");
                self.step("caches");
                self.ready_at = Some(self.now());
                let now = self.now();
                if let Some(g) = self.gate.as_mut() {
                    g.ready(now);
                }
                self.finish_without_splash();
                self.arm();
            }
        }
    }

    fn finish_without_splash(&mut self) {
        if self.gate.is_none() {
            self.report(0);
        }
    }

    /// The first run wizard is U4's; until then its answer is kept for it.
    fn onboarding(&mut self, ob: Option<Value>) {
        crate::ui_u4::onboarding(ob.clone());
        self.onboarding = ob;
    }

    fn quit(&mut self) {
        self.session
            .flush(&self.hash(), 0.0, self.core.store.get().config.is_some());
        self.router.shutdown();
        let _ = slint::quit_event_loop();
    }

    fn command(&mut self, c: WindowCmd) {
        let win = self.win.clone_strong();
        let w = win.window();
        match c {
            WindowCmd::Minimize => w.set_minimized(true),
            WindowCmd::Maximize => w.set_maximized(true),
            WindowCmd::Restore => {
                if w.is_minimized() {
                    w.set_minimized(false)
                } else {
                    w.set_maximized(false)
                }
            }
            WindowCmd::Hide => {
                let _ = self.win.hide();
            }
            WindowCmd::Show => {
                let _ = self.win.show();
                w.set_minimized(false);
                w.with_winit_window(|w| w.focus_window());
            }
            WindowCmd::Close => {
                if (self.host.on_close_request)() {
                    self.quit();
                    return;
                }
            }
            WindowCmd::Destroy => {
                self.quit();
                return;
            }
            WindowCmd::Resize(width, height) => {
                w.set_size(LogicalSize::new(width as f32, height as f32))
            }
            WindowCmd::Title(title) => self.win.set_window_title(title.into()),
            WindowCmd::Progress(..) => {} // the taskbar progress is the shell's (Windows taskbar.rs); winit has no API for it
        }
        let max = w.is_maximized();
        let color = self
            .core
            .theme
            .lock()
            .unwrap()
            .text("--text-2")
            .unwrap_or_else(|| "#b1bcc4".into());
        set_icons(&self.win, max, &color);
    }
}

/// Fullscreen (ours or the window manager's): the screen's size and place are not the window's, so they are not saved.
fn covers_screen(w: &slint::Window) -> bool {
    w.with_winit_window(|w| w.fullscreen().is_some()) == Some(true)
}

/// Slint's `full-screen` (which hides the title bar and grips) follows the real window, so the bar cannot stay hidden.
fn sync_fullscreen(w: &slint::Window) {
    if let Some(real) = w.with_winit_window(|w| w.fullscreen().is_some()) {
        if w.is_fullscreen() != real {
            w.set_fullscreen(real);
        }
    }
}

/// The monitor's own scale (`SLINT_SCALE_FACTOR` wins, as in Slint's backend). `None` before the window exists.
fn os_scale(w: &slint::Window) -> Option<f32> {
    let winit = w.with_winit_window(|w| w.scale_factor() as f32)?;
    let forced = std::env::var("SLINT_SCALE_FACTOR").ok();
    Some(
        forced
            .and_then(|v| v.parse().ok())
            .filter(|v| *v > 0.0)
            .unwrap_or(winit),
    )
}

/// `ui_scale` times the monitor's own scale (ADR 0001: one multiplier covers every length). Slint does not lay out
/// again on a scale change, so the new logical size goes with it.
fn apply_zoom(w: &slint::Window, t: &TokenTheme, os: f32, size: slint::PhysicalSize) {
    if size.width == 0 || size.height == 0 {
        return; // minimized
    }
    let wanted = t.px("--ui-scale").unwrap_or(1.0);
    let factor = os * theme::zoom(wanted, os, size.width, size.height);
    if (w.scale_factor() - factor).abs() < 1e-4 {
        return;
    }
    w.dispatch_event(slint::platform::WindowEvent::ScaleFactorChanged {
        scale_factor: factor,
    });
    w.dispatch_event(slint::platform::WindowEvent::Resized {
        size: size.to_logical(factor),
    });
}

/// What the window's `set-full` asks for (F11, Escape).
pub fn install_fullscreen(win: &AppWindow) {
    let weak = win.as_weak();
    let was_max = std::cell::Cell::new(false); // maximized before fullscreen, restored after
    win.on_set_full(move |on| {
        let Some(win) = weak.upgrade() else { return };
        let w = win.window();
        // winit directly (Slint's own path leaves a frameless Windows window as it was); None = no winit window (headless)
        let done = w.with_winit_window(|ww| {
            if on {
                was_max.set(ww.is_maximized());
                ww.set_fullscreen(Some(winit::window::Fullscreen::Borderless(
                    ww.current_monitor(),
                )));
            } else {
                ww.set_fullscreen(None);
                ww.set_maximized(was_max.get());
                if win.get_frameless() {
                    ww.set_decorations(false);
                }
            }
        });
        if done.is_none() {
            w.set_fullscreen(on);
        } else {
            sync_fullscreen(w);
        }
    });
}

fn placement_apply(win: &AppWindow, p: &Placement) {
    let w = win.window();
    w.set_size(LogicalSize::new(p.width as f32, p.height as f32));
    if let Some((x, y)) = p.position {
        w.set_position(LogicalPosition::new(x as f32, y as f32));
    }
    if p.maximized {
        w.set_maximized(true);
    }
}

/// Open the window and run until quit. Returns when the event loop ends (the process then exits).
/// Navigate to a hash (a page asked for it: a card, a back link, a finished install).
pub fn go_to(hash: &str) {
    with_shell(|s| {
        if let Some(n) = s.router.go(&crate::shell_layout::landing(hash)) {
            s.navigated(&n);
        }
    });
}

/// Discover reports what it wants remembered between visits.
pub fn remember_discover(v: &Value) {
    with_shell(|s| {
        let now = s.now();
        s.session.remember(now, |p| {
            p.tab = v["tab"].as_str().unwrap_or("").into();
            p.query = v["query"].as_str().unwrap_or("").into();
            p.filters = v["filters"].as_object().cloned().unwrap_or_default();
        });
    });
}

/// The desktop file's name without `.desktop`: Flatpak names it after the app ID.
fn app_id(flatpak_id: Option<String>) -> String {
    flatpak_id.unwrap_or_else(|| "vortexmc".into())
}

pub fn run(host: NativeHost) -> Result<(), String> {
    slint::BackendSelector::new()
        .backend_name("winit".into())
        .renderer_name("software".into())
        .select()
        .map_err(|e| format!("could not start the software renderer: {e}"))?;
    // lets the desktop match the window to its launcher entry
    let _ = slint::set_xdg_app_id(app_id(std::env::var("FLATPAK_ID").ok()));
    let NativeHost {
        bridge,
        ui,
        placement,
        splash,
        frameless,
        link: _,
        data_dir,
        started,
        commands,
        on_event,
        on_close_request,
        on_ready,
        icons,
        on_exit,
        single,
    } = host;
    let core = Core::new(bridge.clone());
    let subs = core.subscribe_events();
    // the bar's account chip and the Skins link follow the active account at once, not at the next page change
    let _accounts_sub = core.store.select(
        |s| s.accounts.clone(),
        |_| {
            let _ = slint::invoke_from_event_loop(|| {
                with_shell(|s| {
                    crate::shell_layout::set_accounts(&s.core.store.get().accounts);
                    crate::shell_layout::paint_chrome(&s.win, &s.core.theme.lock().unwrap());
                });
            });
        },
    );
    {
        let mut th = core.theme.lock().unwrap();
        th.apply(&ui);
    }

    crate::shell_layout::set_backgrounds_dir(data_dir.join("backgrounds"));
    let win = AppWindow::new().map_err(|e| format!("could not open its window: {e}"))?;
    win.set_frameless(frameless);
    install_fullscreen(&win);
    // entrances play in the real window only (ui/motion.slint)
    win.global::<Motion>().set_enter(true);
    win.set_app_name(t("shell.app_name").into());
    win.set_window_title(t("shell.app_name").into());
    win.set_window_controls_label(t("shell.window_controls").into());
    win.set_minimize_label(t("shell.minimize_window").into());
    win.set_close_label(t("shell.close_window").into());
    win.set_fullscreen_label(t("shell.fullscreen_window").into());
    win.set_icon_fullscreen(svg_image(crate::icons::svg("monitor", 16, "#b1bcc4")));
    win.set_brand(svg_image(Some(MARK.to_string())));
    let arc = |d: &str| {
        svg_image(Some(format!("<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"0 0 72 72\"><path d=\"{d}\" fill=\"none\" stroke=\"#000\" stroke-width=\"2\"/></svg>")))
    };
    win.set_ring_top(arc("M 11.25 11.25 A 35 35 0 0 1 60.75 11.25"));
    win.set_ring_right(arc("M 60.75 11.25 A 35 35 0 0 1 60.75 60.75"));
    paint(&win, &core.theme.lock().unwrap());
    set_icons(
        &win,
        placement.maximized,
        &core
            .theme
            .lock()
            .unwrap()
            .text("--text-2")
            .unwrap_or_else(|| "#b1bcc4".into()),
    );
    placement_apply(&win, &placement);

    let tracker = Tracker::new(vec![
        ("profiles", t("app.loading_profiles")),
        ("caches", t("app.warming_caches")),
        ("home", t("app.opening_home")),
    ]);
    let gate = splash.then(|| {
        Gate::new(
            started.elapsed().as_millis() as u64,
            START_MIN_MS,
            START_CAP_MS,
        )
    });
    crate::ui_u4::install(&win, core.clone(), |hash| {
        with_shell(|s| {
            if let Some(n) = s.router.go(&crate::shell_layout::landing(&hash)) {
                s.navigated(&n);
            }
        });
    });
    win.set_font_test(std::env::var("VORTEXMC_UI_FONTTEST").is_ok());
    crate::pages_u5::install(&win, core.clone(), data_dir.clone());
    {
        let st = core.store.clone();
        crate::gallery::install_sound(&win, move || st.get().ui().clone());
    }
    if crate::gallery::wanted() {
        crate::gallery::install(&win);
        win.set_gallery_visible(true);
        if let Some(y) = std::env::var("VORTEXMC_UI_GALLERY_SCROLL")
            .ok()
            .and_then(|v| v.parse::<f32>().ok())
        {
            win.set_gallery_scroll(y);
        }
    }
    if splash {
        win.set_splash_visible(true);
        win.set_status(tracker.status().into());
    }

    let weak = win.as_weak();
    crate::shell_layout::install(&win, |hash| {
        with_shell(|s| {
            if let Some(n) = s.router.go(&crate::shell_layout::landing(&hash)) {
                s.navigated(&n);
            }
        });
    });
    crate::shell_layout::install_history(&win, |hash| {
        with_shell(|s| {
            if let Some(n) = s.router.go(&crate::shell_layout::landing(&hash)) {
                s.navigated(&n);
            }
        });
    });
    crate::shell_layout::install_pick(&win, |id| {
        with_shell(|s| {
            crate::ui_u4::pick_instance(&id);
            crate::shell_layout::paint_chrome(&s.win, &s.core.theme.lock().unwrap());
        });
    });
    crate::layout_crit::install(&win);
    crate::u6host::install_into_shell(&win, &core, icons);
    let order_store = core.store.clone();
    let router = Router::new(
        Box::new(|_| None), // page bodies arrive in U4 and later
        Box::new(move |n| {
            let _ = n; // the shell's own `navigated` updates the title and the session
        }),
        Box::new(move || {
            routes::visible_routes(ROUTES, order_store.get().ui())
                .iter()
                .map(|r| r.id.to_string())
                .collect()
        }),
    );
    let save_bridge = bridge.clone();
    let session = Session::new(
        ROUTES,
        Box::new(move |v| save_bridge.spawn("save_session", vec![v], |_| {})),
    );

    let host_parts: Host = Arc::new(HostParts {
        on_event,
        on_close_request,
    });
    let shell = Rc::new(RefCell::new(Shell {
        win: win.clone_strong(),
        core: core.clone(),
        host: host_parts.clone(),
        tracker,
        gate,
        router,
        session,
        start: started,
        first_paint: None,
        ready_at: None,
        splash_shown: splash,
        marker: data_dir.join("ui_warm"),
        timer: Timer::default(),
        leave_timer: Timer::default(),
        onboarding: None,
    }));
    SHELL.with(|s| *s.borrow_mut() = Some(shell.clone()));

    // title bar: the buttons go through the backend's window controller (close to tray, maximize toggle) like titlebar.js
    {
        let b = bridge.clone();
        let w = weak.clone();
        win.on_window_action(move |action| {
            let (b2, w2) = (b.clone(), w.clone());
            b2.clone()
                .spawn("window_action", vec![json!(action.as_str())], move |r| {
                    let _ = slint::invoke_from_event_loop(move || {
                        let Some(win) = w2.upgrade() else { return };
                        match r {
                            Ok(v) => {
                                let max = v["maximized"].as_bool().unwrap_or(false);
                                let color =
                                    with_shell(|s| s.core.theme.lock().unwrap().text("--text-2"))
                                        .flatten()
                                        .unwrap_or_else(|| "#b1bcc4".into());
                                set_icons(&win, max, &color);
                            }
                            Err(e) => with_shell(|s| {
                                s.core.toasts.lock().unwrap().show(
                                    s.now(),
                                    crate::overlay::Kind::Error,
                                    &e.message,
                                    None,
                                );
                                s.arm();
                            })
                            .unwrap_or(()),
                        }
                    });
                });
        });
        let w = weak.clone();
        win.on_toggle_maximize(move || {
            if let Some(win) = w.upgrade() {
                win.invoke_window_action("maximize".into());
            }
        });
        let w = weak.clone();
        win.on_begin_drag(move || {
            if let Some(win) = w.upgrade() {
                win.window().with_winit_window(|w| w.drag_window());
            }
        });
        let w = weak.clone();
        win.on_begin_resize(move |dir| {
            if let Some(win) = w.upgrade() {
                let d = resize_direction(&dir);
                win.window().with_winit_window(|w| w.drag_resize_window(d));
            }
        });
    }

    // the close button of the system frame, and Alt+F4
    {
        let hp = host_parts.clone();
        win.window().on_close_requested(move || {
            if (hp.on_close_request)() {
                let _ = with_shell(|s| s.quit());
                CloseRequestResponse::HideWindow
            } else {
                CloseRequestResponse::KeepWindowShown // the controller hid it to the tray
            }
        });
    }

    // window state for the shell: size, position, maximized/minimized (logical pixels)
    {
        let hp = host_parts.clone();
        // X11/XWayland delivers a button press BEFORE the motion that put the pointer there, so Slint hit-tests the
        // press at the previous position and the first click on anything is lost. Hold the press until the motion
        // (or a short timeout) and replay it at the right place; Wayland orders its events and needs none of this.
        let x11 = std::cell::OnceCell::new(); // the winit window may not exist yet here: ask on the first event
        let fix = Rc::new(RefCell::new(PressFix::default()));
        let weak = win.as_weak();
        let press = Rc::new(move |at: Option<(f32, f32)>| {
            if let (Some(w), Some((x, y))) = (weak.upgrade(), at) {
                w.window()
                    .dispatch_event(slint::platform::WindowEvent::PointerPressed {
                        position: slint::LogicalPosition::new(x, y),
                        button: slint::platform::PointerEventButton::Left,
                    });
            }
        });
        let weak = win.as_weak();
        win.window().on_winit_window_event(move |window, ev| {
            use winit::event::WindowEvent as W;
            if *x11.get_or_init(|| window_is_x11(window)) {
                match ev {
                    W::CursorMoved { position, .. } => {
                        let s = weak.upgrade().map_or(1.0, |w| w.window().scale_factor());
                        let at = fix
                            .borrow_mut()
                            .moved((position.x as f32 / s, position.y as f32 / s));
                        press(at);
                    }
                    W::MouseInput {
                        state,
                        button: winit::event::MouseButton::Left,
                        ..
                    } => {
                        if *state == winit::event::ElementState::Pressed {
                            fix.borrow_mut().pressed();
                            let (fix, press) = (fix.clone(), press.clone());
                            slint::Timer::single_shot(Duration::from_millis(15), move || {
                                let at = fix.borrow_mut().timeout();
                                press(at);
                            });
                            return EventResult::PreventDefault;
                        }
                        let at = fix.borrow_mut().released();
                        press(at);
                    }
                    _ => {}
                }
            }
            match ev {
                W::RedrawRequested => crate::ui_u4::window_drew(),
                W::Resized(size) => {
                    let (scale, max, min) = window
                        .with_winit_window(|w| {
                            (
                                w.scale_factor(),
                                w.is_maximized(),
                                w.is_minimized().unwrap_or(false),
                            )
                        })
                        .unwrap_or((1.0, false, false));
                    let l = size.to_logical::<f64>(scale);
                    sync_fullscreen(window);
                    if !covers_screen(window) {
                        (hp.on_event)(WindowEvent::Resized {
                            width: l.width,
                            height: l.height,
                            maximized: max,
                            minimized: min,
                        });
                    }
                    let _ = with_shell(|s| {
                        // the compact rail, the modal sizes and the bars follow the window, not only the next page change
                        let t = s.core.theme.lock().unwrap();
                        let physical = slint::PhysicalSize::new(size.width, size.height);
                        if let Some(os) = os_scale(window) {
                            apply_zoom(window, &t, os, physical);
                        }
                        crate::ui_u4::figure_rescale();
                        // in the zoomed units the pages are laid out in
                        let z = physical.to_logical(window.scale_factor());
                        let (lw, lh) = (z.width as usize, z.height as usize);
                        let ui = t.ui().clone();
                        crate::shell_layout::paint_chrome_sized(&s.win, &t, &ui, lw, lh);
                        // snap, Win+arrows and dragging maximize without our buttons: the title bar follows
                        if !min && s.win.get_is_maximized() != max {
                            let color = t.text("--text-2").unwrap_or_else(|| "#b1bcc4".into());
                            set_icons(&s.win, max, &color);
                        }
                    });
                }
                // Slint takes the new monitor scale after this handler and drops the zoom: put it back afterwards
                W::ScaleFactorChanged { .. } => {
                    slint::Timer::single_shot(Duration::ZERO, || {
                        let _ = with_shell(|s| paint(&s.win, &s.core.theme.lock().unwrap()));
                    });
                }
                W::Moved(pos) => {
                    let scale = window
                        .with_winit_window(|w| w.scale_factor())
                        .unwrap_or(1.0);
                    let l = pos.to_logical::<f64>(scale);
                    if !covers_screen(window) {
                        (hp.on_event)(WindowEvent::Moved { x: l.x, y: l.y });
                    }
                }
                _ => {}
            }
            EventResult::Propagate
        });
    }

    // commands from the backend's window controller (any thread) -> the UI thread
    std::thread::Builder::new()
        .name("vx-window-cmds".into())
        .spawn(move || {
            for cmd in commands {
                if slint::invoke_from_event_loop(move || {
                    with_shell(|s| s.command(cmd));
                })
                .is_err()
                {
                    break; // the event loop is gone
                }
            }
        })
        .map_err(|e| e.to_string())?;

    // a second copy asking this one to come to the front
    if let Some(listener) = single {
        crate::single::serve(listener, bridge.restarting(), |_link| {
            let _ = slint::invoke_from_event_loop(|| {
                with_shell(|s| s.command(WindowCmd::Show));
            });
        });
    }

    // panics on the UI thread end up in the launcher log, like window.onerror did (a backend thread's panic is the
    // backend's own to log: it is not a UI error)
    {
        let c = core.clone();
        let ui_thread = std::thread::current().id();
        let prev = std::panic::take_hook();
        std::panic::set_hook(Box::new(move |info| {
            if std::thread::current().id() == ui_thread {
                c.report_error(
                    &info.to_string(),
                    &std::backtrace::Backtrace::capture().to_string(),
                );
            }
            prev(info);
        }));
    }

    win.show()
        .map_err(|e| format!("could not open its window: {e}"))?;
    on_ready();
    let _ = with_shell(|s| s.tick()); // first frame is up: the first-paint mark, and the splash gate is armed

    // boot() off the UI thread, then back; the onboarding answer is asked in parallel
    {
        core.onboarding(|ob| {
            let _ = slint::invoke_from_event_loop(move || {
                with_shell(|s| s.onboarding(ob));
            });
        });
        let c = core.clone();
        std::thread::Builder::new()
            .name("vx-boot".into())
            .spawn(move || {
                let r = c.boot();
                let _ = slint::invoke_from_event_loop(move || {
                    with_shell(|s| s.booted(r));
                });
            })
            .map_err(|e| e.to_string())?;
    }

    // development: VORTEXMC_UI_SNAPSHOT=/path/out.ppm writes the rendered window after VORTEXMC_UI_SNAPSHOT_MS (default 3500)
    let snap_timer = Timer::default();
    if let Ok(path) = std::env::var("VORTEXMC_UI_SNAPSHOT") {
        let ms = std::env::var("VORTEXMC_UI_SNAPSHOT_MS")
            .ok()
            .and_then(|v| v.parse().ok())
            .unwrap_or(3500);
        let w = win.as_weak();
        snap_timer.start(
            TimerMode::SingleShot,
            Duration::from_millis(ms),
            move || {
                let Some(w) = w.upgrade() else { return };
                match w.window().take_snapshot() {
                    Ok(buf) => {
                        let mut out =
                            format!("P6\n{} {}\n255\n", buf.width(), buf.height()).into_bytes();
                        out.extend(buf.as_bytes().chunks(4).flat_map(|p| [p[0], p[1], p[2]]));
                        let _ = std::fs::write(&path, out);
                    }
                    Err(e) => tracing::warn!("snapshot failed: {e}"),
                }
            },
        );
    }

    // development: VORTEXMC_UI_CLICKS="x,y;x,y" (logical px) moves, presses and releases the left button at each point, one event
    // every 150 ms (like a real mouse, with the loop running between them) after VORTEXMC_UI_CLICKS_MS (default 3000): the
    // Slint-level input path of the real window, with no desktop input
    let click_timer = Timer::default();
    if let Ok(list) = std::env::var("VORTEXMC_UI_CLICKS") {
        let pts: Vec<(f32, f32)> = list
            .split(';')
            .filter_map(|p| {
                let (x, y) = p.split_once(',')?;
                Some((x.trim().parse().ok()?, y.trim().parse().ok()?))
            })
            .collect();
        let after: u64 = std::env::var("VORTEXMC_UI_CLICKS_MS")
            .ok()
            .and_then(|v| v.parse().ok())
            .unwrap_or(3000);
        let w = win.as_weak();
        let t0 = std::time::Instant::now();
        let step = std::cell::Cell::new(0usize);
        click_timer.start(TimerMode::Repeated, Duration::from_millis(150), move || {
            if (t0.elapsed().as_millis() as u64) < after {
                return;
            }
            let n = step.get();
            step.set(n + 1);
            let Some((x, y)) = pts.get(n / 4).copied() else {
                return;
            };
            let Some(w) = w.upgrade() else { return };
            use slint::platform::{PointerEventButton as B, WindowEvent as E};
            let position = slint::LogicalPosition::new(x, y);
            let win = w.window();
            match n % 4 {
                0 => win.dispatch_event(E::PointerMoved { position }),
                1 => win.dispatch_event(E::PointerPressed {
                    position,
                    button: B::Left,
                }),
                2 => win.dispatch_event(E::PointerReleased {
                    position,
                    button: B::Left,
                }),
                _ => {}
            }
        });
    }

    // development: VORTEXMC_UI_TOUR="home,discover,..." with VORTEXMC_UI_TOUR_DIR visits each hash and writes <dir>/<n>-<hash>.ppm
    let tour_timer = Timer::default();
    if let (Ok(tour), Ok(dir)) = (
        std::env::var("VORTEXMC_UI_TOUR"),
        std::env::var("VORTEXMC_UI_TOUR_DIR"),
    ) {
        let hashes: Vec<String> = tour.split(',').map(|h| h.trim().to_string()).collect();
        let w = win.as_weak();
        let step = std::cell::Cell::new(0usize);
        tour_timer.start(
            TimerMode::Repeated,
            Duration::from_millis(
                std::env::var("VORTEXMC_UI_TOUR_MS")
                    .ok()
                    .and_then(|v| v.parse().ok())
                    .unwrap_or(3500),
            ),
            move || {
                let i = step.get();
                step.set(i + 1);
                if i > 0 {
                    if let Some(w) = w.upgrade() {
                        #[cfg(feature = "uicheck")]
                        if let Ok(f) = std::env::var("VORTEXMC_UI_CHECK") {
                            use std::io::Write;
                            if let Ok(mut f) = std::fs::OpenOptions::new()
                                .create(true)
                                .append(true)
                                .open(f)
                            {
                                for l in crate::uicheck::check(&w) {
                                    let _ = writeln!(f, "{}\t{l}", hashes[i - 1]);
                                }
                            }
                        }
                        if let Ok(buf) = w.window().take_snapshot() {
                            let mut out =
                                format!("P6\n{} {}\n255\n", buf.width(), buf.height()).into_bytes();
                            out.extend(buf.as_bytes().chunks(4).flat_map(|p| [p[0], p[1], p[2]]));
                            let name = hashes[i - 1].replace(['/', '#'], "_");
                            let _ = std::fs::write(format!("{dir}/{:02}-{name}.ppm", i - 1), out);
                        }
                    }
                }
                if i < hashes.len() {
                    // "act:new-instance" presses a bar action (a dialog to shoot), anything else is a route
                    if let Some(a) = hashes[i].strip_prefix("act:") {
                        crate::pages_u5::bar_act(a);
                    } else if let Some(m) = hashes[i].strip_prefix("ui:") {
                        // `ui:capes` / `ui:mine`: the skin page's library tab and view (shots only)
                        match m {
                            "capes" => crate::ui_u4::lib_tab_chose(1),
                            "mine" => {
                                crate::ui_u4::lib_tab_chose(0);
                                crate::ui_u4::lib_view_chose(0);
                            }
                            _ => {}
                        }
                    } else if let Some(m) = hashes[i].strip_prefix("menu:") {
                        crate::pages_u5::bar_menu(m);
                    } else {
                        go(&hashes[i]);
                    }
                } else {
                    let _ = slint::quit_event_loop();
                }
            },
        );
    }

    let result = slint::run_event_loop_until_quit().map_err(|e| e.to_string());
    for s in subs {
        s.unsubscribe();
    }
    SHELL.with(|s| *s.borrow_mut() = None);
    on_exit();
    result
}

/// The edge or corner a resize grip stands for (`begin-resize` in shell.slint).
fn resize_direction(grip: &str) -> winit::window::ResizeDirection {
    use winit::window::ResizeDirection as D;
    match grip {
        "n" => D::North,
        "s" => D::South,
        "e" => D::East,
        "w" => D::West,
        "ne" => D::NorthEast,
        "nw" => D::NorthWest,
        "sw" => D::SouthWest,
        _ => D::SouthEast,
    }
}

fn window_is_x11(win: &slint::Window) -> bool {
    use winit::raw_window_handle::{HasWindowHandle, RawWindowHandle as R};
    win.with_winit_window(|w| {
        matches!(
            w.window_handle().map(|h| h.as_raw()),
            Ok(R::Xlib(_) | R::Xcb(_))
        )
    })
    .unwrap_or(false)
}

/// Orders X11's press-before-motion events (see the hook in `run`): each method says where to press now, if anywhere.
#[derive(Default)]
struct PressFix {
    pos: (f32, f32),
    pending: bool,
    down: bool,
}

impl PressFix {
    fn moved(&mut self, p: (f32, f32)) -> Option<(f32, f32)> {
        self.pos = p;
        self.release_held()
    }
    fn pressed(&mut self) {
        self.pending = true;
    }
    fn timeout(&mut self) -> Option<(f32, f32)> {
        self.release_held()
    }
    /// A release with no press seen (XWayland drops the first one after the pointer enters) gets its press made up.
    fn released(&mut self) -> Option<(f32, f32)> {
        let at = (self.pending || !self.down).then_some(self.pos);
        self.pending = false;
        self.down = false;
        at
    }
    fn release_held(&mut self) -> Option<(f32, f32)> {
        if !self.pending {
            return None;
        }
        self.pending = false;
        self.down = true;
        Some(self.pos)
    }
}

#[cfg(test)]
mod press_fix_tests {
    use super::PressFix;

    #[test]
    fn press_before_motion_lands_on_the_new_position() {
        let mut f = PressFix::default();
        f.moved((1.0, 1.0));
        f.pressed();
        assert_eq!(f.moved((9.0, 9.0)), Some((9.0, 9.0)));
        assert_eq!(f.released(), None);
    }

    #[test]
    fn press_without_motion_fires_on_timeout_or_release() {
        let mut f = PressFix::default();
        f.moved((2.0, 3.0));
        f.pressed();
        assert_eq!(f.timeout(), Some((2.0, 3.0)));
        assert_eq!(f.timeout(), None);
        assert_eq!(f.released(), None);
        f.pressed();
        assert_eq!(f.released(), Some((2.0, 3.0)));
    }

    #[test]
    fn the_window_is_named_after_the_desktop_file() {
        assert_eq!(super::app_id(None), "vortexmc");
        let id = "space.vortexmc.VortexMC";
        assert_eq!(super::app_id(Some(id.into())), id);
    }

    #[test]
    fn lone_release_gets_its_press() {
        let mut f = PressFix::default();
        f.moved((4.0, 4.0));
        assert_eq!(f.released(), Some((4.0, 4.0)));
    }
}
