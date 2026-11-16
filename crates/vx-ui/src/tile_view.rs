//! Prism's instance view as data (prismlayout/main.js): the groups laid out as rows of tiles, and what a key does on them.
//! Pure: the page glue (`pages_u5/tiles.rs`) draws the rows with `PrismTiles` (ui/bodies.slint) and runs the actions.

use crate::layout_pages::keys::{self, Mods, TileKey, TypeAhead};

/// Measures in logical pixels (`Skin`).
#[derive(Clone, Copy, Debug)]
pub struct Metrics {
    pub width: f32,
    pub pad: f32,
    pub tile_w: f32,
    pub tile_h: f32,
    pub gap: f32,
    pub group_h: f32,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Tile {
    pub id: String,
    pub left: f32,
    pub top: f32,
}

/// One drawn row: a group header (`group` is the saved key, "" for the ungrouped), or a run of tiles.
#[derive(Clone, Debug, PartialEq)]
pub struct Row {
    pub header: Option<String>,
    pub group: String,
    pub collapsed: bool,
    pub y: f32,
    pub ids: Vec<String>,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Layout {
    pub rows: Vec<Row>,
    pub tiles: Vec<Tile>,
    pub total: f32,
}

/// `groups` come from `layout_pages::prism::groups_of`; `collapsed` is the saved list ("" is the ungrouped section).
/// A collapsed group keeps its header and hides its tiles (they are not keyboard targets either).
pub fn lay_out(
    groups: &[(Option<String>, Vec<String>)],
    collapsed: &[String],
    ungrouped: &str,
    m: Metrics,
) -> Layout {
    let cols = crate::skin::tile_cols(
        (m.width - 2.0 * m.pad) as f64,
        m.tile_w as f64,
        m.gap as f64,
    );
    let mut out = Layout::default();
    let mut y = m.pad;
    for (name, ids) in groups {
        let key = name.clone().unwrap_or_default();
        let shut = collapsed.contains(&key);
        out.rows.push(Row {
            header: Some(name.clone().unwrap_or_else(|| ungrouped.to_string())),
            group: key,
            collapsed: shut,
            y,
            ids: vec![],
        });
        y += m.group_h + m.gap;
        if shut {
            continue;
        }
        for chunk in ids.chunks(cols) {
            out.rows.push(Row {
                header: None,
                group: String::new(),
                collapsed: false,
                y,
                ids: chunk.to_vec(),
            });
            for (i, id) in chunk.iter().enumerate() {
                out.tiles.push(Tile {
                    id: id.clone(),
                    left: m.pad + i as f32 * (m.tile_w + m.gap),
                    top: y,
                });
            }
            y += m.tile_h + m.gap;
        }
    }
    out.total = y + m.pad;
    out
}

/// What the view does after a key (main.js: the view's `keydown`, then the window-wide chords).
#[derive(Debug, PartialEq)]
pub enum Act {
    Select(String),
    Refresh,
    Activate,
    Rename,
    Remove,
    Menu,
    Palette,
    Kill,
    Edit,
    Group,
    Account(usize),
}

pub struct Keys<'a> {
    pub tiles: &'a [Tile],
    pub names: &'a dyn Fn(&str) -> String,
    pub selected: Option<&'a str>,
    pub dialog_open: bool,
    pub now_ms: u64,
}

/// A key on the instance view. `typed` is the type-ahead buffer of the view.
pub fn on_key(k: &Keys, key: &str, m: Mods, typed: &mut TypeAhead) -> Option<Act> {
    let has_current = k.selected.is_some();
    let at = k
        .selected
        .and_then(|s| k.tiles.iter().position(|t| t.id == s));
    // window-wide chords first (Ctrl+Shift+P, Ctrl+K, Ctrl+I, Ctrl+G, Ctrl+1..9)
    if let Some(c) = keys::chord(key, m, false, k.dialog_open, has_current) {
        return Some(match c {
            keys::Chord::Palette => Act::Palette,
            keys::Chord::Kill => Act::Kill,
            keys::Chord::Edit => Act::Edit,
            keys::Chord::Group => Act::Group,
            keys::Chord::Account(n) => Act::Account(n),
        });
    }
    if !m.ctrl
        && !m.alt
        && matches!(
            key,
            "ArrowLeft" | "ArrowRight" | "ArrowUp" | "ArrowDown" | "Home" | "End"
        )
    {
        let pos: Vec<(f32, f32)> = k.tiles.iter().map(|t| (t.left, t.top)).collect();
        return keys::grid_step(&pos, at, key).map(|i| Act::Select(k.tiles[i].id.clone()));
    }
    if let Some(a) = keys::tile_key(key, m, has_current) {
        return Some(match a {
            TileKey::Refresh => Act::Refresh,
            TileKey::Activate => Act::Activate,
            TileKey::Rename => Act::Rename,
            TileKey::Remove => Act::Remove,
            TileKey::Menu => Act::Menu,
        });
    }
    if !has_current {
        return None;
    }
    let buf = typed.push(key, m, k.now_ms)?.to_string();
    let names: Vec<String> = k.tiles.iter().map(|t| (k.names)(&t.id)).collect();
    let refs: Vec<&str> = names.iter().map(String::as_str).collect();
    keys::type_ahead_hit(&refs, &buf).map(|i| Act::Select(k.tiles[i].id.clone()))
}

#[cfg(test)]
mod tests {
    use super::*;

