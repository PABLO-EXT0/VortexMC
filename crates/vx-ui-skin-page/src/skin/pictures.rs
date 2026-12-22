//! The picture of each skin card: the whole figure, drawn on a worker thread a few at a time. The UI thread only stores
//! a finished picture and sets its row; the card models are rebuilt only when the list itself changes.
use super::{generation, show, MODEL};
use slint::{ComponentHandle, Image, Model as _, ModelRc, Rgba8Pixel, SharedPixelBuffer, VecModel};
use std::cell::{Cell, RefCell};
use std::collections::{HashMap, HashSet, VecDeque};
use std::rc::Rc;
use vx_ui_bridge::Bridge;
use vx_ui_skin::decode_png_b64;
use vx_ui_skin::page::{Card, Intent, Model};
use vx_ui_skin::{Figure, Texture};
use vx_ui_slint::AppWindow;

/// Pictures downloaded or drawn at once. The rest wait in the queue.
const MAX_IN_FLIGHT: usize = 6;
/// The tile's picture box (146 x 190) at 1.5x.
const PIC_W: u32 = 220;
const PIC_H: u32 = 286;

/// Where a card's PNG comes from.
#[derive(Clone)]
enum Source {
    /// A catalog skin: its PNG is downloaded first, on the bridge worker.
    Download(Intent),
    /// A saved skin: its PNG is already on the card.
    Data(String),
}

#[derive(Clone)]
struct Job {
    id: String,
    slim: bool,
    /// The generation the job was asked in; a newer load drops it.
    gen: u64,
    /// 0 for the first try. A failed picture is requested once more, then the tile shows the person icon.
    tries: u8,
    source: Source,
}

/// The card models the page binds: one picture and one failed flag per row.
struct Rows {
    images: Rc<VecModel<Image>>,
    failed: Rc<VecModel<bool>>,
}

thread_local! {
    static QUEUE: RefCell<VecDeque<Job>> = const { RefCell::new(VecDeque::new()) };
    /// Ids queued or drawing in this generation, so a card is asked for once.
    static QUEUED: RefCell<HashSet<String>> = RefCell::new(HashSet::new());
    static RUNNING: Cell<usize> = const { Cell::new(0) };
    /// Finished pictures by card id. A tab or source change keeps the ones of cards still listed.
    static PICTURES: RefCell<HashMap<String, SharedPixelBuffer<Rgba8Pixel>>> = RefCell::new(HashMap::new());
    static FAILED: RefCell<HashSet<String>> = RefCell::new(HashSet::new());
    static ROWS: RefCell<Option<Rows>> = const { RefCell::new(None) };
}

/// The whole figure of one skin, drawn still in the tile's picture box at 1.5x. Runs on a worker thread.
pub fn figure_picture(skin: Texture, slim: bool) -> Option<SharedPixelBuffer<Rgba8Pixel>> {
    let mut figure = Figure::new(
        f64::from(PIC_W),
        f64::from(PIC_H),
        1.0,
        skin,
        slim,
        "#ffffff",
        None,
        0.0,
        0.82,
        0.0,
    );
    figure.set_view(0.45, 0.2);
    figure.set_head(-0.2, 0.0);
    figure.set_shadow(false);
    let (rgba, w, h) = figure.render(0.0);
    Some(SharedPixelBuffer::clone_from_slice(
        rgba, w as u32, h as u32,
    ))
}

/// A base64 PNG drawn as its figure. None when the data is no skin.
fn draw(png: &str, slim: bool) -> Option<SharedPixelBuffer<Rgba8Pixel>> {
    figure_picture(decode_png_b64(png)?, slim)
}

/// Drops the queue and the requests of the old load. Called with every new generation.
pub fn reset() {
    QUEUE.with(|q| q.borrow_mut().clear());
    QUEUED.with(|q| q.borrow_mut().clear());
}

/// Forgets the pictures and failures of cards no longer listed (after a tab or source change), keeps the rest.
pub fn prune(m: &Model) {
    let ids: HashSet<&str> = m.cards.iter().map(|c| c.id.as_str()).collect();
    PICTURES.with(|p| p.borrow_mut().retain(|id, _| ids.contains(id.as_str())));
    FAILED.with(|f| f.borrow_mut().retain(|id| ids.contains(id.as_str())));
}

/// Builds the card models for the rows on the page, filled from the pictures already drawn. Keeps them so that one
/// picture can later set its own row.
pub fn bind(cards: &[Card]) -> (ModelRc<Image>, ModelRc<bool>) {
    let images: Vec<Image> = cards.iter().map(|c| picture_of(&c.id)).collect();
    let failed: Vec<bool> = cards
        .iter()
        .map(|c| FAILED.with(|f| f.borrow().contains(&c.id)))
        .collect();
    let (images, failed) = (
        Rc::new(VecModel::from(images)),
        Rc::new(VecModel::from(failed)),
    );
    ROWS.with(|r| {
        *r.borrow_mut() = Some(Rows {
            images: images.clone(),
            failed: failed.clone(),
        });
    });
    (ModelRc::new(images), ModelRc::new(failed))
}

