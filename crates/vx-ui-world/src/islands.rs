//! Island pictures on demand. Slint asks for one by key and width while it evaluates a binding; a picture that is not
//! ready is drawn on a worker and `World.rev` goes up when it is, which makes the binding ask again.
//!
//! Keys: `@<instance id>`, `?<server name>`, or a design from `vx_world::islands`, with `~<n>` for a variant.
//! `/left` or `/right` at the end asks for that half of the island torn in two.
use crate::glide;
use slint::{ComponentHandle, Image, Rgba8Pixel, SharedPixelBuffer};
use std::cell::{Cell, RefCell};
use std::collections::{HashMap, HashSet, VecDeque};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;
use vx_ui_slint::{AppWindow, Band, Spot, World};
use vx_world::{islands, iso};

/// Pictures kept, counted in bytes. The ones asked for longest ago go first.
const CACHE_BYTES: usize = 16 << 20;
const WORKERS: usize = 3;

type Key = (String, u32);

struct Drawn {
    buffer: SharedPixelBuffer<Rgba8Pixel>,
    stand: (f32, f32),
}

struct Entry {
    image: Image,
    bytes: usize,
    stand: (f32, f32),
    used: u64,
}

#[derive(Default)]
struct Queue {
    waiting: VecDeque<Key>,
    workers: usize,
}

thread_local! {
    static CACHE: RefCell<HashMap<Key, Entry>> = RefCell::default();
    static ASKED: RefCell<HashSet<Key>> = RefCell::default();
    static CLOCK: Cell<u64> = const { Cell::new(0) };
    /// `CLOCK` when the bindings were last told to ask again. What they asked for since then is on screen.
    static ASKED_AGAIN: Cell<u64> = const { Cell::new(0) };
    /// Counts the calls of `rise`: slices cut for an older one are dropped.
    static RISE: Cell<u64> = const { Cell::new(0) };
    static BUMP: Cell<bool> = const { Cell::new(false) };
    /// The island of every instance: `design~variant` by instance id.
    static LIBRARY: RefCell<HashMap<String, String>> = RefCell::default();
}

/// Gives every instance its island.
pub fn set_library(ui: &AppWindow, rows: &[vx_world::pick::Row]) {
    let picks = vx_world::pick::library(rows);
    let map: HashMap<String, String> = rows
        .iter()
        .zip(picks)
        .map(|(row, (design, variant))| (row.id.to_owned(), format!("{design}~{variant}")))
        .collect();
    let changed = LIBRARY.with_borrow_mut(|old| {
        let changed = *old != map;
        *old = map;
        changed
    });
    if changed {
        bump(ui);
    }
}

fn resolve(key: &str) -> String {
    if let Some((whole, half)) = key.rsplit_once('/') {
        let design = resolve(whole);
        return if design.is_empty() {
            design
        } else {
            format!("{design}/{half}")
        };
    }
    if let Some(id) = key.strip_prefix('@') {
        return LIBRARY
            .with_borrow(|l| l.get(id).cloned())
            .unwrap_or_default();
    }
    match key.strip_prefix('?') {
        Some(server) => vx_world::pick::server(server).to_owned(),
        None => key.to_owned(),
    }
}

fn split(design: &str) -> (&str, u32) {
    let (name, variant) = design.split_once('~').unwrap_or((design, "0"));
    (name, variant.parse().unwrap_or(0))
}

fn premultiply(picture: &vx_world::Rgba) -> SharedPixelBuffer<Rgba8Pixel> {
    let mut buffer = SharedPixelBuffer::<Rgba8Pixel>::new(picture.width, picture.height);
    for (out, px) in buffer
        .make_mut_slice()
        .iter_mut()
        .zip(picture.data.as_chunks::<4>().0.iter())
    {
        let a = u16::from(px[3]);
        let k = |v: u8| ((u16::from(v) * a + 127) / 255) as u8;
        *out = Rgba8Pixel {
            r: k(px[0]),
            g: k(px[1]),
            b: k(px[2]),
            a: px[3],
        };
    }
    buffer
}

/// Draws an island. The middle of the block a figure stands on comes with it.
fn draw((design, width): &Key) -> Drawn {
    let (design, half) = design.split_once('/').unwrap_or((design, ""));
    let (name, variant) = split(design);
    let mut island = iso::island(name, variant, *width);
    if !half.is_empty() {
        iso::tear(&mut island.picture, half == "left");
    }
    let buffer = premultiply(&island.picture);
    Drawn {
        buffer,
        stand: island.spot(islands::stand(name)),
    }
}

fn bump(ui: &AppWindow) {
    ASKED_AGAIN.set(CLOCK.get());
    let world = ui.global::<World>();
    world.set_rev(world.get_rev().wrapping_add(1));
}

