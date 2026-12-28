// Copied into the pinned Horizon Android host. No Java account state crosses JNI.
use jni::objects::JClass;
use jni::sys::{jboolean, jdouble, jint, jlong};
use jni::JNIEnv;
use std::sync::{Mutex, atomic::{AtomicBool, AtomicU64, Ordering::Relaxed}};
use std::time::{Duration, Instant};

static PLAYING: AtomicBool = AtomicBool::new(false);
static SHOW_FPS: AtomicBool = AtomicBool::new(true);
static SUPPRESS_TOUCH: AtomicBool = AtomicBool::new(false);
static FRAMES: AtomicU64 = AtomicU64::new(0);
static CAP: AtomicU64 = AtomicU64::new(120);
static LAST: Mutex<Option<Instant>> = Mutex::new(None);
static EVENTS: Mutex<Vec<(&'static str, bool)>> = Mutex::new(Vec::new());
static MOTION: Mutex<(f64,f64)> = Mutex::new((0.,0.));

pub fn fps_visible() -> bool {
    SHOW_FPS.load(Relaxed)
}

pub fn touch_suppressed() -> bool {
    SUPPRESS_TOUCH.load(Relaxed)
}

pub fn cap() -> u64 {
    CAP.load(Relaxed)
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_space_vortexmc_android_HorizonActivity_playing(
    _: JNIEnv, _: JClass,
) -> jboolean { PLAYING.load(Relaxed) as jboolean }

#[unsafe(no_mangle)]
pub extern "system" fn Java_space_vortexmc_android_HorizonActivity_presentedFrames(
    _: JNIEnv, _: JClass,
) -> jlong { FRAMES.load(Relaxed) as jlong }

#[unsafe(no_mangle)]
pub extern "system" fn Java_space_vortexmc_android_HorizonActivity_frameLimit(
    _: JNIEnv, _: JClass, fps: jint,
) {
    let target = if fps <= 0 { 0 } else { fps.clamp(15, 120) as u64 };
    CAP.store(target, Relaxed);
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_space_vortexmc_android_HorizonActivity_setFpsVisible(
    _: JNIEnv, _: JClass, visible: jboolean,
) { SHOW_FPS.store(visible != 0, Relaxed); }

#[unsafe(no_mangle)]
pub extern "system" fn Java_space_vortexmc_android_HorizonActivity_setTouchSuppressed(
    _: JNIEnv, _: JClass, suppressed: jboolean,
) { SUPPRESS_TOUCH.store(suppressed != 0, Relaxed); }

#[unsafe(no_mangle)]
pub extern "system" fn Java_space_vortexmc_android_HorizonActivity_input(
    _: JNIEnv, _: JClass, kind: jint, x: jdouble, y: jdouble, action: jint,
) {
    if kind == 0 {
        if let Ok(mut motion) = MOTION.lock() {
            motion.0 += x;
            motion.1 += y;
        }
        return;
    }
    let token = match (kind, x as i32) {
        (1, 0) => "action:key.attack", (1, 1) => "action:key.use",
        (2, 87) => "action:key.forward", (2, 83) => "action:key.back",
        (2, 65) => "action:key.left", (2, 68) => "action:key.right",
        (2, 32) => "action:key.jump", (2, 340) => "action:key.sneak",
        (2, 69) => "action:key.inventory", (2, 256) => "key.keyboard.escape",
        (2, slot @ 49..=57) => [
            "action:key.hotbar.1", "action:key.hotbar.2", "action:key.hotbar.3",
            "action:key.hotbar.4", "action:key.hotbar.5", "action:key.hotbar.6",
            "action:key.hotbar.7", "action:key.hotbar.8", "action:key.hotbar.9",
        ][(slot - 49) as usize],
        _ => return,
    };
    if let Ok(mut events) = EVENTS.lock() {
        if events.len() < 512 { events.push((token, action != 0)); }
    }
}

pub fn poll(playing: bool) -> (Vec<(&'static str, bool)>, (f64,f64)) {
    PLAYING.store(playing, Relaxed);
    let events = EVENTS.lock().map(|mut e| std::mem::take(&mut *e)).unwrap_or_default();
    let delta = MOTION.lock().map(|mut m| std::mem::take(&mut *m)).unwrap_or_default();
    (events,delta)
}

pub fn presented() {
    FRAMES.fetch_add(1, Relaxed);
    let cap = CAP.load(Relaxed);
    if cap == 0 {
        return;
    }
    if let Ok(mut last) = LAST.lock() {
        let period = Duration::from_nanos(1_000_000_000 / cap);
        if let Some(start) = *last {
            std::thread::sleep(period.saturating_sub(start.elapsed()));
        }
        *last = Some(Instant::now());
    }
}