/// Asks for the pictures the page does not have yet: saved skins from their PNG, catalog skins by download.
pub fn request_all(ui: &AppWindow, bridge: &Bridge) {
    let gen = generation();
    let jobs: Vec<Job> = MODEL.with(|m| {
        m.borrow()
            .cards
            .iter()
            .filter(|c| !known(&c.id))
            .filter_map(|c| {
                let source = match &c.texture {
                    Some(png) => Source::Data(png.clone()),
                    None => Source::Download(Model::card_texture_call(c, "skin")?),
                };
                Some(Job {
                    id: c.id.clone(),
                    slim: c.variant == "slim",
                    gen,
                    tries: 0,
                    source,
                })
            })
            .collect()
    });
    if jobs.is_empty() {
        return;
    }
    QUEUED.with(|q| q.borrow_mut().extend(jobs.iter().map(|j| j.id.clone())));
    QUEUE.with(|q| q.borrow_mut().extend(jobs));
    pump(ui, bridge);
}

/// The picture of card `id` as a Slint image: empty until it is drawn. Made here, on the UI thread, from the pixels.
fn picture_of(id: &str) -> Image {
    PICTURES
        .with(|p| p.borrow().get(id).cloned())
        .map(Image::from_rgba8)
        .unwrap_or_default()
}

/// Done, queued or failed already in this load.
fn known(id: &str) -> bool {
    PICTURES.with(|p| p.borrow().contains_key(id))
        || FAILED.with(|f| f.borrow().contains(id))
        || QUEUED.with(|q| q.borrow().contains(id))
}

/// Starts queued pictures while fewer than MAX_IN_FLIGHT are running. A job of an older load is dropped.
fn pump(ui: &AppWindow, bridge: &Bridge) {
    while RUNNING.with(Cell::get) < MAX_IN_FLIGHT {
        let Some(job) = QUEUE.with(|q| q.borrow_mut().pop_front()) else {
            break;
        };
        if job.gen != generation() {
            continue;
        }
        RUNNING.with(|r| r.set(r.get() + 1));
        start(ui.as_weak(), bridge.clone(), job);
    }
}

/// Starts one job off the UI thread. Only the finished picture goes back to the event loop.
fn start(weak: slint::Weak<AppWindow>, bridge: Bridge, job: Job) {
    match job.source.clone() {
        Source::Download(intent) => {
            let worker = bridge.clone();
            worker.spawn(intent.method, intent.args, move |result| {
                let png = result.ok().and_then(|v| v.as_str().map(str::to_owned));
                let picture = png.as_deref().and_then(|p| draw(p, job.slim));
                vx_ui_core::upgrade_in_event_loop(weak, move |ui| {
                    finish(&ui, &bridge, job, png, picture)
                });
            });
        }
        Source::Data(png) => {
            std::thread::spawn(move || {
                let picture = draw(&png, job.slim);
                vx_ui_core::upgrade_in_event_loop(weak, move |ui| {
                    finish(&ui, &bridge, job, None, picture)
                });
            });
        }
    }
}

/// A picture is drawn or its download is done (UI thread). A failed one is requested once more.
fn finish(
    ui: &AppWindow,
    bridge: &Bridge,
    job: Job,
    png: Option<String>,
    picture: Option<SharedPixelBuffer<Rgba8Pixel>>,
) {
    RUNNING.with(|r| r.set(r.get().saturating_sub(1)));
    if job.gen == generation() {
        // The worn flag moves only when this PNG makes the card the worn one.
        let worn_changed = match png.clone() {
            Some(png) => MODEL.with(|m| m.borrow_mut().set_card_texture(&job.id, png)),
            None => false,
        };
        match picture {
            Some(buf) => {
                PICTURES.with(|p| p.borrow_mut().insert(job.id.clone(), buf));
                settle(&job.id);
            }
            None if job.tries == 0 => {
                QUEUE.with(|q| {
                    q.borrow_mut().push_back(Job {
                        tries: 1,
                        ..job.clone()
                    })
                });
            }
            None => {
                FAILED.with(|f| f.borrow_mut().insert(job.id.clone()));
                settle(&job.id);
            }
        }
        // Only a change of the worn card rebuilds the card models; the picture alone sets its own row.
        if worn_changed {
            show(ui);
        } else {
            set_row(&job.id);
        }
    }
    pump(ui, bridge);
}

/// The card is no longer queued or drawing.
fn settle(id: &str) {
    QUEUED.with(|q| q.borrow_mut().remove(id));
}

/// Sets the picture and the failed flag of the row for card `id`, when it shows on the page.
fn set_row(id: &str) {
    let Some(row) = MODEL.with(|m| m.borrow().visible_position(id)) else {
        return;
    };
    let image = picture_of(id);
    let failed = FAILED.with(|f| f.borrow().contains(id));
    ROWS.with(|r| {
        if let Some(rows) = r.borrow().as_ref() {
            if row < rows.images.row_count() {
                rows.images.set_row_data(row, image);
                rows.failed.set_row_data(row, failed);
            }
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_skin_draws_as_a_whole_figure_in_the_tile_box_at_one_and_a_half_x() {
        let skin = Texture::decode_png(include_bytes!(
            "../../../vx-ui-skin/fixtures/skin-endman.png"
        ))
        .expect("fixture skin");
        let picture = figure_picture(skin, false).expect("figure");
        assert_eq!((picture.width(), picture.height()), (PIC_W, PIC_H));
        // The figure fills part of the frame and leaves the corners clear.
        let opaque = picture.as_slice().iter().filter(|p| p.a > 0).count();
        assert!(opaque > (PIC_W * PIC_H / 10) as usize, "the figure shows");
        assert_eq!(picture.as_slice()[0].a, 0, "the corner stays clear");
    }

    #[test]
    fn data_that_is_no_skin_draws_nothing() {
        assert!(draw("bm90IGEgcG5n", false).is_none());
    }
}
