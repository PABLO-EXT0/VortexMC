//! Small damped springs used by the CPU skin figure's idle pose.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Spring {
    pub k: f64,
    pub c: f64,
    pub m: f64,
}
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct SpringState {
    pub x: f64,
    pub v: f64,
}
/// Integrate a damped spring with bounded substeps.
pub fn step_spring(st: &mut SpringState, target: f64, dt: f64, s: Spring) {
    let mut left = dt.min(0.25);
    while left > 0.0 {
        let h = left.min(1.0 / 120.0);
        let a = (-s.k * (st.x - target) - s.c * st.v) / s.m;
        st.v += a * h;
        st.x += st.v * h;
        left -= h;
    }
}
