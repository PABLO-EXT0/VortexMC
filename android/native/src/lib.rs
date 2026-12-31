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

use std::sync::atomic::AtomicU32;

static SCENERY_W: AtomicU32 = AtomicU32::new(1280);
static SCENERY_H: AtomicU32 = AtomicU32::new(720);

pub fn compute_canvas_scale(width: u32, height: u32) -> f32 {
    if width == 0 || height == 0 {
        return 1.0;
    }
    let wf = width as f32;
    let hf = height as f32;
    let aspect = wf / hf;
    if hf <= 760.0 || wf <= 1360.0 {
        if hf >= 680.0 && wf >= 1150.0 {
            1.0
        } else {
            (wf / 1200.0).min(hf / 700.0).clamp(0.75, 1.0)
        }
    } else if aspect >= 1.75 {
        (wf / 1440.0).min(hf / 810.0).max(1.0)
    } else if (1.45..1.75).contains(&aspect) {
        (wf / 1520.0).min(hf / 920.0).max(1.0)
    } else {
        (wf / 1400.0).min(hf / 1000.0).max(1.0)
    }
}

pub fn compute_scenery_size(width: u32, height: u32) -> (u32, u32) {
    if width == 0 || height == 0 {
        return (1280, 720);
    }
    let a = (width as f32 / height as f32).clamp(1.1, 2.5);
    let (mut sw, mut sh) = if 1280.0 / a <= 900.0 {
        (1280u32, (1280.0 / a).round() as u32)
    } else {
        ((900.0 * a).round() as u32, 900u32)
    };
    sw = sw.max(640) & !1;
    sh = sh.max(360) & !1;
    (sw, sh)
}

fn fit_canvas(app: &AppWindow) {
    let window = app.window();
    let size = window.size();
    let scale_factor = compute_canvas_scale(size.width, size.height);
    if scale_factor > 0. && (window.scale_factor() - scale_factor).abs() > 0.0001 {
        window.dispatch_event(WindowEvent::ScaleFactorChanged { scale_factor });
        window.dispatch_event(WindowEvent::Resized {
            size: size.to_logical(scale_factor),
        });
    }
    let (tw, th) = compute_scenery_size(size.width, size.height);
    let cur_w = SCENERY_W.load(std::sync::atomic::Ordering::Relaxed);
    let cur_h = SCENERY_H.load(std::sync::atomic::Ordering::Relaxed);
    if (tw as i32 - cur_w as i32).abs() > 48 || (th as i32 - cur_h as i32).abs() > 48 {
        SCENERY_W.store(tw, std::sync::atomic::Ordering::Relaxed);
        SCENERY_H.store(th, std::sync::atomic::Ordering::Relaxed);
        apply_wallpaper(app, current_wallpaper_slot());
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
        let sw = SCENERY_W.load(std::sync::atomic::Ordering::Relaxed);
        let sh = SCENERY_H.load(std::sync::atomic::Ordering::Relaxed);
        let bw = 320u32;
        let bh = (320.0 / (sw as f32 / sh as f32)).round().max(128.0) as u32;
        let blurred_img = if blur_pct <= 2 {
            image
        } else {
            let small = image::imageops::resize(
                &image,
                bw,
                bh,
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
        let scene = scenery::paint(id, &sharp, &blurred, (sw, sh));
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

#[cfg(test)]
mod layout_tests {
    use super::{compute_canvas_scale, compute_scenery_size};

    #[test]
    fn canvas_scale_profiles() {
        assert_eq!(compute_canvas_scale(0, 0), 1.0);
        // Compact / 720p phones: crisp 1:1
        assert!((compute_canvas_scale(1600, 720) - 1.0).abs() < 1e-4);
        assert!((compute_canvas_scale(1280, 720) - 1.0).abs() < 1e-4);
        // Standard / tall phones
        assert!((compute_canvas_scale(2400, 1080) - (1080.0 / 810.0)).abs() < 1e-4);
        assert!((compute_canvas_scale(3120, 1440) - (1440.0 / 810.0)).abs() < 1e-4);
        assert!((compute_canvas_scale(2520, 1080) - (1080.0 / 810.0)).abs() < 1e-4);
        // Tablet 16:10
        assert!((compute_canvas_scale(2560, 1600) - (2560.0 / 1520.0)).abs() < 1e-4);
        // Foldable near-square
        assert!((compute_canvas_scale(2176, 1812) - (2176.0 / 1400.0)).abs() < 1e-4);
    }

    #[test]
    fn scenery_size_profiles() {
        assert_eq!(compute_scenery_size(0, 0), (1280, 720));
        let cases = [
            (1600, 720),
            (2400, 1080),
            (3120, 1440),
            (2520, 1080),
            (2560, 1600),
            (2176, 1812),
        ];
        for (w, h) in cases {
            let (sw, sh) = compute_scenery_size(w, h);
            assert!(sw >= 640 && sw <= 1280, "sw={sw} for {w}x{h}");
            assert!(sh >= 360 && sh <= 900, "sh={sh} for {w}x{h}");
            assert_eq!(sw % 2, 0, "sw must be even for {w}x{h}");
            assert_eq!(sh % 2, 0, "sh must be even for {w}x{h}");
        }
        assert_eq!(compute_scenery_size(1600, 720), (1280, 576));
        assert_eq!(compute_scenery_size(2400, 1080), (1280, 576));
        assert_eq!(compute_scenery_size(2560, 1600), (1280, 800));
        assert_eq!(compute_scenery_size(2176, 1812), (1080, 900));
    }
}
