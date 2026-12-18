use slint::winit_030::WinitWindowAccessor;
use slint::{
    CloseRequestResponse, ComponentHandle, Image, LogicalSize, Rgba8Pixel, SharedPixelBuffer,
};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;
use std::time::Instant;
use vx_ui_core::host::{NativeHost, WindowCmd};
use vx_ui_slint::{AppWindow, Chrome, Nav, SettingsState, Tokens};

/// The PNG name for a tour entry, shared with scripts/local-shots.sh: a mockup state
/// (`Settings@37-settings-appearance`) is named by the state (`37-settings-appearance`); any other
/// state keeps its route (`Home@dropdown-open` -> `home-dropdown-open`).
pub(crate) fn shot_name(name: &str) -> String {
    let lower = name.to_ascii_lowercase();
    let clean = |s: &str| s.replace(['/', ':', '='], "-");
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

/// Tour only: the wallpaper a mockup state shows. Home 02 and 03 use their own wallpapers; the
/// Horizon, Instance and Settings mockups (25-54) use the lakeside cottage. Other states keep the default.
fn tour_wallpaper(state: &str) -> &'static [u8] {
    match state {
        "02-home-cherry-dusk" => include_bytes!("../../vx-home/assets/wallpapers/cherry-dusk.webp"),
        "03-home-aurora" => include_bytes!("../../vx-home/assets/wallpapers/aurora.webp"),
        other => {
            // Mockup states are named `NN-...`; 25 to 54 are Horizon, Instance and Settings.
            let number: u32 = other
                .split('-')
                .next()
                .and_then(|n| n.parse().ok())
                .unwrap_or(0);
            if (25..=54).contains(&number) {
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
            let custom = custom_wallpaper.map(|path| {
                Some((
                    vx_ui_skin::wallpaper::load_blurred(&path, target, 0)?,
                    vx_ui_skin::wallpaper::load_blurred(&path, target, BLUR_RADIUS)?,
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
                let match_accent = ui.global::<SettingsState>().get_match_accent();
                if match_accent {
                    let (r, g, b) = accent;
                    ui.global::<Tokens>()
                        .set_accent(slint::Color::from_rgb_u8(r, g, b));
                }
            });
        })
        .ok();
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

/// Sets Slint's scale factor so the 1920x1080 logical canvas fits the physical window (monitor DPI included).
/// Only dispatches when the factor really changes; the Resized event refreshes the root's logical size,
/// since a scale-factor change alone does not move the window item.
fn apply_design_scale(window: &slint::Window, size: slint::PhysicalSize) {
    let fit = (size.width as f64 / DESIGN_WIDTH).min(size.height as f64 / DESIGN_HEIGHT);
    let wanted = fit as f32;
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
        ui: config,
        started,
        commands,
        on_close_request,
        on_event,
        on_ready,
        on_exit,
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
    // The wallpaper is decoded once the window exists, at its physical size (see `report` below).
    let custom_wallpaper = config
        .get("wallpaper")
        .and_then(serde_json::Value::as_str)
        .map(std::path::PathBuf::from);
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
                let _ = button_closer();
                let _ = window.window().hide();
            }
        }
        _ => {}
    });
    let _bridge = bridge;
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
    let wallpaper_config = custom_wallpaper.clone();
    let report = std::rc::Rc::new(move || {
        let Some(window) = event_weak.upgrade() else {
            return;
        };
        let native = window.window();
        let maximized = native.is_maximized();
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
                    wallpaper_config.clone(),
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
                            config.clone(),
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
        let scale = os_scale;
        let current = (
            size.width as f64 / scale,
            size.height as f64 / scale,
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
    });
    {
        use slint::winit_030::{winit::event::WindowEvent as WinitEvent, EventResult};
        let report = report.clone();
        ui.window().on_winit_window_event(move |_, event| {
            if matches!(
                event,
                WinitEvent::Resized(_)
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
                        let _ = closer();
                        let _ = window.window().hide();
                    }
                    WindowCmd::Hide | WindowCmd::Destroy => {
                        let _ = window.window().hide();
                    }
                    WindowCmd::Resize(w, h) => window
                        .window()
                        .set_size(LogicalSize::new(w as f32, h as f32)),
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
        tour_timer.start(
            slint::TimerMode::Repeated,
            std::time::Duration::from_millis(tour_ms),
            move || {
                let index = step.get();
                if index >= routes.len() {
                    if let Some(window) = tour_weak.upgrade() {
                        let _ = window.window().hide();
                    }
                    return;
                }
                step.set(index + 1);
                let Some(window) = tour_weak.upgrade() else {
                    return;
                };
                let name = &routes[index];
                let (target, state) = name.split_once('@').unwrap_or((name.as_str(), ""));
                // The state goes first so the page reload that Nav.go triggers can pick its fixture.
                window.set_screenshot_state(state.to_owned().into());
                // Each mockup state shows its own wallpaper. It is decoded here, before the snapshot below,
                // and only when it changes; a decode still running for an older state is dropped.
                let wallpaper = tour_wallpaper(state);
                if tour_wallpaper_ptr.get() != wallpaper.as_ptr() as usize {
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
                        window.set_wallpaper(to_image(sharp));
                        window.set_blurred_wallpaper(to_image(blurred));
                        window.set_wallpaper_ready(true);
                    }
                }
                let nav = window.global::<Nav>();
                let lower = target.to_ascii_lowercase();
                if let Some(spec) = lower.strip_prefix("instance=") {
                    // `instance=<id>/<tab>`: opens the instance through the Nav global, the same call the
                    // instance list makes. The id keeps its case (the offset is the ASCII prefix length).
                    let spec = &target[target.len() - spec.len()..];
                    let (id, tab) = spec.split_once('/').unwrap_or((spec, "overview"));
                    nav.invoke_open_instance(id.into(), tab.to_ascii_lowercase().into());
                } else {
                    let target = lower;
                    let (route, part) = target.split_once('/').unwrap_or((target.as_str(), ""));
                    if matches!(route, "downloads" | "notifications" | "account" | "refresh") {
                        // A header panel: the route stays as it is.
                        nav.invoke_open_panel(route.into());
                    } else {
                        nav.set_active_panel("".into());
                        // Nav.go, not set_route, so the page hooks run as they do on a click.
                        nav.invoke_go(route.into());
                        match route {
                            "settings" if !part.is_empty() => window
                                .global::<SettingsState>()
                                .set_section(settings_section(part).into()),
                            "instance" if !part.is_empty() => nav.set_instance_tab(part.into()),
                            _ => {}
                        }
                    }
                }
                // Pages that load an account (or find none) reset the header chip; the tour account stays signed in.
                let chrome = window.global::<Chrome>();
                chrome.set_signed_in(true);
                chrome.set_account_name("Pablo".into());
                if let Ok(pixels) = window.window().take_snapshot() {
                    if let Ok(file) = std::fs::File::create(
                        std::path::Path::new(&dir).join(format!("{}.png", shot_name(name))),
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
            },
        );
    }
    let _attached = attach(&ui);
    on_ready();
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
        assert_eq!(
            shot_name("instance=horizon-7f3a21/overview"),
            "instance-horizon-7f3a21-overview"
        );
    }
}
