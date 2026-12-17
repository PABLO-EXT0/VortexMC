use slint::{
    CloseRequestResponse, ComponentHandle, Image, LogicalSize, Rgba8Pixel, SharedPixelBuffer,
};
use std::time::Instant;
use vx_ui_core::host::{NativeHost, WindowCmd};
use vx_ui_slint::{AppWindow, Chrome, Tokens};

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
    let (initial_width, initial_height) = if tour_enabled {
        (1920, 1080)
    } else {
        (placement.width, placement.height)
    };
    ui.window().set_size(LogicalSize::new(
        initial_width as f32,
        initial_height as f32,
    ));
    let (wallpaper_tx, wallpaper_rx) = std::sync::mpsc::channel();
    let custom_wallpaper = config
        .get("wallpaper")
        .and_then(serde_json::Value::as_str)
        .map(std::path::PathBuf::from);
    std::thread::Builder::new()
        .name("vx-wallpaper".into())
        .spawn(move || {
            let bundled = || {
                let bytes = include_bytes!("../../vx-ui-slint/assets/wallpaper.png");
                (
                    vx_ui_skin::wallpaper::load_blurred_bytes("bundled-windmill", bytes, 0),
                    vx_ui_skin::wallpaper::load_blurred_bytes("bundled-windmill", bytes, 18),
                )
            };
            let custom = custom_wallpaper.map(|path| {
                (
                    vx_ui_skin::wallpaper::load_blurred(&path, 0),
                    vx_ui_skin::wallpaper::load_blurred(&path, 18),
                )
            });
            let (sharp, blurred) = custom
                .filter(|(sharp, blurred)| sharp.is_some() && blurred.is_some())
                .unwrap_or_else(bundled);
            let accent = sharp.as_ref().map(vx_ui_skin::wallpaper::accent);
            let _ = wallpaper_tx.send((sharp, blurred, accent));
        })
        .map_err(|e| e.to_string())?;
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
    let drag_weak = weak.clone();
    ui.on_drag_window(move || {
        use slint::winit_030::WinitWindowAccessor;
        if let Some(window) = drag_weak.upgrade() {
            let _ = window
                .window()
                .with_winit_window(|native| native.drag_window());
        }
    });
    let _bridge = bridge;
    let _start: Instant = started;

    let event_sink = on_event;
    let timer = slint::Timer::default();
    let event_weak = weak.clone();
    let last_size = std::cell::Cell::new((0.0f64, 0.0f64));
    timer.start(
        slint::TimerMode::Repeated,
        std::time::Duration::from_millis(40),
        move || {
            if let Some(window) = event_weak.upgrade() {
                window.set_window_maximized(window.window().is_maximized());
                let size = window.window().size();
                let scale = window.window().scale_factor() as f64;
                let current = (size.width as f64 / scale, size.height as f64 / scale);
                if current != last_size.get() {
                    last_size.set(current);
                    (event_sink)(vx_ui_core::host::WindowEvent::Resized {
                        width: current.0,
                        height: current.1,
                        maximized: window.window().is_maximized(),
                        minimized: window.window().is_minimized(),
                    });
                }
            }
            if let Ok((Some(sharp), Some(blurred), accent)) = wallpaper_rx.try_recv() {
                let to_image = |pixels: vx_ui_skin::wallpaper::Pixels| {
                    let buffer = SharedPixelBuffer::<Rgba8Pixel>::clone_from_slice(
                        &pixels.rgba,
                        pixels.width,
                        pixels.height,
                    );
                    Image::from_rgba8(buffer)
                };
                if let Some(ui) = weak.upgrade() {
                    ui.set_wallpaper(to_image(sharp));
                    ui.set_blurred_wallpaper(to_image(blurred));
                    if let Some((r, g, b)) = accent {
                        ui.global::<Tokens>()
                            .set_accent(slint::Color::from_rgb_u8(r, g, b));
                    }
                }
            }
            while let Ok(command) = commands.try_recv() {
                if let Some(window) = weak.upgrade() {
                    match command {
                        WindowCmd::Minimize => window.window().set_minimized(true),
                        WindowCmd::Maximize => window.window().set_maximized(true),
                        WindowCmd::Restore => window.window().set_maximized(false),
                        WindowCmd::Show => {
                            let _ = window.window().show();
                        }
                        WindowCmd::Close => {
                            let _ = command_closer();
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
                    }
                }
            }
        },
    );
    // CI can request a comma-separated route tour. The window is fixed to the 1920x1080 design canvas above.
    let tour_timer = slint::Timer::default();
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
                let (route, state) = name.split_once('@').unwrap_or((name.as_str(), ""));
                window.set_route(route.to_ascii_lowercase().into());
                window.set_screenshot_state(state.to_owned().into());
                if let Ok(pixels) = window.window().take_snapshot() {
                    let safe = name.to_ascii_lowercase().replace(['/', ':', '@'], "-");
                    if let Ok(file) = std::fs::File::create(
                        std::path::Path::new(&dir).join(format!("{:02}-{safe}.png", index + 1)),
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
