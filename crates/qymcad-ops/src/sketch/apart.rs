//! Where a distance to a curve of a sketch is measured. The one job owned here: the two places a curve distance
//! dimension stands between, as the sketch solver measures them ([`distance_ends`], [`least_apart`]), read off the
//! sketch as it stands, so the line drawn is the distance held, the value a field offers before the dimension is laid
//! is the value the solve then holds, and no reader finds nearest places of its own.

use qymcad_curve2::{Curve, Segment2};
use qymcad_doc::{ConstraintKind, CurveRef, Evaluation, SketchPointRec, SketchRec};
use qymcad_solver::sketch::{CurvesApart, DistanceSide, Fixedness, PointVar, SidesApart, distance_ends, least_apart};

use super::translate::{curve_var, pk, sketch_problem};

/// THE PLACES A CURVE DISTANCE IS MEASURED BETWEEN in `sketch` as its points stand, the first on what it is measured
/// from: the nearest places, or where two curves run the same way. `None` for any other kind, a curve the sketch no
/// longer holds, or curves the solver finds no places on.
#[must_use]
pub fn curve_distance_places(sketch: &SketchRec, evaluation: &Evaluation, kind: &ConstraintKind) -> Option<Segment2> {
    let ConstraintKind::CurveDistance { from, to } = kind else { return None };
    let curves = CurvesApart { from: curve_var(sketch, from)?, to: curve_var(sketch, to)? };
    let ends = distance_ends(&sketch_problem(sketch, evaluation), &curves)?;
    Some(Segment2 { from: ends.from, to: ends.to })
}

/// What a least distance in a sketch is measured from or to.
#[derive(Clone, Copy, Debug)]
pub enum ApartSide<'c> {
    /// A point or a curve of the sketch.
    Sketch(&'c CurveRef),
    /// A curve standing where it is drawn in the sketch: the curve a body edge lays.
    Drawn(&'c Curve),
}

/// The two sides a least distance in a sketch is measured between.
#[derive(Clone, Copy, Debug)]
pub struct SketchApart<'c> {
    /// What it is measured from.
    pub from: ApartSide<'c>,
    /// What it is measured to.
    pub to: ApartSide<'c>,
}

/// THE LEAST DISTANCE IN A SKETCH between two points or curves as they stand, as the solver holds a curve distance:
/// what the dimension tool offers before anything is typed, so laying the dimension untouched moves nothing. `made`
/// are points a step will make, read as points of the sketch. `None` for a curve the sketch no longer holds, a body
/// edge laying a spline, or sides the solver finds no places on.
#[must_use]
pub fn least_distance(sketch: &SketchRec, made: &[SketchPointRec], sides: SketchApart<'_>) -> Option<f64> {
    // the least distance reads the points and the radii alone: no value of a dimension is needed
    let mut problem = sketch_problem(sketch, &Evaluation::default());
    problem.points.extend(made.iter().map(|p| PointVar { key: pk(p.id), at: p.at, fixed: Fixedness::Fixed }));
    let side = |side: ApartSide<'_>| match side {
        ApartSide::Sketch(curve) => curve_var(sketch, curve).map(DistanceSide::Var),
        ApartSide::Drawn(curve) => Some(DistanceSide::Drawn(curve.clone())),
    };
    let ends = least_apart(&problem, &SidesApart { from: side(sides.from)?, to: side(sides.to)? })?;
    Some(ends.from.distance(ends.to))
}
