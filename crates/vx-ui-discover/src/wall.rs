//! Puts the results on the Discover wall without holding the window up or rebuilding what is already there.
use super::{icon_load, with};
use slint::{ComponentHandle, Model, ModelRc, VecModel};
use std::collections::VecDeque;
use std::rc::Rc;
use std::time::Duration;
use vx_ui_slint::{AppWindow, DiscoverResult, DiscoverState};

/// Blocks put on the wall in one frame. Laying one out takes about half a millisecond, and a page has dozens.
const ROWS_PER_FRAME: usize = 6;

/// Shows `rows`. Blocks already on the wall stay and only change where they differ, so nothing flickers or plays its
/// entrance again; new ones follow a few per frame, so a long page never holds the window up.
pub(super) fn show_rows(ui: &AppWindow, rows: Vec<DiscoverResult>) {
    let shown = with(|c| c.results_model.clone()).filter(|m| {
        m.row_count() > 0
            && m.row_count() <= rows.len()
            && m.iter().zip(&rows).all(|(old, new)| old.id == new.id)
    });
    let mut rows = VecDeque::from(rows);
    let model = match shown {
        Some(model) => {
            for i in 0..model.row_count() {
                let new = rows.pop_front();
                if let Some(new) = new.filter(|new| model.row_data(i).as_ref() != Some(new)) {
                    model.set_row_data(i, new);
                }
            }
            model
        }
        None => {
            let model = Rc::new(VecModel::default());
            with(|c| c.results_model = Some(model.clone()));
            ui.global::<DiscoverState>()
                .set_results(ModelRc::new(model.clone()));
            model
        }
    };
    // Whatever an earlier list still had coming is replaced by this one.
    with(|c| c.rows_coming = rows);
    add_rows(&model);
}

/// Puts the next few blocks on the wall, and asks for the rest in the next frame.
fn add_rows(model: &Rc<VecModel<DiscoverResult>>) {
    let more = with(|c| {
        let ours = c
            .results_model
            .as_ref()
            .is_some_and(|m| Rc::ptr_eq(m, model));
        if !ours {
            return false;
        }
        for row in c
            .rows_coming
            .drain(..ROWS_PER_FRAME.min(c.rows_coming.len()))
        {
            model.push(row);
        }
        !c.rows_coming.is_empty()
    });
    // An icon may have landed while its block was waiting.
    icon_load::show_landed_icons();
    if more {
        let model = model.clone();
        slint::Timer::single_shot(Duration::from_millis(12), move || add_rows(&model));
    }
}
