//! The Trash page: the deleted items and worlds the bridge keeps (`list_trash`, `list_world_trash`), with restore and
//! delete for good. Slint shows `TrashState`; this crate fills it from the bridge and answers its callbacks.

pub const ROUTE_ID: &str = "trash";
pub const ROUTE_TITLE: &str = "Trash";

mod model;
mod page;

pub use page::attach;
