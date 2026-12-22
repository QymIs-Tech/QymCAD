//! THE CIRCLES POINTS OF THE PLANE NAME: the one through three points - what an arc or a circle drawn by three points
//! is laid on, and the circle an arc keeps when its middle is dragged and its ends stand still - and the least one
//! that holds any number of them. The one job owned here: those two circles.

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

/// THE LEAST CIRCLE THAT HOLDS `points`: the thinnest round bar a shape seen along its axis is cut from. `None` for no
/// point of numbers.
///
/// It is the least circle of the few points it runs through: the farthest point outside the circle so far joins them,
/// and the circle grows until none is outside. Every step grows it, so no set of points comes twice.
#[must_use]
pub fn circle_round(points: &[Point2]) -> Option<Circle2> {
    let far_from = |centre: Point2| {
        let apart = points.iter().filter(|at| at.is_finite()).map(|at| Far { at: *at, off: at.distance(centre) });
        apart.max_by(|a, b| a.off.total_cmp(&b.off))
    };
    let first = points.iter().copied().find(|at| at.is_finite())?;
    let mut circle = Circle2 { centre: first, radius: 0.0 };
    let mut on = vec![first];
    while let Some(far) = far_from(circle.centre).filter(|far| far.off > circle.radius) {
        on.push(far.at);
        let Some(grown) = least_of(&on).filter(|grown| grown.radius > circle.radius) else { break };
        circle = grown;
        // the points inside it hold nothing any more
        on.retain(|at| at.distance(circle.centre) >= circle.radius - tol::SAME_POINT.mm);
    }
    // to the farthest of the points, so the rounding of the circle leaves none outside
    let radius = far_from(circle.centre)?.off;
    Some(Circle2 { radius, ..circle })
}

/// A point and how far it stands from a centre.
#[derive(Clone, Copy)]
struct Far {
    at: Point2,
    off: f64,
}

/// The least of the circles across two of `points` and through three of them that holds them all: `points` are the few
/// a circle runs through and the one outside it.
fn least_of(points: &[Point2]) -> Option<Circle2> {
    let mut circles = Vec::new();
    for (i, first) in points.iter().copied().enumerate() {
        for (j, second) in points.iter().copied().enumerate().skip(i + 1) {
            circles.push(Circle2 { centre: first.lerp(second, 0.5), radius: first.distance(second) / 2.0 });
            let through = |third| circle_through(ThreePoints { first, second, third });
            circles.extend(points.iter().copied().skip(j + 1).filter_map(through));
        }
    }
    let holds =
        |circle: &Circle2| points.iter().all(|at| at.distance(circle.centre) <= circle.radius + tol::SAME_POINT.mm);
    circles.into_iter().filter(holds).min_by(|a, b| a.radius.total_cmp(&b.radius))
}
