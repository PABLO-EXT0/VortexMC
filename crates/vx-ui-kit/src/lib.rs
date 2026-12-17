//! The widget kit of the VortexMC native UI (`kit`) and the pure logic of its call and dialog layouts. Split from vx-ui,
//! which re-exports each module under its old path.

// Pixel and colour loops index channels by position on purpose (same shape as the JS they are tested against).
#![allow(
    clippy::needless_range_loop,
    clippy::chunks_exact_to_as_chunks,
    clippy::type_complexity
)]

pub mod kit;
pub mod layout_calls;
pub mod layout_dialogs;
