use slint::winit_030::{winit, WinitWindowAccessor};
use slint::{
    CloseRequestResponse, ComponentHandle, Image, LogicalSize, Rgba8Pixel, SharedPixelBuffer,
};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Instant;
use vx_ui_core::host::{NativeHost, WindowCmd};
use vx_ui_slint::{
    AppWindow, Chrome, CloseState, DiscoverState, HomeState, LogoTint, Nav, SettingsState, Tokens,
};

mod position;
mod tour_settings;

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

fn to_image(pixels: vx_ui_skin::wallpaper::Pixels) -> Image {
    let buffer = SharedPixelBuffer::<Rgba8Pixel>::clone_from_slice(
        &pixels.rgba,
        pixels.width,
        pixels.height,
    );
    Image::from_rgba8(buffer)
}

/// Blur radius of the glass backdrop, in logical canvas pixels.
const BLUR_RADIUS: u32 = 18;

/// The wallpaper a window starts with (windmill dusk), used when no custom wallpaper is set.
const DEFAULT_WALLPAPER: &[u8] =
    include_bytes!("../../vx-home/assets/wallpapers/windmill-dusk.webp");

/// Tour only: the wallpaper a mockup state shows. Home 02 and 03 use their own wallpapers; the Discover,
/// Instances, Skin, Accounts, Horizon, Instance and Settings mockups (09-54) use the lakeside cottage. Home 01
/// and the header panels (05-06) keep the default windmill.
fn tour_wallpaper(state: &str) -> &'static [u8] {
    match state {
        "02-home-cherry-dusk" => include_bytes!("../../vx-home/assets/wallpapers/cherry-dusk.webp"),
        "03-home-aurora" | "38-settings-wallpapers" => {
            include_bytes!("../../vx-home/assets/wallpapers/aurora.webp")
        }
        other => {
            // Mockup states are named `NN-...`; 09 to 54 are Discover and everything after it.
            let number: u32 = other
                .split('-')
                .next()
                .and_then(|n| n.parse().ok())
                .unwrap_or(0);
            if (9..=54).contains(&number) {
                include_bytes!("../../vx-home/assets/wallpapers/lakeside.webp")
            } else {
                DEFAULT_WALLPAPER
            }
        }
    }
}

/// Decodes the wallpaper on a worker thread for the window's physical `target` size, then hands the
/// sharp and blurred copies to the UI thread. `generation` must still be the latest one when the
/// decode finishes, otherwise a newer decode has superseded it and its result is dropped.
fn start_wallpaper(
    wallpaper_weak: slint::Weak<AppWindow>,
    custom_wallpaper: Option<std::path::PathBuf>,
    bundled_bytes: &'static [u8],
    target: (u32, u32),
    generation: u64,
    latest: Arc<AtomicU64>,
) {
    std::thread::Builder::new()
        .name("vx-wallpaper".into())
        .spawn(move || {
            // One cache entry per bundled image: the key is the image's address (the bytes are static).
            let key = format!("bundled-{:x}", bundled_bytes.as_ptr() as usize);
            let bundled = || {
                let bytes = bundled_bytes;
                Some((
                    vx_ui_skin::wallpaper::load_blurred_bytes(&key, bytes, target, 0)?,
                    vx_ui_skin::wallpaper::load_blurred_bytes(&key, bytes, target, BLUR_RADIUS)?,
                ))
            };
            // Read the file whole: the bundled ids (and any upload) are read the same way as the built-in bytes.
            let custom = custom_wallpaper.map(|path| {
                let bytes = std::fs::read(&path).ok()?;
                let key = format!("file-{}", path.display());
                Some((
                    vx_ui_skin::wallpaper::load_blurred_bytes(&key, &bytes, target, 0)?,
                    vx_ui_skin::wallpaper::load_blurred_bytes(&key, &bytes, target, BLUR_RADIUS)?,
                ))
            });
            let Some((sharp, blurred)) = custom.flatten().or_else(bundled) else {
                return;
            };
            let accent = vx_ui_skin::wallpaper::accent(&sharp);
            // Images are built on the UI thread; only the raw pixels cross over.
            let _ = wallpaper_weak.upgrade_in_event_loop(move |ui| {
                if latest.load(Ordering::SeqCst) != generation {
                    return;
                }
                ui.set_wallpaper(to_image(sharp));
                ui.set_blurred_wallpaper(to_image(blurred));
                ui.set_wallpaper_ready(true);
                // Stored for the settings side, which may load after this or be switched on later.
                let (r, g, b) = accent;
                let color = slint::Color::from_rgb_u8(r, g, b);
                let settings = ui.global::<SettingsState>();
                settings.set_wallpaper_accent(color);
                settings.set_has_wallpaper_accent(true);
                if settings.get_match_accent() {
                    ui.global::<Tokens>().set_accent(color);
                }
                // The header swirl always follows the wallpaper, whatever the match-accent setting says.
                ui.global::<LogoTint>().set_tint(color);
            });
        })
        .ok();
}

