slint::include_modules!();
mod catalog;
mod library;
mod pages;
mod panels;
mod routing;
mod state;

use slint::android::android_activity::{MainEvent, PollEvent};
use slint::platform::WindowEvent;
use slint::ComponentHandle;
use std::{cell::RefCell, rc::Rc};

fn fit_canvas(app: &AppWindow) {
    // Tune the logical canvas for phone readability while keeping full 20:9 Skylands geometry.
    let window = app.window();
    let size = window.size();
    let scale_factor = (size.width as f32 / 1440.).min(size.height as f32 / 810.);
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
    panels::setup(&window);
    pages::setup(&window);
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

pub const WALLPAPER_IDS: [&str; 4] = ["windmill-dusk", "aurora", "lakeside", "tropical-cove"];
static WALLPAPER_IDX: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);

pub fn cycle_wallpaper(window: &AppWindow, delta: isize) {
    let cur = WALLPAPER_IDX.load(std::sync::atomic::Ordering::Relaxed);
    let len = WALLPAPER_IDS.len() as isize;
    let next = ((cur as isize + delta).rem_euclid(len)) as usize;
    apply_wallpaper(window, next);
}

pub fn apply_wallpaper(window: &AppWindow, idx: usize) {
    let slot = idx % WALLPAPER_IDS.len();
    WALLPAPER_IDX.store(slot, std::sync::atomic::Ordering::Relaxed);
    let id = WALLPAPER_IDS[slot];
    window.global::<SettingsState>().set_wallpaper_selected(id.into());
    let weak = window.as_weak();
    std::thread::spawn(move || {
        let bytes: &'static [u8] = match slot {
            1 => include_bytes!("../../../crates/vx-home/assets/wallpapers/aurora.webp"),
            2 => include_bytes!("../../../crates/vx-home/assets/wallpapers/lakeside.webp"),
            3 => include_bytes!("../../../crates/vx-home/assets/wallpapers/tropical-cove.webp"),
            _ => include_bytes!("../../../crates/vx-home/assets/wallpapers/windmill-dusk.webp"),
        };
        let image = image::load_from_memory(bytes)
            .expect("bundled wallpaper")
            .into_rgba8();
        let pixels = vx_world::Rgba {
            width: image.width(),
            height: image.height(),
            data: image.into_raw(),
        };
        let scene = scenery::paint(id, &pixels, &pixels, (1280, 720));
        upgrade_in_event_loop(weak, move |ui| scenery::show(&ui, scene));
    });
}

fn paint_home(window: &AppWindow) {
    islands::attach(window);
    apply_wallpaper(window, 0);
}
