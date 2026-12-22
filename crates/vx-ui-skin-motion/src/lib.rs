//! Pure motion and pose code of the CPU skin figure: pose timing, look springs, gesture timing, bone matrices and the
//! skin-swap crossfade. Nothing here draws; `vx-ui-skin` drives these from its renderer.
pub mod look;
pub mod matrix;
pub mod motion;
pub mod swap;