fn store(ui: &AppWindow, key: Key, drawn: Drawn) {
    ASKED.with_borrow_mut(|a| a.remove(&key));
    let used = CLOCK.with(|c| c.replace(c.get() + 1));
    let bytes = drawn.buffer.as_bytes().len();
    let image = Image::from_rgba8_premultiplied(drawn.buffer);
    CACHE.with_borrow_mut(|cache| {
        cache.insert(
            key,
            Entry {
                image,
                bytes,
                stand: drawn.stand,
                used,
            },
        );
        let mut total: usize = cache.values().map(|e| e.bytes).sum();
        while total > CACHE_BYTES && cache.len() > 1 {
            // Never one that is on screen: it would be asked for again at once, and pushed out again, for ever.
            let Some(oldest) = cache
                .iter()
                .filter(|(_, e)| e.used < ASKED_AGAIN.get())
                .min_by_key(|(_, e)| e.used)
                .map(|(k, _)| k.clone())
            else {
                break;
            };
            total -= cache.remove(&oldest).map_or(0, |e| e.bytes);
        }
    });
    // Several pictures finish close together: one refresh shows them all.
    if !BUMP.replace(true) {
        let weak = ui.as_weak();
        slint::Timer::single_shot(Duration::from_millis(24), move || {
            BUMP.set(false);
            if let Some(ui) = weak.upgrade() {
                bump(&ui);
            }
        });
    }
}

fn work(queue: &Mutex<Queue>, weak: &slint::Weak<AppWindow>) {
    loop {
        let next = {
            let mut q = queue.lock().unwrap_or_else(PoisonError::into_inner);
            let next = q.waiting.pop_front();
            if next.is_none() {
                q.workers -= 1;
            }
            next
        };
        let Some(key) = next else { return };
        let drawn = draw(&key);
        vx_ui_core::upgrade_in_event_loop(weak.clone(), move |ui| store(&ui, key, drawn));
    }
}

fn ask(queue: &Arc<Mutex<Queue>>, weak: &slint::Weak<AppWindow>, key: Key) {
    if !ASKED.with_borrow_mut(|a| a.insert(key.clone())) {
        return;
    }
    let mut q = queue.lock().unwrap_or_else(PoisonError::into_inner);
    q.waiting.push_back(key);
    if q.workers < WORKERS {
        q.workers += 1;
        let (queue, weak) = (queue.clone(), weak.clone());
        let spawned = std::thread::Builder::new()
            .name("vx-island".into())
            .spawn(move || work(&queue, &weak));
        if spawned.is_err() {
            q.workers -= 1;
        }
    }
}

/// The picture for `key` at `width` physical pixels. Another size of the same island stands in until it is drawn.
fn find<T>(key: &Key, get: impl Fn(&Entry) -> T) -> (Option<T>, bool) {
    CACHE.with_borrow_mut(|cache| {
        if let Some(entry) = cache.get_mut(key) {
            entry.used = CLOCK.with(|c| c.replace(c.get() + 1));
            return (Some(get(entry)), true);
        }
        let near = cache
            .iter()
            .filter(|(k, _)| k.0 == key.0)
            .min_by_key(|(k, _)| k.1.abs_diff(key.1));
        (near.map(|(_, e)| get(e)), false)
    })
}

/// Answers Slint's island requests for the life of the window.
pub fn attach(ui: &AppWindow) {
    let world = ui.global::<World>();
    let queue = Arc::new(Mutex::new(Queue::default()));
    let weak = ui.as_weak();
    world.on_isle(move |key, width, _| {
        let design = resolve(&key);
        if design.is_empty() || width < 2 {
            return Image::default();
        }
        let key = (design, width as u32);
        let (image, exact) = find(&key, |e| e.image.clone());
        if !exact {
            ask(&queue, &weak, key);
        }
        image.unwrap_or_default()
    });
    let weak = ui.as_weak();
    world.on_build(move |key, width| {
        if let Some(ui) = weak.upgrade() {
            rise(&ui, &key, width.max(0) as u32);
        }
    });
    world.on_design(|key, _| split(&resolve(&key)).0.into());
    world.on_glide(|picture, right, down| glide::glide(&picture, right, down));
    world.on_stand(|key, width, _| {
        let (at, _) = find(&(resolve(&key), width.max(0) as u32), |e| e.stand);
        at.map_or(
            Spot {
                x: 0.5,
                y: 0.4,
                ready: false,
            },
            |(x, y)| Spot { x, y, ready: true },
        )
    });
}

/// Slices an island is built from on screen.
const BANDS: usize = 9;

/// Builds the island `key` up on screen, block row by block row: `World.bands` gets its slices, bottom first, and the
/// page plays them. Ends at once for a key without an island.
fn rise(ui: &AppWindow, key: &str, width: u32) {
    let design = resolve(key);
    if design.is_empty() {
        return ui.global::<World>().invoke_risen();
    }
    let turn = RISE.get() + 1;
    RISE.set(turn);
    let weak = ui.as_weak();
    let spawned = std::thread::Builder::new()
        .name("vx-island-rise".into())
        .spawn(move || {
            let (name, variant) = split(&design);
            let bands: Vec<_> = iso::bands(name, variant, width, BANDS)
                .into_iter()
                .map(|b| (premultiply(&b.picture), b.x, b.y))
                .collect();
            vx_ui_core::upgrade_in_event_loop(weak, move |ui| {
                // The window has another size by now, or the island stands already.
                if RISE.get() != turn || ui.global::<World>().get_building().is_empty() {
                    return;
                }
                let bands = bands.into_iter().map(|(buffer, x, y)| Band {
                    picture: Image::from_rgba8_premultiplied(buffer),
                    x: x as i32,
                    y: y as i32,
                });
                ui.global::<World>()
                    .set_bands(vx_ui_core::model(bands.collect()));
            });
        });
    if spawned.is_err() {
        ui.global::<World>().invoke_risen();
    }
}
