use slint::winit_030::{winit, WinitWindowAccessor};
use slint::{CloseRequestResponse, ComponentHandle, LogicalSize};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;
use std::time::Instant;
use tour_capture::{frames_from_env, save_tour_shot, schedule};
use tour_theme::set_tour_theme;
use vx_ui_core::host::{NativeHost, WindowCmd};
use vx_ui_slint::{AppWindow, Chrome, DiscoverState, Nav, SettingsState, Tokens, World};

mod blur;
mod close;
mod frame_times;
mod header_feed;
mod position;
mod single_instance;
mod taskbar_progress;
mod toasts;
mod tour_capture;
mod tour_review;
mod tour_settings;
mod tour_theme;
mod wallpaper;

use wallpaper::{
    current_wallpaper_path, decode_target, start_wallpaper, tour_wallpaper, DEFAULT_WALLPAPER,
};

/// The PNG name for a tour entry, shared with scripts/local-shots.sh: a mockup state
/// (`Settings@37-settings-appearance`) is named by the state (`37-settings-appearance`); any other
/// state keeps its route (`Home@dropdown-open` -> `home-dropdown-open`).
pub(crate) fn shot_name(name: &str) -> String {
    let lower = name.to_ascii_lowercase();
    let clean = |s: &str| s.replace(['/', ':', '=', '@'], "-");
    match lower.split_once('@') {
        Some((_, state)) if state.starts_with(|c: char| c.is_ascii_digit()) => clean(state),
        Some((route, state)) => clean(&format!("{route}-{state}")),
        None => clean(&lower),
    }
}

/// Window size for the screenshot tour: `VORTEXMC_UI_TOUR_SIZE="WxH"`, else the 1920x1080 design canvas.
fn tour_size() -> (i64, i64) {
    std::env::var("VORTEXMC_UI_TOUR_SIZE")
        .ok()
        .and_then(|v| {
            let (w, h) = v.split_once(['x', 'X'])?;
            Some((w.trim().parse::<i64>().ok()?, h.trim().parse::<i64>().ok()?))
        })
        .filter(|(w, h)| *w > 0 && *h > 0)
        .unwrap_or((1920, 1080))
}

/// Maps a tour settings id (`settings/tab-order`) to the `SettingsState.section` label it shows.
/// Unknown ids pass through unchanged.
fn settings_section(id: &str) -> &str {
    match id {
        "appearance" => "Appearance",
        "interface" => "Interface",
        "tab-order" => "Tab order & visibility",
        "startup" => "Home & startup",
        "motion" => "Motion",
        "launcher" => "Launcher",
        "java" => "Java",
        "downloads" => "Downloads",
        "storage" => "Storage",
        "security" => "Security & privacy",
        "updates" => "Updates",
        "about" => "About",
        other => other,
    }
}

/// Every page is laid out on this logical canvas. The window scale factor maps it onto the physical window.
const DESIGN_WIDTH: f64 = 1920.0;
const DESIGN_HEIGHT: f64 = 1080.0;

/// Smallest window size, in OS (logical winit) pixels.
const MIN_OS_SIZE: (f64, f64) = (960.0, 540.0);
/// Largest share of the monitor a window may take at start-up.
const MAX_MONITOR_SHARE: f64 = 0.92;
/// Resize grab strip, in OS pixels.
const RESIZE_GRAB_OS: f32 = 6.0;

/// The design scale for a physical window: the canvas fits the window (16:9 or wider/taller on the other side).
fn design_fit(size: slint::PhysicalSize) -> f32 {
    (size.width as f64 / DESIGN_WIDTH).min(size.height as f64 / DESIGN_HEIGHT) as f32
}

