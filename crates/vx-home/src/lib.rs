//! Launcher-level services: the self-updater, release notes, onboarding, data folder.

pub mod appearance;
mod appearance_util;
pub mod apply;
pub mod changelog;
pub mod data_folder;
pub mod fetch;
pub mod home_media;
pub mod manifest;
pub mod onboarding;
pub mod release_notes;
pub mod startup_log;
pub mod updater;
