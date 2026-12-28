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
static WALLPAPER_BLUR: std::sync::atomic::AtomicI32 = std::sync::atomic::AtomicI32::new(56);

fn wallpaper_bytes(slot: usize) -> &'static [u8] {
    match slot % WALLPAPER_IDS.len() {
        1 => include_bytes!("../../../crates/vx-home/assets/wallpapers/aurora.webp"),
        2 => include_bytes!("../../../crates/vx-home/assets/wallpapers/lakeside.webp"),
        3 => include_bytes!("../../../crates/vx-home/assets/wallpapers/tropical-cove.webp"),
        _ => include_bytes!("../../../crates/vx-home/assets/wallpapers/windmill-dusk.webp"),
    }
}

pub fn current_wallpaper_slot() -> usize {
    WALLPAPER_IDX.load(std::sync::atomic::Ordering::Relaxed) % WALLPAPER_IDS.len()
}

pub fn cycle_wallpaper(window: &AppWindow, delta: isize) {
    let cur = WALLPAPER_IDX.load(std::sync::atomic::Ordering::Relaxed);
    let len = WALLPAPER_IDS.len() as isize;
    let next = ((cur as isize + delta).rem_euclid(len)) as usize;
    apply_wallpaper(window, next);
}

pub fn set_wallpaper_blur(window: &AppWindow, blur: i32) {
    let clamped = blur.clamp(0, 100);
    let prev = WALLPAPER_BLUR.swap(clamped, std::sync::atomic::Ordering::Relaxed);
    if prev != clamped {
        apply_wallpaper(window, current_wallpaper_slot());
    }
}

pub fn apply_wallpaper(window: &AppWindow, idx: usize) {
    let slot = idx % WALLPAPER_IDS.len();
    WALLPAPER_IDX.store(slot, std::sync::atomic::Ordering::Relaxed);
    let id = WALLPAPER_IDS[slot];
    let blur_pct = WALLPAPER_BLUR.load(std::sync::atomic::Ordering::Relaxed);
    window.global::<SettingsState>().set_wallpaper_selected(id.into());
    let weak = window.as_weak();
    std::thread::spawn(move || {
        let image = image::load_from_memory(wallpaper_bytes(slot))
            .expect("bundled wallpaper")
            .into_rgba8();
        let sharp = vx_world::Rgba {
            width: image.width(),
            height: image.height(),
            data: image.as_raw().clone(),
        };
        let blurred_img = if blur_pct <= 2 {
            image
        } else {
            let small = image::imageops::resize(
                &image,
                320,
                180,
                image::imageops::FilterType::Triangle,
            );
            let sigma = (blur_pct as f32 / 100.0) * 6.5;
            image::imageops::blur(&small, sigma)
        };
        let blurred = vx_world::Rgba {
            width: blurred_img.width(),
            height: blurred_img.height(),
            data: blurred_img.into_raw(),
        };
        let scene = scenery::paint(id, &sharp, &blurred, (1280, 720));
        upgrade_in_event_loop(weak, move |ui| scenery::show(&ui, scene));
    });
}

fn load_wallpaper_thumbnails(window: &AppWindow) {
    let weak = window.as_weak();
    std::thread::spawn(move || {
        let thumbs: Vec<Vec<u8>> = (0..WALLPAPER_IDS.len())
            .map(|slot| {
                let img = image::load_from_memory(wallpaper_bytes(slot))
                    .expect("bundled wallpaper")
                    .into_rgba8();
                image::imageops::resize(&img, 240, 135, image::imageops::FilterType::Triangle)
                    .into_raw()
            })
            .collect();
        upgrade_in_event_loop(weak, move |ui| {
            let images: Vec<slint::Image> = thumbs
                .into_iter()
                .map(|raw| {
                    let buf = slint::SharedPixelBuffer::<slint::Rgba8Pixel>::clone_from_slice(
                        &raw, 240, 135,
                    );
                    slint::Image::from_rgba8(buf)
                })
                .collect();
            ui.global::<SettingsState>().set_wallpaper_images(model(images));
        });
    });
}

fn paint_home(window: &AppWindow) {
    islands::attach(window);
    apply_wallpaper(window, 0);
    load_wallpaper_thumbnails(window);
}