/// The wallpaper file a decode starts from (a copy: the lock is not held across the decode).
fn current_wallpaper_path(
    config: &Mutex<Option<std::path::PathBuf>>,
) -> Option<std::path::PathBuf> {
    config.lock().unwrap_or_else(|e| e.into_inner()).clone()
}

/// Bundled themes the screenshot tour applies (mockups 02 and 03): the wallpaper and the accent the app decodes from it.
const TOUR_CHERRY_DUSK: &[u8] = include_bytes!("../../vx-home/assets/wallpapers/cherry-dusk.webp");
const TOUR_AURORA: &[u8] = include_bytes!("../../vx-home/assets/wallpapers/aurora.webp");

/// Screenshot tour only: sets the Home wallpaper (sharp and blurred) and accent for a named theme state. Any other
/// state restores the bundled windmill wallpaper and `default_accent`.
fn set_tour_theme(ui: &AppWindow, state: &str, default_accent: slint::Color) {
    let theme = match state {
        "02-home-cherry-dusk" => Some(("cherry-dusk", TOUR_CHERRY_DUSK)),
        "03-home-aurora" => Some(("aurora", TOUR_AURORA)),
        _ => None,
    };
    let (key, bytes) = theme.unwrap_or(("bundled-windmill", DEFAULT_WALLPAPER));
    let size = ui.window().size();
    let target = vx_ui_skin::wallpaper::capped_target(size.width, size.height);
    let sharp = vx_ui_skin::wallpaper::load_blurred_bytes(key, bytes, target, 0);
    let blurred = vx_ui_skin::wallpaper::load_blurred_bytes(key, bytes, target, BLUR_RADIUS);
    let (Some(sharp), Some(blurred)) = (sharp, blurred) else {
        return;
    };
    // Mockups 02 and 03 show the accent the wallpaper gives in the design: pink and teal.
    let mockup = match key {
        "cherry-dusk" => Some((0xFF, 0xAC, 0xD6)),
        "aurora" => Some((0x79, 0xE5, 0xDC)),
        _ => None,
    };
    let (r, g, b) = mockup.unwrap_or_else(|| vx_ui_skin::wallpaper::accent(&sharp));
    let logo = vx_ui_skin::wallpaper::accent(&sharp);
    let color = if theme.is_some() {
        slint::Color::from_rgb_u8(r, g, b)
    } else {
        default_accent
    };
    ui.set_wallpaper(to_image(sharp));
    ui.set_blurred_wallpaper(to_image(blurred));
    ui.set_wallpaper_ready(true);
    ui.global::<LogoTint>()
        .set_tint(slint::Color::from_rgb_u8(logo.0, logo.1, logo.2));
    let settings = ui.global::<SettingsState>();
    settings.set_wallpaper_accent(slint::Color::from_rgb_u8(r, g, b));
    settings.set_has_wallpaper_accent(true);
    // Match accent is on for the two Home themes only; the default state turns it off again.
    settings.set_match_accent(theme.is_some());
    ui.global::<Tokens>().set_accent(color);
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
        "motion" => "Motion & sound",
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

/// Writes the window's current frame as the tour shot named for tour entry `name` (see `shot_name`).
fn save_tour_shot(window: &AppWindow, dir: &str, name: &str) {
    // Every mockup shows the bell's unread dot. A panel load that lands after the route change (mockup 38's
    // Settings list, the notifications refresh) can clear it, so the dot is set again right before the snapshot.
    window.global::<Chrome>().set_has_unread(true);
    if let Ok(pixels) = window.window().take_snapshot() {
        if let Ok(file) = std::fs::File::create(
            std::path::Path::new(dir).join(format!("{}.png", shot_name(name))),
        ) {
            let mut encoder = png::Encoder::new(file, pixels.width(), pixels.height());
            encoder.set_color(png::ColorType::Rgba);
            encoder.set_depth(png::BitDepth::Eight);
            if let Ok(mut writer) = encoder.write_header() {
                if writer.write_image_data(pixels.as_bytes()).is_ok() {
                    let _ = writer.finish();
                }
            }
        }
    }
}

/// Shows the window and brings it up from the taskbar (a second launch asked for it).
fn bring_to_front(window: AppWindow) {
    let _ = window.window().show();
    let _ = window.window().with_winit_window(|w| {
        w.set_minimized(false);
        w.focus_window();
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
        ..
    } = host;
    let ui = AppWindow::new().map_err(|e| e.to_string())?;
    ui.set_route("home".into());
    ui.set_linux(cfg!(target_os = "linux"));
    let tour_enabled = std::env::var_os("VORTEXMC_UI_TOUR").is_some();
    // Screenshots are taken right after a route change, so they must not catch a page mid-slide.
    ui.set_still(tour_enabled);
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
    // The wallpaper is decoded once the window exists, at its physical size (see `report` below).
    if placement.maximized {
        ui.window().set_maximized(true);
    }
    let button_closer = on_close_request.clone();
    let command_closer = on_close_request.clone();
    let closer = on_close_request;
    ui.window().on_close_requested(move || {
        if closer() {
            CloseRequestResponse::HideWindow
        } else {
            CloseRequestResponse::KeepWindowShown
        }
    });

    let weak = ui.as_weak();
    let action_weak = weak.clone();
    let refresh_bridge = bridge.clone();
    ui.on_window_action(move |action| match action.as_str() {
        "refresh" => {
            let result_weak = action_weak.clone();
            refresh_bridge.spawn("list_instances", Vec::new(), move |result| {
                // A String crosses threads; the SharedString is built on the UI thread.
                let text: String = match result {
                    Ok(_) => "Instances refreshed".to_owned(),
                    Err(error) => error.to_string(),
                };
                vx_ui_core::upgrade_in_event_loop(result_weak, move |window| {
                    window.set_refresh_result(text.into())
                });
            });
        }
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
                    let target = vx_ui_skin::wallpaper::capped_target(size.width, size.height);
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
    let _bridge = bridge;
    let winit_setup = std::rc::Rc::new(std::cell::Cell::new(false));
    // The outer position last saved, in logical pixels: a move is reported only when it changes.
    let last_pos = std::rc::Rc::new(std::cell::Cell::new(None::<(f64, f64)>));
    // The saved spot, restored once the window exists (the monitors are checked then).
    let saved_position = placement.position;
    // Tour shots keep the exact requested size (mockups are 1920x1080 at scale 1): no monitor cap.
    let tour_fixed = tour_enabled;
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
        // winit's own factor is the monitor's; Slint's factor is ours once the design canvas is applied.
        let Some(os_scale) = native.with_winit_window(|w| w.scale_factor()) else {
            return;
        };
        let size = native.size();
        if size.width == 0 || size.height == 0 {
            return;
        }
        let target = vx_ui_skin::wallpaper::capped_target(size.width, size.height);
        if wallpaper_target.get() != Some(target) {
            if wallpaper_target.get().is_none() {
                // First decode: no debounce, the window needs its wallpaper right away.
                wallpaper_target.set(Some(target));
                let generation = wallpaper_generation.fetch_add(1, Ordering::SeqCst) + 1;
                let bundled = *report_bundle.lock().unwrap_or_else(|e| e.into_inner());
                start_wallpaper(
                    event_weak.clone(),
                    current_wallpaper_path(&wallpaper_config),
                    bundled,
                    target,
                    generation,
                    wallpaper_generation.clone(),
                );
            } else {
                // Resizing: restart a single-shot debounce so only the settled size is decoded.
                let weak = event_weak.clone();
                let config = wallpaper_config.clone();
                let requested = wallpaper_target.clone();
                let generation_counter = wallpaper_generation.clone();
                let bundle = report_bundle.clone();
                wallpaper_timer.start(
                    slint::TimerMode::SingleShot,
                    std::time::Duration::from_millis(250),
                    move || {
                        if requested.get() == Some(target) {
                            return;
                        }
                        requested.set(Some(target));
                        let generation = generation_counter.fetch_add(1, Ordering::SeqCst) + 1;
                        let bundled = *bundle.lock().unwrap_or_else(|e| e.into_inner());
                        start_wallpaper(
                            weak.clone(),
                            current_wallpaper_path(&config),
                            bundled,
                            target,
                            generation,
                            generation_counter.clone(),
                        );
                    },
                );
            }
        } else {
            // Back at the size already decoded: a pending debounce for another size is stale.
            wallpaper_timer.stop();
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
            winit_setup.set(done.is_some());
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
            if matches!(
                event,
                WinitEvent::Resized(_)
                    | WinitEvent::Moved(_)
                    | WinitEvent::ScaleFactorChanged { .. }
                    | WinitEvent::Occluded(_)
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
                    WindowCmd::Show => {
                        let _ = window.window().show();
                    }
                    WindowCmd::Close => {
                        if closer() {
                            let _ = window.window().hide();
                        }
                    }
                    WindowCmd::AskClose(ask) => {
                        let state = window.global::<CloseState>();
                        state.set_local(ask.local);
                        state.set_horizon(ask.horizon);
                        state.set_open(true);
                        let _ = window.window().show();
                    }
                    WindowCmd::Hide | WindowCmd::Destroy => {
                        let _ = window.window().hide();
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
                    WindowCmd::Progress(_, _) => (),
                });
                if delivered.is_err() {
                    break;
                }
            }
        })
        .map_err(|e| e.to_string())?;
    // CI can request a comma-separated route tour. The window is sized by VORTEXMC_UI_TOUR_SIZE (default: the
    // 1920x1080 design canvas). Entries: `route`, `route@state`, `settings/<section>`, `instance/<tab>`,
    // `instance=<id>/<tab>` (opens that instance through `Nav.open-instance`; tab defaults to overview), or a
    // header panel (`downloads`, `notifications`, `account`, `refresh`) opened over the current route.
    // Panel names are case-insensitive. Sections are in `settings_section`.
    let tour_timer = slint::Timer::default();
    let tour_wallpaper_ptr = std::cell::Cell::new(0usize);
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
        let step = std::cell::Cell::new(0usize);
        // A header panel's data loads after it opens, so its snapshot waits for the next tick (after ~tour_ms,
        // well past the load) and is always taken before the next route change.
        let mut pending: Option<String> = None;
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
                    let state = shot.split_once('@').map_or("", |(_, state)| state);
                    tour_settings::apply_wallpapers_state(&window, state);
                    // Mockup 38 changes the accent and match-accent: the next state must reset them like a theme.
                    if state == "38-settings-wallpapers" {
                        theme_applied = true;
                    }
                    save_tour_shot(&window, &dir, &shot);
                }
                let index = step.get();
                if index >= routes.len() {
                    let _ = window.window().hide();
                    return;
                }
                step.set(index + 1);
                let name = &routes[index];
                let (target, state) = name.split_once('@').unwrap_or((name.as_str(), ""));
                // Each shot starts clean: the instance picker (04) and any header panel close before the next state.
                window.global::<HomeState>().set_picker_open(false);
                window.global::<Nav>().set_active_panel("".into());
                // Themes (02, 03) apply their wallpaper and accent; the state after them restores the default.
                let theme_state = matches!(state, "02-home-cherry-dusk" | "03-home-aurora");
                if theme_state || theme_applied {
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
                let wallpaper = tour_wallpaper(state);
                if mockup_state && tour_wallpaper_ptr.get() != wallpaper.as_ptr() as usize {
                    tour_wallpaper_ptr.set(wallpaper.as_ptr() as usize);
                    *tour_bundle.lock().unwrap_or_else(|e| e.into_inner()) = wallpaper;
                    tour_generation.fetch_add(1, Ordering::SeqCst);
                    let size = window.window().size();
                    let target = vx_ui_skin::wallpaper::capped_target(size.width, size.height);
                    let key = format!("bundled-{:x}", wallpaper.as_ptr() as usize);
                    let sharp =
                        vx_ui_skin::wallpaper::load_blurred_bytes(&key, wallpaper, target, 0);
                    let blurred = vx_ui_skin::wallpaper::load_blurred_bytes(
                        &key,
                        wallpaper,
                        target,
                        BLUR_RADIUS,
                    );
                    if let (Some(sharp), Some(blurred)) = (sharp, blurred) {
                        let (r, g, b) = vx_ui_skin::wallpaper::accent(&sharp);
                        window.set_wallpaper(to_image(sharp));
                        window.set_blurred_wallpaper(to_image(blurred));
                        window.set_wallpaper_ready(true);
                        window
                            .global::<LogoTint>()
                            .set_tint(slint::Color::from_rgb_u8(r, g, b));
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
                        // Discover has no route hook for live data: a live search reloads its results.
                        "discover" if state.is_empty() => {
                            let discover = window.global::<DiscoverState>();
                            discover.invoke_search_request(discover.get_search_text());
                        }
                        _ => {}
                    }
                }
                // Pages that load an account (or find none) reset the header chip; the tour account stays signed in.
                let chrome = window.global::<Chrome>();
                chrome.set_signed_in(true);
                chrome.set_account_name("Pablo".into());
                // Panels and live entries (no state) load their data after the route change, so their snapshot
                // waits for the next tick; it is still taken before the next route change.
                // Mockup 38 also waits: its Settings list loads after the route change.
                if is_panel || state.is_empty() || state == "38-settings-wallpapers" {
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
        let front = weak.clone();
        vx_ui_core::single::serve(listener, leaving, move |_link| {
            vx_ui_core::upgrade_in_event_loop(front.clone(), bring_to_front);
        });
    }
    ui.run().map_err(|e| e.to_string())?;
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
