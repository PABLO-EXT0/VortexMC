//! Screenshot tour only: the Settings > Appearance > Wallpapers state (mockup 38). The backend list and
//! the saved config do not hold the mockup's choices, so the tour sets them once the page has loaded.
use slint::{Color, ComponentHandle, Model, ModelRc, VecModel};
use vx_ui_slint::{AppWindow, Chrome, SettingsState, Tokens};

/// The rotation library as mockup 38 shows it, with each dot colour from the mockup.
const LIBRARY: [(&str, Color); 4] = [
    ("windmill-dusk", Color::from_argb_u8(0xFF, 0xE8, 0xBA, 0x6E)),
    ("lakeside", Color::from_argb_u8(0xFF, 0xFF, 0xBC, 0x79)),
    ("aurora", Color::from_argb_u8(0xFF, 0x6E, 0xE7, 0xB7)),
    ("tropical-cove", Color::from_argb_u8(0xFF, 0x79, 0xE5, 0xDC)),
];

/// Builds a model from the rows of `model` at `order`, dropping the rest.
fn pick<T: Clone + 'static>(model: ModelRc<T>, order: &[usize]) -> ModelRc<T> {
    let rows: Vec<T> = model.iter().collect();
    let picked: Vec<T> = order.iter().filter_map(|&i| rows.get(i).cloned()).collect();
    ModelRc::new(VecModel::from(picked))
}

/// Applies mockup 38 (Daily rotation, Match accent on, Aurora selected) when the tour is on that state.
pub(crate) fn apply_wallpapers_state(window: &AppWindow, state: &str) {
    if state != "38-settings-wallpapers" {
        return;
    }
    // Every mockup shows the bell's unread dot, as the other Settings states do.
    window.global::<Chrome>().set_has_unread(true);
    let s = window.global::<SettingsState>();
    let ids: Vec<slint::SharedString> = s.get_wallpaper_ids().iter().collect();
    let found: Vec<(usize, Color)> = LIBRARY
        .iter()
        .filter_map(|(id, color)| {
            ids.iter()
                .position(|i| i.as_str() == *id)
                .map(|i| (i, *color))
        })
        .collect();
    let order: Vec<usize> = found.iter().map(|(i, _)| *i).collect();
    s.set_wallpaper_ids(pick(s.get_wallpaper_ids(), &order));
    s.set_wallpaper_names(pick(s.get_wallpaper_names(), &order));
    s.set_wallpaper_images(pick(s.get_wallpaper_images(), &order));
    s.set_wallpaper_builtin(pick(s.get_wallpaper_builtin(), &order));
    let colors: Vec<Color> = found.iter().map(|(_, c)| *c).collect();
    s.set_wallpaper_accents(ModelRc::new(VecModel::from(colors)));
    s.set_wallpaper_selected("aurora".into());
    s.set_wallpaper_rotate("Daily".into());
    s.set_match_accent(true);
    if let Some((_, accent)) = found.iter().find(|(i, _)| ids[*i].as_str() == "aurora") {
        s.set_wallpaper_accent(*accent);
        s.set_has_wallpaper_accent(true);
        window.global::<Tokens>().set_accent(*accent);
    }
}