    const M: Metrics = Metrics {
        width: 340.0,
        pad: 12.0,
        tile_w: 100.0,
        tile_h: 77.0,
        gap: 5.0,
        group_h: 24.0,
    };

    fn ids(v: &[&str]) -> Vec<String> {
        v.iter().map(|s| s.to_string()).collect()
    }

    fn two_groups() -> Vec<(Option<String>, Vec<String>)> {
        vec![
            (Some("Alpha".into()), ids(&["a", "b", "c"])),
            (None, ids(&["d"])),
        ]
    }

    #[test]
    fn tiles_wrap_at_the_width_and_groups_stack() {
        // 340 - 24 = 316 wide: 3 tiles of 100 with 5 gaps fit (310)
        let l = lay_out(&two_groups(), &[], "Ungrouped", M);
        assert_eq!(l.rows.len(), 4); // header, tiles abc, header, tiles d
        assert_eq!(l.rows[0].header.as_deref(), Some("Alpha"));
        assert_eq!(l.rows[2].header.as_deref(), Some("Ungrouped"));
        assert_eq!(l.rows[2].group, "");
        assert_eq!(l.tiles.len(), 4);
        assert_eq!((l.tiles[1].left, l.tiles[1].top), (117.0, 41.0));
        assert_eq!(l.tiles[3].top, l.rows[3].y);
        assert!(l.total > l.rows[3].y + 77.0);
    }

    #[test]
    fn a_collapsed_group_hides_its_tiles() {
        let l = lay_out(&two_groups(), &["Alpha".to_string()], "Ungrouped", M);
        assert_eq!(l.tiles.len(), 1);
        assert!(l.rows[0].collapsed && !l.rows[2].collapsed);
        let l = lay_out(&two_groups(), &["".to_string()], "Ungrouped", M);
        assert_eq!(
            l.tiles.len(),
            3,
            "the ungrouped section is saved under the empty name"
        );
    }

    fn run(
        selected: Option<&str>,
        key: &str,
        m: Mods,
        typed: &mut TypeAhead,
        now: u64,
    ) -> Option<Act> {
        let l = lay_out(&two_groups(), &[], "Ungrouped", M);
        let names = |id: &str| match id {
            "a" => "Alpha pack".to_string(),
            "b" => "Beta".to_string(),
            "c" => "Gamma".to_string(),
            _ => "Delta".to_string(),
        };
        let k = Keys {
            tiles: &l.tiles,
            names: &names,
            selected,
            dialog_open: false,
            now_ms: now,
        };
        on_key(&k, key, m, typed)
    }

