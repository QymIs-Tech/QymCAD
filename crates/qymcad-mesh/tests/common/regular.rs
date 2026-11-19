//! The regular polygon the checks of a triangulation and of a section measure against.

/// The area of the regular polygon of `count` corners on a circle of `radius`.
pub(crate) fn polygon_area(radius: f64, count: u32) -> f64 {
    0.5 * f64::from(count) * radius * radius * (core::f64::consts::TAU / f64::from(count)).sin()
}
