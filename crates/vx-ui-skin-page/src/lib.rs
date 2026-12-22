//! The Skin page glue: fills `SkinState` from the bridge (vx-ui-skin) and answers its callbacks.
//! vx-ui-pages calls `attach` once at startup and hands it the route registrar, so this crate needs no
//! knowledge of the other pages.

mod skin;

pub(crate) use vx_ui_core::{model, route};
pub(crate) use vx_ui_skin::tour;

pub use skin::attach;
