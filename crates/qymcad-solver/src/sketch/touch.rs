//! Where two curves of a sketch touch, and between which two points a least distance is drawn: the places the
//! constraints on curves read, given to the document so a touching keeps its place from solve to solve and a
//! dimension is drawn where it measures.

use super::curves::{least_ends, touch_places};
use super::layout::{Layout, Now};
use super::{
    ArcKeys, CurvePair, CurveVar, CurvesApart, DistanceEnds, EllipseKeys, EllipseSpan, Fixedness, LineKeys, PointKey,
    PointVar, RadiusVar, SketchProblem, TouchPlaces,
};
use qymcad_curve2::{Curve, Segment2, Sweep, Winding};
use qymcad_math::{Angle, Length, Point2};

/// Where the two curves of `pair` touch, or would, with the points and radii of `problem` where they stand: a place
/// along each, of several the nearest to [`CurvePair::near`]. `None` where they run the same way nowhere.
#[must_use]
pub fn touching_places(problem: &SketchProblem, pair: &CurvePair) -> Option<TouchPlaces> {
    let laid = Layout::of(&problem.points, &problem.radii);
    touch_places(&Now { layout: &laid.layout, x: &laid.start }, pair)
}

/// The two ends of the least distance between [`CurvesApart::from`] and [`CurvesApart::to`], the first on `from`.
#[must_use]
pub fn distance_ends(problem: &SketchProblem, curves: &CurvesApart) -> Option<DistanceEnds> {
    let laid = Layout::of(&problem.points, &problem.radii);
    least_ends(&Now { layout: &laid.layout, x: &laid.start }, curves)
}

/// What a least distance is measured from or to: a point or a curve of the problem, or a curve drawn apart from it
/// (the curve a body edge lays in a sketch), read where it is drawn.
#[derive(Clone, Debug, PartialEq)]
pub enum DistanceSide {
    /// A point or a curve of the problem.
    Var(CurveVar),
    /// A curve standing where it is drawn. A spline given by its poles is read by nothing: the solver draws a spline
    /// through its nodes only.
    Drawn(Curve),
}

/// The two sides a least distance is measured between.
#[derive(Clone, Debug, PartialEq)]
pub struct SidesApart {
    /// What it is measured from.
    pub from: DistanceSide,
    /// What it is measured to.
    pub to: DistanceSide,
}

/// The two ends of the least distance between [`SidesApart::from`] and [`SidesApart::to`], the first on `from`, as
/// [`distance_ends`] measures it: a drawn curve is laid into a copy of the points and radii of `problem` under keys of
/// its own, so a value offered before a dimension is laid and the distance the solve then holds are one formula.
/// `None` where a side is a drawn spline or the solver finds no places.
#[must_use]
pub fn least_apart(problem: &SketchProblem, sides: &SidesApart) -> Option<DistanceEnds> {
    let mut laid =
        SketchProblem { points: problem.points.clone(), radii: problem.radii.clone(), constraints: Vec::new() };
    let from = side_var(&mut laid, &sides.from)?;
    let to = side_var(&mut laid, &sides.to)?;
    distance_ends(&laid, &CurvesApart { from, to })
}

/// The variable of a side, a drawn curve laid into `problem` under fresh keys.
fn side_var(problem: &mut SketchProblem, side: &DistanceSide) -> Option<CurveVar> {
    match side {
        DistanceSide::Var(var) => Some(var.clone()),
        DistanceSide::Drawn(curve) => drawn_var(problem, curve),
    }
}

/// A drawn curve as variables of `problem`: its points fixed under keys past every key it holds.
fn drawn_var(problem: &mut SketchProblem, curve: &Curve) -> Option<CurveVar> {
    let mut point = |at: Point2| {
        // the lowest key no point holds: the ids of points a step will make are counted down from the top of the range
        let raw = (0..u64::MAX).find(|raw| problem.points.iter().all(|p| p.key.raw != *raw)).unwrap_or(u64::MAX);
        let key = PointKey { raw };
        problem.points.push(PointVar { key, at, fixed: Fixedness::Fixed });
        key
    };
    Some(match curve {
        Curve::Line(Segment2 { from, to }) => CurveVar::Line(LineKeys { from: point(*from), to: point(*to) }),
        Curve::Round(arc) => {
            let centre = point(arc.centre);
            let var = match (arc.sweep, curve.ends()) {
                (Sweep::Part(turn), Some(ends)) => CurveVar::Arc(ArcKeys {
                    centre,
                    start: point(ends.start),
                    end: point(ends.end),
                    winding: winding_of(turn),
                }),
                (Sweep::Whole, _) | (Sweep::Part(_), None) => CurveVar::Circle { centre },
            };
            problem.radii.push(RadiusVar { centre, value: Length::mm(arc.radius) });
            var
        }
        Curve::Oval(oval) => {
            let ellipse = EllipseKeys {
                centre: point(oval.centre),
                major: point(oval.centre + oval.major),
                minor: point(oval.centre + oval.minor),
            };
            let span = match (oval.sweep, curve.ends()) {
                (Sweep::Part(turn), Some(ends)) => {
                    Some(EllipseSpan { from: point(ends.start), to: point(ends.end), winding: winding_of(turn) })
                }
                (Sweep::Whole, _) | (Sweep::Part(_), None) => None,
            };
            CurveVar::Ellipse { ellipse, span }
        }
        Curve::Spline(_) => return None,
    })
}

/// The way a sweep runs: a positive one counter-clockwise.
fn winding_of(turn: Angle) -> Winding {
    if turn.to_radians() >= 0.0 { Winding::CounterClockwise } else { Winding::Clockwise }
}
