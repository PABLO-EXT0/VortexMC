//! The Servers page (hosted Minecraft servers). Plain Rust: the view model (`model`), the add-on rows (`addons`),
//! the form checks (`form`), the poll sequencing (`poll`) and the bridge calls (`glue`). The page binding that puts
//! these on Slint globals lives in vx-ui-pages (`servers.rs`). Bridge names are the `server_*` methods of vx-server.

pub mod addons;
pub mod fixture;
pub mod form;
pub mod glue;
pub mod model;
pub mod poll;

pub use addons::{AddonRow, SearchHit, VersionRow};
pub use form::{CreateForm, FieldError, SettingsForm};
pub use model::{Kind, KindOption, ServerRow, State};
pub use poll::{ConsoleBuffer, ConsoleCursor, Latest};

/// How often the console is read while its tab is open.
pub const CONSOLE_POLL_MS: u64 = 500;
/// How often the status of a live server is read.
pub const STATUS_POLL_MS: u64 = 2000;