/// Sets Slint's scale factor so the 1920x1080 logical canvas fits the physical window (monitor DPI included).
/// Only dispatches when the factor really changes; the Resized event refreshes the root's logical size,
/// since a scale-factor change alone does not move the window item.
fn apply_design_scale(window: &slint::Window, size: slint::PhysicalSize) {
    let wanted = design_fit(size);
    if (window.scale_factor() - wanted).abs() <= 0.001 {
        return;
    }
    let _ = window.dispatch_event_with_result(slint::platform::WindowEvent::ScaleFactorChanged {
        scale_factor: wanted,
    });
    let _ = window.dispatch_event_with_result(slint::platform::WindowEvent::Resized {
        size: LogicalSize::new(size.width as f32 / wanted, size.height as f32 / wanted),
    });
}

/// Runs the window. `attach` runs once on the UI thread after the window exists and before it shows;
/// whatever it returns (timers, controllers) stays alive until the window closes.
pub fn run(
    host: NativeHost,
    attach: impl FnOnce(&AppWindow) -> Box<dyn std::any::Any>,
) -> Result<(), String> {
    slint::BackendSelector::new()
        .backend_name("winit".into())
        .renderer_name("software".into())
        .select()
        .map_err(|e| e.to_string())?;
    let NativeHost {
        bridge,
        placement,
        started,
        commands,
        on_close_request,
        on_close_answer,
        on_event,
        on_ready,
        on_exit,
        wallpaper,
        single,
        splash,
        ..
    } = host;
    let ui = AppWindow::new().map_err(|e| e.to_string())?;
    ui.set_route("home".into());
    ui.set_linux(cfg!(target_os = "linux"));
    ui.global::<World>().set_arrived(!splash);
    let tour_enabled = std::env::var_os("VORTEXMC_UI_TOUR").is_some();
    // Frame offsets (ms) for motion strips; None: still shots. Motion frames keep the animations running.
    let motion_offsets = if tour_enabled {
        frames_from_env()?
    } else {
        None
    };
    // Screenshots are taken right after a route change, so they must not catch a page mid-slide.
    ui.set_still(tour_enabled && motion_offsets.is_none());
    let (initial_width, initial_height) = if tour_enabled {
        tour_size()
    } else {
        (placement.width, placement.height)
    };
    ui.window().set_size(LogicalSize::new(
        initial_width as f32,
        initial_height as f32,
    ));
    // Off: the saved accent is applied by the settings controller and must not be overwritten here.
    let custom_wallpaper = wallpaper;
    wallpaper::show_colors_early(&ui, custom_wallpaper.as_deref());
    // The wallpaper is decoded once the window exists, at its physical size (see `report` below).
    // Windows maximizes once the native window is set up (below): restoring the saved position afterwards would undo
    // it. The screenshot tour keeps its exact size there.
    let maximize_after_setup = cfg!(windows) && placement.maximized && !tour_enabled;
    if placement.maximized && !cfg!(windows) {
        ui.window().set_maximized(true);
    }
    let button_closer = on_close_request.clone();
    let command_closer = on_close_request.clone();
    let closer = on_close_request;
    ui.window().on_close_requested(move || {
        if closer() {
            // Closing for real ends the event loop. Hiding to the tray does not: the loop keeps running.
            let _ = slint::quit_event_loop();
            CloseRequestResponse::HideWindow
        } else {
            CloseRequestResponse::KeepWindowShown
        }
    });
    let _toasts = toasts::install(&ui, |name, f| Box::new(bridge.on(name, f)));
    let weak = ui.as_weak();
    let action_weak = weak.clone();
    // "refresh" is not handled here: the header's refresh button goes through `Nav.refresh-page` (vx-ui-pages).
    ui.on_window_action(move |action| match action.as_str() {
        "minimize" => {
            if let Some(window) = action_weak.upgrade() {
                window.window().set_minimized(true);
            }
        }
        "maximize" => {
            if let Some(window) = action_weak.upgrade() {
                window
                    .window()
                    .set_maximized(!window.window().is_maximized());
            }
        }
        "close" => {
            if let Some(window) = action_weak.upgrade() {
                // false: hidden to the tray, or the close prompt is up and the window must stay
                if button_closer() {
                    let _ = window.window().hide();
                    let _ = slint::quit_event_loop();
                }
            }
        }
        // The prompt's answers; Cancel closes the prompt in Slint and needs nothing here.
        "close-stop" => on_close_answer("stop"),
        "close-keep" => on_close_answer("keep"),
        _ => {}
    });
    // A second copy asking this one to come to the front (its link is not acted on yet).
    let leaving = bridge.restarting();
    let _start: Instant = started;

    // No polling: window state comes from winit events, commands from a thread parked on the channel.
    let event_weak = weak.clone();
    let last_state = std::rc::Rc::new(std::cell::Cell::new(None::<(f64, f64, bool, bool)>));
    // The wallpaper decodes on the first report that carries the window's real physical size, then
    // again (debounced) whenever the physical size changes. `wallpaper_target` is the size last asked
    // for; `wallpaper_timer` holds the pending debounced request.
    let wallpaper_target = std::rc::Rc::new(std::cell::Cell::new(None::<(u32, u32)>));
    let wallpaper_timer = std::rc::Rc::new(slint::Timer::default());
    let wallpaper_generation = Arc::new(AtomicU64::new(0));
    // Tour wallpapers decode on the same generation counter as the window's own wallpaper.
    let tour_generation = wallpaper_generation.clone();
    // The bundled wallpaper a decode falls back to: the default, or the tour's per-state wallpaper.
    let wallpaper_bundle = Arc::new(std::sync::Mutex::new(DEFAULT_WALLPAPER));
    let tour_bundle = wallpaper_bundle.clone();
    let report_bundle = wallpaper_bundle.clone();
    // The wallpaper file on screen: rotation and Settings picks replace it while the window runs.
    let wallpaper_config = Arc::new(std::sync::Mutex::new(custom_wallpaper.clone()));
    // The backend emits wallpaper_changed whenever the active wallpaper changes: a daily or hourly rotation, or a
    // pick in Settings (vx-home apply_config_patch). The window then decodes the new wallpaper, and its logo tint
    // follows through start_wallpaper. The tour keeps its own per-state wallpapers, so it does not subscribe.
    let _rotation = (!tour_enabled).then(|| {
        let (backend, weak) = (bridge.clone(), ui.as_weak());
        let (config, generation) = (wallpaper_config.clone(), wallpaper_generation.clone());
        bridge.on("wallpaper_changed", move |_| {
            let (weak, config, generation) = (weak.clone(), config.clone(), generation.clone());
            backend.spawn("current_wallpaper", Vec::new(), move |result| {
                // Only the path crosses threads; the window's own state is touched on the UI thread.
                let Some(path) = result
                    .ok()
                    .and_then(|v| v["path"].as_str().map(std::path::PathBuf::from))
                else {
                    return;
                };
                vx_ui_core::upgrade_in_event_loop(weak, move |ui| {
                    {
                        let mut current = config.lock().unwrap_or_else(|e| e.into_inner());
                        if current.as_ref() == Some(&path) {
                            return;
                        }
                        *current = Some(path.clone());
                    }
                    let size = ui.window().size();
                    let target = decode_target(size.width, size.height);
                    let next = generation.fetch_add(1, Ordering::SeqCst) + 1;
                    start_wallpaper(
                        ui.as_weak(),
                        Some(path),
                        DEFAULT_WALLPAPER,
                        target,
                        next,
                        generation.clone(),
                    );
                });
            });
        })
    });
    // Settings reports the saved blur radius on load and on every change (see `blur`).
    let _blur = (!tour_enabled).then(|| {
        bridge.on(
            blur::EVENT,
            blur::listener(
                ui.as_weak(),
                wallpaper_config.clone(),
                wallpaper_generation.clone(),
            ),
        )
    });
    header_feed::attach(&bridge, ui.as_weak());
    vx_ui_world::attach(&ui);
    let winit_setup = std::rc::Rc::new(std::cell::Cell::new(false));
    // The outer position last saved, in logical pixels: a move is reported only when it changes.
    let last_pos = std::rc::Rc::new(std::cell::Cell::new(None::<(f64, f64)>));
    // The saved spot, restored once the window exists (the monitors are checked then).
    let saved_position = placement.position;
    // Tour shots keep the exact requested size (mockups are 1920x1080 at scale 1): no monitor cap.
    let fixed = std::env::var("VORTEXMC_UI_TOUR_WALLPAPER")
        .ok()
        .filter(|id| wallpaper::bundled(id).is_some());
    let tour_fixed = tour_enabled;
    // A fixed tour decodes its own scenery. A second, asynchronous startup decode
    // could otherwise replace it partway through a long review.
    let review_wallpaper = tour_enabled && fixed.is_some();
    // The window is covered, or the player is in another one (usually the game): nothing drifts by itself then, so an
    // open launcher costs no CPU.
    let away = std::rc::Rc::new(std::cell::Cell::new(false));
    let aside = away.clone();
    let report = std::rc::Rc::new(move || {
        let Some(window) = event_weak.upgrade() else {
            return;
        };
        let native = window.window();
        // Tour state 07 shows the maximized caption (restore glyph) without resizing the fixed tour window.
        let maximized =
            native.is_maximized() || window.get_screenshot_state() == "07-home-maximized";
        let minimized = native.is_minimized();
        window.set_window_maximized(maximized);
        window
            .global::<World>()
            .set_awake(!minimized && !aside.get());
        // winit's own factor is the monitor's; Slint's factor is ours once the design canvas is applied.
        let Some(os_scale) = native.with_winit_window(|w| w.scale_factor()) else {
            return;
        };
        let size = native.size();
        if size.width == 0 || size.height == 0 {
            return;
        }
        // The software renderer uses nearest-neighbour scaling, so keep decoded pixels at the canvas size.
        let canvas = decode_target(size.width, size.height);
        match wallpaper_target.get() {
            _ if review_wallpaper => {}
            None => {
                // First decode: no debounce, the window needs its wallpaper right away.
                wallpaper_target.set(Some(canvas));
                let generation = wallpaper_generation.fetch_add(1, Ordering::SeqCst) + 1;
                let bundled = *report_bundle.lock().unwrap_or_else(|e| e.into_inner());
                start_wallpaper(
                    event_weak.clone(),
                    current_wallpaper_path(&wallpaper_config),
                    bundled,
                    canvas,
                    generation,
                    wallpaper_generation.clone(),
                );
            }
            Some(decoded) if decoded == canvas => {
                wallpaper_timer.stop();
            }
            Some(_) => {
                // Once the size settles, decode to the exact physical canvas dimensions.
                // The size is read again when the timer fires, so the request covers the settled window.
                let weak = event_weak.clone();
                let config = wallpaper_config.clone();
                let requested = wallpaper_target.clone();
                let generation_counter = wallpaper_generation.clone();
                let bundle = report_bundle.clone();
                wallpaper_timer.start(
                    slint::TimerMode::SingleShot,
                    std::time::Duration::from_millis(180),
                    move || {
                        let Some(window) = weak.upgrade() else {
                            return;
                        };
                        let now = window.window().size();
                        if now.width == 0 || now.height == 0 {
                            return;
                        }
                        let canvas = decode_target(now.width, now.height);
                        let decoded = requested.get();
                        if decoded == Some(canvas) {
                            return;
                        }
                        requested.set(Some(canvas));
                        let generation = generation_counter.fetch_add(1, Ordering::SeqCst) + 1;
                        let bundled = *bundle.lock().unwrap_or_else(|e| e.into_inner());
                        start_wallpaper(
                            weak.clone(),
                            current_wallpaper_path(&config),
                            bundled,
                            canvas,
                            generation,
                            generation_counter.clone(),
                        );
                    },
                );
            }
        }
        apply_design_scale(native, size);
        // Grab strip: 6 OS pixels whatever the design scale is (logical px = OS px / fit).
        window.set_resize_border(RESIZE_GRAB_OS * os_scale as f32 / design_fit(size));
        if !winit_setup.get() {
            // Once the winit window exists: minimum size and the start-up size cap, both in OS pixels.
            let done = native.with_winit_window(|w| {
                w.set_min_inner_size(Some(winit::dpi::LogicalSize::new(
                    MIN_OS_SIZE.0,
                    MIN_OS_SIZE.1,
                )));
                if let (Some(saved), false) = (saved_position, tour_fixed) {
                    position::restore(w, saved);
                }
                if let Some(monitor) = w.current_monitor().filter(|_| !tour_fixed) {
                    let cap = monitor.size();
                    let max_w = (cap.width as f64 * MAX_MONITOR_SHARE) as u32;
                    let max_h = (cap.height as f64 * MAX_MONITOR_SHARE) as u32;
                    let now = w.inner_size();
                    if !w.is_maximized() && (now.width > max_w || now.height > max_h) {
                        let _ = w.request_inner_size(winit::dpi::PhysicalSize::new(
                            now.width.min(max_w),
                            now.height.min(max_h),
                        ));
                    }
                }
            });
            if done.is_some() && !tour_fixed {
                vx_ui_frame::keep_in_work_area(native, MAX_MONITOR_SHARE);
            }
            winit_setup.set(done.is_some());
            if done.is_some() && maximize_after_setup {
                native.with_winit_window(|w| w.set_maximized(true));
                // The resize this causes reports the maximized window.
                return;
            }
        }
        // Placement is reported in OS units, the same units the window is asked for.
        let current = (
            size.width as f64 / os_scale,
            size.height as f64 / os_scale,
            maximized,
            minimized,
        );
        if last_state.get() != Some(current) {
            last_state.set(Some(current));
            (on_event)(vx_ui_core::host::WindowEvent::Resized {
                width: current.0,
                height: current.1,
                maximized,
                minimized,
            });
        }
        // Minimized windows are parked off screen by the OS, so their position is not saved.
        if !minimized {
            let at = native
                .with_winit_window(position::logical_position)
                .flatten();
            if at.is_some() && last_pos.get() != at {
                last_pos.set(at);
                if let Some((x, y)) = at {
                    (on_event)(vx_ui_core::host::WindowEvent::Moved { x, y });
                }
            }
        }
    });
    {
        use slint::winit_030::{winit::event::WindowEvent as WinitEvent, EventResult};
        let report = report.clone();
        ui.window().on_winit_window_event(move |_, event| {
            match event {
                WinitEvent::Focused(focused) => away.set(!focused),
                WinitEvent::Occluded(true) => away.set(true),
                _ => {}
            }
            if matches!(
                event,
                WinitEvent::Resized(_)
                    | WinitEvent::Moved(_)
                    | WinitEvent::ScaleFactorChanged { .. }
                    | WinitEvent::Occluded(_)
                    | WinitEvent::Focused(_)
            ) {
                // Read the state after Slint has applied the event.
                let report = report.clone();
                slint::Timer::single_shot(std::time::Duration::ZERO, move || report());
            }
            EventResult::Propagate
        });
    }
    // The first report, once the window is up.
    slint::Timer::single_shot(std::time::Duration::ZERO, move || report());
    // A few seconds after start, the Minecraft version list is read once in the background, so the New instance
    // dialog opens with it ready (the answer is cached). Only when "get version lists early" is on and lite mode
    // is off. The screenshot tour does not fetch anything.
    let _warm_versions = (!tour_enabled).then(|| {
        let backend = bridge.clone();
        let warm = slint::Timer::default();
        warm.start(
            slint::TimerMode::SingleShot,
            std::time::Duration::from_secs(4),
            move || {
                let inner = backend.clone();
                backend.spawn("get_config", Vec::new(), move |result| {
                    let Ok(config) = result else { return };
                    let early = config["launcher"]["prefetch"].as_bool().unwrap_or(false);
                    let lite = config["ui"]["lite"].as_bool().unwrap_or(false);
                    if early && !lite {
                        // The same call the New instance dialog makes: refresh is off, so the cache is used.
                        inner.spawn("list_versions", vec![serde_json::json!(false)], |_| {});
                    }
                });
            },
        );
        warm
    });
    let command_weak = weak.clone();
    std::thread::Builder::new()
        .name("vx-window-cmd".into())
        .spawn(move || {
            while let Ok(command) = commands.recv() {
                let closer = command_closer.clone();
                let delivered = command_weak.upgrade_in_event_loop(move |window| match command {
                    WindowCmd::Minimize => window.window().set_minimized(true),
                    WindowCmd::Maximize => window.window().set_maximized(true),
                    WindowCmd::Restore => window.window().set_maximized(false),
                    WindowCmd::Show => single_instance::bring_to_front(window),
                    WindowCmd::Close => {
                        if closer() {
                            let _ = window.window().hide();
                            let _ = slint::quit_event_loop();
                        }
                    }
                    WindowCmd::AskClose(ask) => close::show(&window, ask),
                    WindowCmd::Hide => {
                        let _ = window.window().hide();
                    }
                    WindowCmd::Destroy => {
                        let _ = window.window().hide();
                        let _ = slint::quit_event_loop();
                    }
                    // OS units, not design-canvas units: the design scale must not change the size asked for.
                    WindowCmd::Resize(w, h) => {
                        let _ = window.window().with_winit_window(|win| {
                            let _ = win.request_inner_size(winit::dpi::LogicalSize::new(
                                w as f64, h as f64,
                            ));
                        });
                    }
                    WindowCmd::Title(title) => {
                        window.global::<Chrome>().set_window_title(title.into())
                    }
                    WindowCmd::Progress(state, fraction) => {
                        taskbar_progress::show(&window, &state, fraction)
                    }
                });
                if delivered.is_err() {
                    break;
                }
            }
        })
        .map_err(|e| e.to_string())?;
    frame_times::start_from_env();
    // CI can request a comma-separated route tour. The window is sized by VORTEXMC_UI_TOUR_SIZE (default: the
    // 1920x1080 design canvas). Entries: `route`, `route@state`, `settings/<section>`, `instance/<tab>`,
    // `instance=<id>/<tab>` (opens that instance through `Nav.open-instance`; tab defaults to overview), or a
    // header panel (`downloads`, `notifications`, `account`, `refresh`) opened over the current route.
    // Panel names are case-insensitive. Sections are in `settings_section`.
    let tour_timer = slint::Timer::default();
    let tour_wallpaper_shown = std::cell::Cell::new("");
    if let (Ok(routes), Ok(dir)) = (
        std::env::var("VORTEXMC_UI_TOUR"),
        std::env::var("VORTEXMC_UI_TOUR_DIR"),
    ) {
        std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
        let routes: Vec<String> = routes
            .split(',')
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(str::to_owned)
            .collect();
        let tour_ms = std::env::var("VORTEXMC_UI_TOUR_MS")
            .ok()
            .and_then(|v| v.parse::<u64>().ok())
            .filter(|ms| *ms > 0)
            .unwrap_or(1800);
        let tour_weak = ui.as_weak();
        let mut fixed_accent = None;
        let step = std::cell::Cell::new(0usize);
        // A header panel's data loads after it opens, so its snapshot waits for the next tick (after ~tour_ms,
        // well past the load) and is always taken before the next route change.
        let mut pending: Option<String> = None;
        let mut pending_since = Instant::now();
        // The theme the last shot showed (None: the default), and the accent to restore after a theme.
        let mut theme_applied = false;
        // Captured before any state runs: mockup 38 changes the accent, so a lazy capture would read aurora.
        let default_accent: slint::Color = ui.global::<Tokens>().get_accent();
        tour_timer.start(
            slint::TimerMode::Repeated,
            std::time::Duration::from_millis(tour_ms),
            move || {
                let Some(window) = tour_weak.upgrade() else {
                    return;
                };
                if let Some(shot) = pending.take() {
                    if fixed.is_some()
                        && tour_review::waiting(&window, &shot)
                        && pending_since.elapsed().as_secs() < 90
                    {
                        pending = Some(shot);
                        return;
                    }
                    let state = shot.split_once('@').map_or("", |(_, state)| state);
                    if let (Some(id), Some(color)) = (fixed.as_deref(), fixed_accent) {
                        tour_review::match_wallpaper(&window, id, color);
                    } else if state == "38-settings-wallpapers" {
                        tour_settings::apply_wallpapers_state(&window, state);
                        theme_applied = true;
                    }
                    save_tour_shot(&window, &dir, &shot);
                }
                let index = step.get();
                if index >= routes.len() {
                    let _ = slint::quit_event_loop();
                    return;
                }
                step.set(index + 1);
                let name = &routes[index];
                let (entry, variant) = name.split_once('+').unwrap_or((name.as_str(), ""));
                let (target, state) = entry.split_once('@').unwrap_or((entry, ""));
                tour_review::clear(&window);
                // Each shot starts clean: any header panel closes before the next state.
                window.global::<Nav>().set_active_panel("".into());
                // Themes (02, 03) apply their wallpaper and accent; the state after them restores the default.
                let theme_state = matches!(state, "02-home-lakeside" | "03-home-aurora");
                if fixed.is_none() && (theme_state || theme_applied) {
                    set_tour_theme(&window, state, default_accent);
                    theme_applied = theme_state;
                }
                // The state goes first so the page reload that Nav.go triggers can pick its fixture.
                window.set_screenshot_state(state.to_owned().into());
                window.set_window_maximized(state == "07-home-maximized");
                // Every mockup shows the unread dot on the bell (mockup 06 opens the notifications it clears).
                window.global::<Chrome>().set_has_unread(true);
                // Each mockup state shows its own wallpaper. It is decoded here, before the snapshot below,
                // and only when it changes; a decode still running for an older state is dropped.
                // Routes that are not mockup states (live pages) keep the configured wallpaper.
                let mockup_state = state
                    .split('-')
                    .next()
                    .and_then(|n| n.parse::<u32>().ok())
                    .is_some();
                let wallpaper = match &fixed {
                    Some(id) => wallpaper::known(id),
                    _ => tour_wallpaper(state),
                };
                if (mockup_state || fixed.is_some()) && tour_wallpaper_shown.get() != wallpaper {
                    tour_wallpaper_shown.set(wallpaper);
                    *tour_bundle.lock().unwrap_or_else(|e| e.into_inner()) = wallpaper;
                    tour_generation.fetch_add(1, Ordering::SeqCst);
                    let size = window.window().size();
                    let target = decode_target(size.width, size.height);
                    let bytes = wallpaper::bundled(wallpaper).unwrap_or_default();
                    if let Some(scenery) = wallpaper::paint(wallpaper, bytes, target) {
                        if fixed.is_some() {
                            fixed_accent = Some(vx_ui_world::color(scenery.palette.accent));
                        }
                        wallpaper::show(&window, scenery);
                    }
                }
                let nav = window.global::<Nav>();
                let lower = target.to_ascii_lowercase();
                let is_panel = matches!(
                    lower
                        .split_once('/')
                        .map_or(lower.as_str(), |(route, _)| route),
                    "downloads" | "notifications" | "account" | "refresh"
                );
                if let Some(spec) = lower.strip_prefix("instance=") {
                    // `instance=<id>/<tab>`: opens the instance through the Nav global, the same call the
                    // instance list makes. The id keeps its case (the offset is the ASCII prefix length).
                    let spec = &target[target.len() - spec.len()..];
                    let (id, tab) = spec.split_once('/').unwrap_or((spec, "overview"));
                    nav.invoke_open_instance(id.into(), tab.to_ascii_lowercase().into());
                } else if is_panel {
                    // A header panel: the route stays as it is.
                    nav.invoke_open_panel(lower.split('/').next().unwrap_or("").into());
                } else {
                    // Nav.go, not set_route, so the page hooks and header panels run as they do on a click.
                    let (route, part) = lower.split_once('/').unwrap_or((lower.as_str(), ""));
                    nav.invoke_go(route.into());
                    match route {
                        "settings" if !part.is_empty() => window
                            .global::<SettingsState>()
                            .set_section(settings_section(part).into()),
                        "instance" if !part.is_empty() => nav.set_instance_tab(part.into()),
                        "close" => close::tour(&window, part),
                        // Discover has no route hook for live data: a live search reloads its results.
                        "discover" if state.is_empty() => {
                            let discover = window.global::<DiscoverState>();
                            discover.invoke_search_request(discover.get_search_text());
                        }
                        _ => {}
                    }
                }
                if !variant.is_empty() {
                    tour_review::apply(&window, variant);
                }
                // Pages that load an account (or find none) reset the header chip; the tour account stays signed in.
                let chrome = window.global::<Chrome>();
                chrome.set_signed_in(true);
                chrome.set_account_name("Pablo".into());
                if let (Some(id), Some(color)) = (fixed.as_deref(), fixed_accent) {
                    tour_review::match_wallpaper(&window, id, color);
                }
                // Panels and live entries (no state) load their data after the route change, so their snapshot
                // waits for the next tick; it is still taken before the next route change.
                // Mockup 38 also waits: its Settings list loads after the route change.
                if let Some(offsets) = &motion_offsets {
                    schedule(tour_weak.clone(), &dir, &shot_name(name), offsets);
                } else if is_panel
                    || (fixed.is_some() && (index == 0 || tour_review::waiting(&window, name)))
                    || state.is_empty()
                    || state == "38-settings-wallpapers"
                    || !variant.is_empty()
                {
                    pending_since = Instant::now();
                    pending = Some(name.clone());
                } else {
                    save_tour_shot(&window, &dir, name);
                }
            },
        );
    }
    let _attached = attach(&ui);
    on_ready();
    if let Some(listener) = single {
        single_instance::serve(listener, leaving.clone(), weak.clone());
    }
    // Not `ui.run()`: that returns as soon as the window is hidden, which would end the launcher when it goes to the
    // tray. The loop ends only through `quit_event_loop` (close for real, or Quit from the tray).
    ui.show().map_err(|e| e.to_string())?;
    slint::run_event_loop_until_quit().map_err(|e| e.to_string())?;
    let _ = ui.hide();
    // The window is gone and shutdown may take a while (games, servers). A second launch now gets "leaving" and
    // waits for the port, instead of being told "ok" while nothing opens.
    leaving.store(true, std::sync::atomic::Ordering::SeqCst);
    on_exit();
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::shot_name;

    #[test]
    fn mockup_states_are_named_after_the_mockup() {
        assert_eq!(
            shot_name("Settings@37-settings-appearance"),
            "37-settings-appearance"
        );
        assert_eq!(shot_name("Downloads@05-downloads"), "05-downloads");
    }

    #[test]
    fn other_states_keep_their_route() {
        assert_eq!(shot_name("Home@dropdown-open"), "home-dropdown-open");
        assert_eq!(shot_name("Home"), "home");
    }

    #[test]
    fn instance_and_settings_entries_get_flat_names() {
        assert_eq!(
            shot_name("instance=horizon-7f3a21/overview"),
            "instance-horizon-7f3a21-overview"
        );
        assert_eq!(shot_name("settings/tab-order"), "settings-tab-order");
    }

    #[test]
    fn settings_ids_map_to_section_labels() {
        assert_eq!(
            super::settings_section("tab-order"),
            "Tab order & visibility"
        );
        assert_eq!(super::settings_section("Unknown Label"), "Unknown Label");
    }

    #[test]
    fn tour_size_defaults_to_the_design_canvas() {
        assert_eq!(super::tour_size(), (1920, 1080));
    }
}
