//! The Servers page glue: fills `ServersState` from the bridge (vx-ui-servers) and answers its callbacks.
//! vx-ui-pages calls `attach` once at startup and hands it the route registrar, so this crate needs no
//! knowledge of the other pages.

mod page;

pub use page::attach;
