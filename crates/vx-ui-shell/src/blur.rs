//! Backdrop blur radius. Settings reports the saved `appearance.blur` on the bus (on load and on every change); a
//! radius that differs from the one held re-decodes the wallpaper, as a wallpaper change does.
use crate::start_wallpaper;
use serde_json::Value;
use slint::ComponentHandle;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU32, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use vx_ui_slint::AppWindow;

/// The bus event vx-ui-settings emits with the radius; the name must match `vx_ui_settings::BLUR_RADIUS_EVENT`.
pub(crate) const EVENT: &str = "appearance_blur_radius";

/// Blur radius in logical canvas pixels. Medium (18) until Settings reports the saved value.
static RADIUS_PX: AtomicU32 = AtomicU32::new(18);

/// The blur radius the wallpaper decodes use now.
pub(crate) fn radius() -> u32 {
    RADIUS_PX.load(Ordering::SeqCst)
}

/// The bus listener: stores the new radius and re-decodes the window's wallpaper at its current size.
pub(crate) fn listener(
    weak: slint::Weak<AppWindow>,
    config: Arc<Mutex<Option<PathBuf>>>,
    generation: Arc<AtomicU64>,
) -> impl Fn(&Value) + Send + Sync + 'static {
    move |data| {
        let Some(radius) = data.as_u64().and_then(|r| u32::try_from(r).ok()) else {
            return;
        };
        if RADIUS_PX.swap(radius, Ordering::SeqCst) == radius {
            return;
        }
        let (config, generation) = (config.clone(), generation.clone());
        vx_ui_core::upgrade_in_event_loop(weak.clone(), move |ui| {
            let size = ui.window().size();
            if size.width == 0 || size.height == 0 {
                return; // not shown yet: the first decode reads the new radius
            }
            let target = vx_ui_skin::wallpaper::capped_target(size.width, size.height);
            let next = generation.fetch_add(1, Ordering::SeqCst) + 1;
            let path = config.lock().unwrap_or_else(|e| e.into_inner()).clone();
            start_wallpaper(
                ui.as_weak(),
                path,
                crate::DEFAULT_WALLPAPER,
                target,
                next,
                generation.clone(),
            );
        });
    }
}
