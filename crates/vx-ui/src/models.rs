//! Lists on screen are updated in place: only the items that changed notify (and repaint), and an item that stays keeps its
//! elements, so hover, focus and scroll state survive a redraw. Setting a property to the model it already holds does nothing,
//! so `d.set_x(sync(d.get_x(), ..))` is the whole update.

use slint::{Model, ModelRc, VecModel};

/// Write `new` into `old`. `same`: nothing to change. `key`: the same item in a new state, updated where it is; another item
/// gets new elements. A window that slid (scrolling) drops what left and inserts what arrived.
pub fn sync<T: Clone + 'static>(
    old: ModelRc<T>,
    new: Vec<T>,
    same: impl Fn(&T, &T) -> bool,
    key: impl Fn(&T, &T) -> bool,
) -> ModelRc<T> {
    let Some(v) = old.as_any().downcast_ref::<VecModel<T>>() else {
        return ModelRc::new(VecModel::from(new));
    };
    let at = |i: usize| v.row_data(i);
    if let Some(first) = new.first() {
        if let Some(k) = (0..v.row_count()).find(|&i| at(i).is_some_and(|o| key(&o, first))) {
            for _ in 0..k {
                v.remove(0);
            }
        } else if let Some(head) = at(0) {
            if let Some(j) = new.iter().position(|n| key(&head, n)) {
                for (i, n) in new[..j].iter().enumerate() {
                    v.insert(i, n.clone());
                }
            }
        }
    }
    let len = new.len();
    for (i, n) in new.into_iter().enumerate() {
        match at(i) {
            Some(o) if same(&o, &n) => {}
            Some(o) if key(&o, &n) => v.set_row_data(i, n),
            Some(_) => {
                v.remove(i);
                v.insert(i, n);
            }
            None => v.push(n),
        }
    }
    while v.row_count() > len {
        v.remove(len);
    }
    old
}

/// `sync` for a flat list whose items are told apart by their place (chips, tabs, buttons, options).
pub fn put<T: Clone + PartialEq + 'static>(old: ModelRc<T>, new: Vec<T>) -> ModelRc<T> {
    sync(old, new, |a, b| a == b, |_, _| true)
}

/// Equal item by item (a `ModelRc` itself compares by identity).
pub fn equal<T: Clone + 'static>(
    a: &ModelRc<T>,
    b: &ModelRc<T>,
    eq: impl Fn(&T, &T) -> bool,
) -> bool {
    a.row_count() == b.row_count() && a.iter().zip(b.iter()).all(|(x, y)| eq(&x, &y))
}

/// New elements for the items `hit` picks. A tick box or switch writes its own state when pressed, which cuts it off from
/// the model: rebuilding it right after the press puts it back on what the model says.
pub fn renew<T: Clone + 'static>(m: &ModelRc<T>, hit: impl Fn(&T) -> bool) {
    let Some(v) = m.as_any().downcast_ref::<VecModel<T>>() else {
        return;
    };
    for i in 0..v.row_count() {
        if v.row_data(i).is_some_and(|x| hit(&x)) {
            let x = v.remove(i);
            v.insert(i, x);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn items(m: &ModelRc<(u8, u8)>) -> Vec<(u8, u8)> {
        m.iter().collect()
    }

    #[test]
    fn sync_keeps_the_model_through_a_slide_a_change_and_a_shorter_list() {
        let by_id = |a: &(u8, u8), b: &(u8, u8)| a.0 == b.0;
        let first = sync(
            ModelRc::default(),
            vec![(1, 0), (2, 0), (3, 0)],
            |a, b| a == b,
            by_id,
        );
        for new in [
            vec![(2, 0), (3, 0), (4, 0)], // scrolled down
            vec![(1, 0), (2, 0), (3, 0)], // and back
            vec![(1, 0), (2, 7)],         // changed, shorter
            vec![(9, 0), (8, 0), (7, 0)], // all different
            vec![],
        ] {
            let m = sync(first.clone(), new.clone(), |a, b| a == b, by_id);
            assert!(m == first, "the model on screen is kept");
            assert_eq!(items(&m), new);
        }
    }
}
