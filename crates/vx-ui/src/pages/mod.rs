//! Pages of phase U6: Discover, Modpacks (flows), Packs and shaders, Trash, the Import wizard and the shared content
//! cards. Each page is a headless controller (state machine plus view model) over the three seams of `port`; the Slint
//! views (`ui/u6.slint`, `u6view`) only draw what these produce.

pub mod content;
pub mod discover;
pub mod import;
pub mod install;
pub mod modpacks;
pub mod packs;
pub mod port;
pub mod removal;
pub mod review;
pub mod transfer;
pub mod trash;
