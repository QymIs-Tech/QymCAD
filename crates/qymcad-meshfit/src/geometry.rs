//! The small geometry every phase of the recognition shares: counts as numbers, the frame across an axis, angles
//! about it, the one test of two axes being one, means and spreads.

use qymcad_math::{Angle, AxisLine, Box3, Frame3, Plane, Point3, Unit3, Vec3};
use qymcad_value::{CellSide, grid_cell, real};

/// Two axes closer than this in direction are one axis: 0.2 deg, twice what a fitted axis is off on the meshes a CAD
/// program writes. The one threshold of "the same axis" in this crate: the axes cylinders share, the families of an
/// axis, and the axis two surfaces turn about where an edge between them is a circle.
pub(crate) const SAME_AXIS: Angle = Angle::radians(0.0035);

/// The whole number at or under `value`, as a count; zero for a negative value or one that is not finite.
pub(crate) fn floor_count(value: f64) -> usize {
    grid_cell(value, CellSide::UNIT).and_then(|whole| usize::try_from(whole).ok()).unwrap_or(0)
}

/// The whole number nearest `value`, as a count (see [`floor_count`]).
pub(crate) fn round_count(value: f64) -> usize {
    floor_count(value + 0.5)
}

/// The whole number at or over `value`, as a count (see [`floor_count`]).
pub(crate) fn ceil_count(value: f64) -> usize {
    let below = floor_count(value);
    if real(below) < value { below + 1 } else { below }
}

/// Two directions square to an axis and to each other, the second the axis turned a quarter turn past the first:
/// an angle about the axis is measured from `x` towards `y`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Across {
    pub(crate) x: Unit3,
    pub(crate) y: Unit3,
}

/// The two directions across `axis`, by the program's one rule for the axes of a plane ([`Frame3::from_normal`]).
pub(crate) fn across(axis: Unit3) -> Across {
    let frame = Frame3::from_normal(Plane { origin: Point3::ORIGIN, normal: axis }, Angle::ZERO);
    Across { x: frame.x, y: frame.y }
}

impl Across {
    /// The angle of `d` about the axis, from `x` towards `y`, in (-pi, pi].
    pub(crate) fn angle(self, d: Vec3) -> f64 {
        d.dot(self.y.get()).atan2(d.dot(self.x.get()))
    }
}

/// The part of `d` square to `axis`.
pub(crate) fn radial(d: Vec3, axis: Unit3) -> Vec3 {
    d - axis.get() * d.dot(axis.get())
}

/// Two axes compared by [`same_axis`].
#[derive(Clone, Copy, Debug)]
pub(crate) struct AxisPair {
    pub(crate) first: AxisLine,
    pub(crate) other: AxisLine,
}

/// THE ONE TEST OF TWO AXES BEING ONE: their directions within [`SAME_AXIS`] (either way round) and a point of
/// `other` within `apart` of the line of `first`.
pub(crate) fn same_axis(axes: AxisPair, apart: f64) -> bool {
    let AxisPair { first, other } = axes;
    first.direction.get().cross(other.direction.get()).length() < SAME_AXIS.sin()
        && first.distance(other.origin) < apart
}

/// The diagonal of the box of the points: the size a first fit is judged against.
pub(crate) fn span(points: &[Point3]) -> f64 {
    Box3::of_points(points.iter().copied()).diagonal()
}

/// A point seen in the cut through an axis.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Profile {
    /// The height along an axis.
    pub(crate) height: f64,
    /// The distance from it.
    pub(crate) reach: f64,
}

/// Every point as its height along `axis` and its distance from it: the cut through the axis, where a surface of
/// revolution is a curve.
pub(crate) fn profile(points: &[Point3], axis: AxisLine) -> Vec<Profile> {
    points
        .iter()
        .map(|p| {
            let d = *p - axis.origin;
            Profile { height: d.dot(axis.direction.get()), reach: radial(d, axis.direction).length() }
        })
        .collect()
}
