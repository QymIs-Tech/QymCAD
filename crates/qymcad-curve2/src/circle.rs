//! THE CIRCLE THROUGH THREE POINTS of the plane: what an arc or a circle drawn by three points is laid on, and the
//! circle an arc keeps when its middle is dragged and its ends stand still. The one job owned here: that circle.

use qymcad_math::{Point2, Vec2, tol};

/// A circle of the plane by its centre and radius.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Circle2 {
    /// The centre.
    pub centre: Point2,
    /// The radius.
    pub radius: f64,
}

/// Three points a circle runs through.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ThreePoints {
    /// The first.
    pub first: Point2,
    /// The second.
    pub second: Point2,
    /// The third.
    pub third: Point2,
}

/// The circle through three points; `None` when they lie on one line (judged by [`tol::DIRECTION`] on the cross of
/// the two chords from the first, scaled by their lengths).
#[must_use]
pub fn circle_through(three: ThreePoints) -> Option<Circle2> {
    let ThreePoints { first: a, second: b, third: c } = three;
    let ab = b - a;
    let ac = c - a;
    let d = 2.0 * ab.cross(ac);
    if d.abs() <= tol::DIRECTION * ab.length().max(1.0) * ac.length().max(1.0) {
        return None;
    }
    let ab2 = ab.dot(ab);
    let ac2 = ac.dot(ac);
    let off = Vec2 { x: (ac.y * ab2 - ab.y * ac2) / d, y: (ab.x * ac2 - ac.x * ab2) / d };
    Some(Circle2 { centre: a + off, radius: off.length() })
}
