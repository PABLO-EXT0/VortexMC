//! Widget kit (U2), headless logic first: the pure parts of the old webview components, ported with their tests.
//! Drawing widgets (Slint, `ui/kit.slint`) and the gallery sit on top of these; nothing here depends on the GUI.

pub mod calls;
pub mod colorpicker;
pub mod controls;
pub mod dialog;
pub mod dropzone;
pub mod fastlist;
pub mod float;
pub mod format;
pub mod instance_icon;
pub mod lazy;
pub mod lightbox;
pub mod markdown;
pub mod matching;
pub mod menu;
pub mod notify;
pub mod palette;
pub mod play;
pub mod shortcuts;
pub mod signal;
pub mod sound;
pub mod stat;
pub mod states;
pub mod tasks;
pub mod ui;
pub mod vlist;
pub mod world_row;
