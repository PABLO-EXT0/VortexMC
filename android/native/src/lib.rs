slint::include_modules!();
mod library;
mod catalog;
mod routing;
mod state;

use slint::android::android_activity::{MainEvent, PollEvent};
use slint::platform::WindowEvent;
use slint::ComponentHandle;
use std::{cell::RefCell, rc::Rc};

fn fit_canvas(app: &AppWindow) {
    // Match vx-ui-shell's logical canvas, including on extra-wide phones.
    let window = app.window();
    let size = window.size();
    let scale_factor = (size.width as f32 / 1920.).min(size.height as f32 / 1080.);
    if scale_factor > 0. && (window.scale_factor() - scale_factor).abs() > 0.0001 {
        window.dispatch_event(WindowEvent::ScaleFactorChanged { scale_factor });
        window.dispatch_event(WindowEvent::Resized {
            size: size.to_logical(scale_factor),
        });
    }
}

#[no_mangle]
fn android_main(app: slint::android::AndroidApp) {
    let storage = library::Bridge::new(&app);
    let current = Rc::new(RefCell::new(slint::Weak::<AppWindow>::default()));
    let listener = current.clone();
    slint::android::init_with_event_listener(app, move |event| {
        if matches!(
            event,
            PollEvent::Main(
                MainEvent::InitWindow { .. }
                    | MainEvent::WindowResized { .. }
                    | MainEvent::ConfigChanged { .. }
                    | MainEvent::ContentRectChanged { .. }
                    | MainEvent::GainedFocus
            )
        ) {
            if let Some(window) = listener.borrow().upgrade() {
                fit_canvas(&window);
            }
        }
    })
    .expect("initialize Android");
    let window = AppWindow::new().expect("create launcher");
    current.replace(window.as_weak());
    state::setup(&window);
    paint_home(&window);
    library::connect(&window, storage);
    window.run().expect("run launcher");
    library::disconnect();
}

// Reuse the desktop renderer against this package's Android Slint bindings.
extern crate self as vx_ui_core;
extern crate self as vx_ui_slint;
#[path = "../../../crates/vx-ui-world/src/glide.rs"]
mod glide;
#[path = "../../../crates/vx-ui-world/src/islands.rs"]
mod islands;
#[path = "../../../crates/vx-ui-world/src/scenery.rs"]
mod scenery;

pub fn upgrade_in_event_loop<T: slint::ComponentHandle + 'static>(
    weak: slint::Weak<T>,
    f: impl FnOnce(T) + Send + 'static,
) {
    let _ = weak.upgrade_in_event_loop(f);
}
pub fn model<T: Clone + 'static>(rows: Vec<T>) -> slint::ModelRc<T> {
    slint::ModelRc::new(slint::VecModel::from(rows))
}

fn paint_home(window: &AppWindow) {
    islands::attach(window);
    let weak = window.as_weak();
    std::thread::spawn(move || {
        let bytes = include_bytes!("../../../crates/vx-home/assets/wallpapers/windmill-dusk.webp");
        let image = image::load_from_memory(bytes)
            .expect("bundled wallpaper")
            .into_rgba8();
        let pixels = vx_world::Rgba {
            width: image.width(),
            height: image.height(),
            data: image.into_raw(),
        };
        let scene = scenery::paint("windmill-dusk", &pixels, &pixels, (1280, 720));
        upgrade_in_event_loop(weak, move |ui| scenery::show(&ui, scene));
    });
}
