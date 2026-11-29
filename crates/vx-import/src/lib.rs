#![recursion_limit = "512"]
//! VortexMC import (phase 8): other launchers' instances (official `.minecraft`, Prism, MultiMC, PolyMC, SKLauncher,
//! TLauncher, Crit, Lunar, FastClient), the instance zip, the review gate and the archive safety rules.
//!
//! The review contract: finding and reviewing only read. A review stores a plan in memory; the instances folder is
//! untouched until `install` is called with `confirmed` (folders) or for the exact reviewed handle (zips), and a failure
//! or cancel afterwards removes the unfinished instance again.

pub mod bridge;
pub mod detect;
pub mod files;
pub mod formats;
pub mod identify;
pub mod importers;
pub mod launchers;
pub mod run;
pub mod sources;
pub mod tree;
pub mod zipimport;
