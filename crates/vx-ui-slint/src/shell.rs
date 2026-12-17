use slint::{CloseRequestResponse, ComponentHandle, LogicalSize};
use std::sync::Arc;
use std::time::Instant;
use vx_ui_core::host::{NativeHost, WindowCmd};

pub fn run(host: NativeHost) -> Result<(), String> {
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
        on_event: _,
        on_ready,
        on_exit,
        ..
    } = host;
    let ui = AppWindow::new().map_err(|e| e.to_string())?;
    ui.set_route("Home".into());
    ui.window().set_size(LogicalSize::new(
        placement.width as f32,
        placement.height as f32,
    ));
    if placement.maximized {
        ui.window().set_maximized(true);
    }
    let closer = on_close_request;
    ui.window().on_close_requested(move || {
        if closer() {
            CloseRequestResponse::HideWindow
        } else {
            CloseRequestResponse::KeepWindow
        }
    });

    let _bridge = bridge;
    let _start: Instant = started;

    let weak = ui.as_weak();
    let timer = slint::Timer::default();
    timer.start(
        slint::TimerMode::Repeated,
        std::time::Duration::from_millis(40),
        move || {
            while let Ok(command) = commands.try_recv() {
                if let Some(window) = weak.upgrade() {
                    match command {
                        WindowCmd::Minimize => window.window().set_minimized(true),
                        WindowCmd::Maximize => window.window().set_maximized(true),
                        WindowCmd::Restore => window.window().set_maximized(false),
                        WindowCmd::Show => window.window().show().ok(),
                        WindowCmd::Hide => window.window().hide().ok(),
                        WindowCmd::Close | WindowCmd::Destroy => window.window().hide().ok(),
                        WindowCmd::Resize(w, h) => window
                            .window()
                            .set_size(LogicalSize::new(w as f32, h as f32)),
                        WindowCmd::Title(title) => window.set_title(title.into()),
                        WindowCmd::Progress(_, _) => (),
                    }
                }
            }
        },
    );
    on_ready();
    ui.run().map_err(|e| e.to_string())?;
    on_exit();
    Ok(())
}
