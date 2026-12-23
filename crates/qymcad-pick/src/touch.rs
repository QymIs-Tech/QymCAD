//! Where a line drawn from a point touches a curve. The one job owned here: the place a straight from a given point
//! runs along a curve near the pointer, which the snap offers before every vertex while a line is drawn.

use qymcad_curve2::Curve;
use qymcad_math::{Point2, tol};

/// How many Newton steps settle the place: each about doubles the correct digits, so a start that has not settled in
/// thirty has no touch near it.
const TOUCH_STEPS: u32 = 30;

/// A slope of the lean under this (in millimetres per unit of the parameter range) is flat: the Newton step would leap
/// off the curve.
const FLAT_SLOPE: f64 = 1e-15;

/// A Newton step under this share of the parameter range has settled.
const SETTLED: f64 = 1e-14;

/// What a touch is asked: where the line is drawn from and where along the curve the pointer is.
#[derive(Clone, Copy, Debug)]
pub(crate) struct TouchAsk {
    /// The start of the line being drawn.
    pub(crate) from: Point2,
    /// The parameter of the place of the curve nearest the pointer: the touch looked for is the one near it.
    pub(crate) start: f64,
}

/// The place where the straight from `ask.from` runs along `curve`, found by Newton's steps on the lean of the
/// straight from the curve's tangent, from the place of the curve nearest the pointer; `None` where there is none
/// there, or where it stands on the start itself. Reported behaviour: on a closed spline the place a line from above
/// touched it stood 1.2 mm from a node, and the node 7 px from the pointer took the end of the line.
pub(crate) fn touch_from(curve: &Curve, ask: TouchAsk) -> Option<Point2> {
    let range = curve.range();
    let run = range.to - range.from;
    if run.abs() <= tol::DIRECTION {
        return None;
    }
    let mut t = ask.start;
    for _ in 0..TOUCH_STEPS {
        let lean = lean_at(curve, LeanAsk { from: ask.from, t })?;
        if lean.slope.abs() < FLAT_SLOPE {
            return None;
        }
        let next = curve.held(t - lean.off / lean.slope);
        let settled = (next - t).abs() < SETTLED * run.abs();
        t = next;
        if settled {
            break;
        }
    }
    let at = curve.at(t);
    let touches = lean_at(curve, LeanAsk { from: ask.from, t })?.off.abs() <= tol::SAME_POINT.mm
        && at.distance(ask.from) > tol::SAME_POINT.mm;
    touches.then_some(at)
}

/// Where the lean of the straight from a point is read: the point and the parameter of the curve.
#[derive(Clone, Copy, Debug)]
struct LeanAsk {
    from: Point2,
    t: f64,
}

/// The lean of the straight from a point off the curve's tangent at a place, and its slope by the parameter.
#[derive(Clone, Copy, Debug)]
struct Lean {
    /// How far the point of the curve stands off the straight from the point along the tangent there, signed.
    off: f64,
    /// Its derivative by the parameter.
    slope: f64,
}

/// The lean at `ask.t` with its exact slope: the lean is `(c - from) x w` with `w` the unit tangent; its derivative is
/// `(c - from) x w'`, the term `c' x w` being zero, and `w'` is the part of the second derivative square to the
/// first, over the speed. `None` where the curve stands still.
fn lean_at(curve: &Curve, ask: LeanAsk) -> Option<Lean> {
    let velocity = curve.velocity(ask.t);
    let speed = velocity.length();
    let way = velocity.unit()?.get();
    let acceleration = curve.acceleration(ask.t);
    let turning = (acceleration - way * acceleration.dot(way)) * (1.0 / speed);
    let started = curve.at(ask.t) - ask.from;
    Some(Lean { off: started.cross(way), slope: started.cross(turning) })
}

#[cfg(test)]
mod tests;