    #[test]
    fn arrows_walk_the_tiles_across_groups() {
        let mut t = TypeAhead::default();
        let n = Mods::NONE;
        assert_eq!(
            run(None, "ArrowRight", n, &mut t, 0),
            Some(Act::Select("a".into()))
        );
        assert_eq!(
            run(Some("a"), "ArrowRight", n, &mut t, 0),
            Some(Act::Select("b".into()))
        );
        assert_eq!(
            run(Some("c"), "ArrowRight", n, &mut t, 0),
            Some(Act::Select("d".into()))
        );
        assert_eq!(
            run(Some("b"), "ArrowDown", n, &mut t, 0),
            Some(Act::Select("d".into()))
        );
        assert_eq!(
            run(Some("d"), "ArrowUp", n, &mut t, 0),
            Some(Act::Select("a".into()))
        );
        assert_eq!(
            run(Some("a"), "End", n, &mut t, 0),
            Some(Act::Select("d".into()))
        );
        assert_eq!(run(Some("a"), "ArrowLeft", n, &mut t, 0), None);
    }

    #[test]
    fn keys_on_the_selected_tile() {
        let mut t = TypeAhead::default();
        let n = Mods::NONE;
        assert_eq!(run(Some("a"), "Enter", n, &mut t, 0), Some(Act::Activate));
        assert_eq!(run(Some("a"), "F2", n, &mut t, 0), Some(Act::Rename));
        assert_eq!(run(Some("a"), "Delete", n, &mut t, 0), Some(Act::Remove));
        assert_eq!(run(Some("a"), "Backspace", n, &mut t, 0), Some(Act::Remove));
        assert_eq!(run(Some("a"), "Backspace", Mods::CTRL, &mut t, 0), None);
        assert_eq!(run(Some("a"), "ContextMenu", n, &mut t, 0), Some(Act::Menu));
        assert_eq!(
            run(Some("a"), "F10", Mods::SHIFT, &mut t, 0),
            Some(Act::Menu)
        );
        assert_eq!(run(Some("a"), "F10", n, &mut t, 0), None);
        assert_eq!(run(Some("a"), "F5", n, &mut t, 0), Some(Act::Refresh));
        assert_eq!(run(None, "F5", n, &mut t, 0), Some(Act::Refresh));
        assert_eq!(run(None, "Enter", n, &mut t, 0), None);
    }

    #[test]
    fn chords_work_from_the_view() {
        let mut t = TypeAhead::default();
        let ctrl = Mods::CTRL;
        assert_eq!(run(Some("a"), "k", ctrl, &mut t, 0), Some(Act::Kill));
        assert_eq!(run(Some("a"), "i", ctrl, &mut t, 0), Some(Act::Edit));
        assert_eq!(run(Some("a"), "g", ctrl, &mut t, 0), Some(Act::Group));
        assert_eq!(run(None, "g", ctrl, &mut t, 0), None);
        assert_eq!(run(Some("a"), "2", ctrl, &mut t, 0), Some(Act::Account(1)));
        let cs = Mods {
            ctrl: true,
            shift: true,
            alt: false,
        };
        assert_eq!(run(None, "P", cs, &mut t, 0), Some(Act::Palette));
    }

    #[test]
    fn typing_a_name_jumps_and_resets_after_a_pause() {
        let mut t = TypeAhead::default();
        let n = Mods::NONE;
        assert_eq!(
            run(Some("a"), "g", n, &mut t, 0),
            Some(Act::Select("c".into()))
        );
        assert_eq!(
            run(Some("c"), "x", n, &mut t, 100),
            None,
            "'gx' matches nothing"
        );
        // 900 ms of silence: the buffer starts over
        assert_eq!(
            run(Some("c"), "b", n, &mut t, 1000),
            Some(Act::Select("b".into()))
        );
        assert_eq!(run(Some("c"), " ", n, &mut t, 1000), None);
    }
}
