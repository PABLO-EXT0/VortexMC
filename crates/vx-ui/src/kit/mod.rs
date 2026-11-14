//! Widget kit (U2), headless logic first: the pure parts of vortexmc/ui/js/components ported with their tests.
//! Drawing widgets (Slint, `ui/kit.slint`) and the gallery sit on top of these; nothing here depends on the GUI.

pub mod controls;
pub mod dialog;
pub mod dropzone;
pub mod float;
pub mod format;
pub mod matching;
pub mod menu;
pub mod notify;
pub mod play;
pub mod shortcuts;
pub mod signal;
pub mod tasks;
pub mod vlist;
