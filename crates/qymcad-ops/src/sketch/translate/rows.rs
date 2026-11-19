//! The rows of the solver a constraint of a sketch becomes: a constraint and a dimension as the solver takes them, a
//! measured row, and a curve a constraint refers to.

use super::{
    Angle, Closure, ConstraintKind, CurveRef, CurveVar, EntityKind, Length, LineKeys, Rim, RoundSize, SketchRec,
    SolverConstraint, SolverSpan, SolverTouch, SplineEnds, SplineNode, SplineVar, Touch, TouchPlaces, ak, along, ek,
    lk, pk, rim, winding,
};

/// The row of one kind of constraint, its value given where it measures. A midpoint of two points an arc runs
/// between, with no line between them, is the middle of that arc.
pub(in crate::sketch) fn solver_row(
    sketch: &SketchRec,
    kind: &ConstraintKind,
    value: Option<f64>,
) -> Option<SolverConstraint> {
    let length = || value.map(Length::mm);
    let angle = || value.map(Angle::degrees);
    let row = match kind {
        ConstraintKind::Diameter { .. }
        | ConstraintKind::DistancePL { .. }
        | ConstraintKind::EdgeDistance { .. }
        | ConstraintKind::CurveDistance { .. }
        | ConstraintKind::ArcLength { .. } => return measured_row(sketch, kind, value?),
        ConstraintKind::Fixed { .. } => return None,
        // the radius held as the circle stands, as a projected circle's radius is held as the body gives it
        ConstraintKind::FixedRadius { centre } => {
            let radius = sketch.entities.iter().find_map(|e| match &e.kind {
                EntityKind::Circle { centre: held, radius } if held == centre => Some(*radius),
                EntityKind::Circle { .. }
                | EntityKind::Line(_)
                | EntityKind::Arc(_)
                | EntityKind::Ellipse { .. }
                | EntityKind::Spline { .. } => None,
            })?;
            SolverConstraint::Radius { centre: pk(*centre), value: radius }
        }
        ConstraintKind::Horizontal { first, second } => {
            SolverConstraint::Horizontal(LineKeys { from: pk(*first), to: pk(*second) })
        }
        ConstraintKind::Vertical { first, second } => {
            SolverConstraint::Vertical(LineKeys { from: pk(*first), to: pk(*second) })
        }
        ConstraintKind::Orientation { side, turn } => SolverConstraint::Orientation { side: lk(*side), angle: *turn },
        ConstraintKind::Coincident { first, second } => {
            SolverConstraint::Coincident { first: pk(*first), second: pk(*second) }
        }
        ConstraintKind::Distance { first, second, axis } => SolverConstraint::Distance {
            between: LineKeys { from: pk(*first), to: pk(*second) },
            along: along(*axis),
            value: length()?,
        },
        ConstraintKind::Parallel { first, second } => {
            SolverConstraint::Parallel { first: lk(*first), second: lk(*second) }
        }
        ConstraintKind::Perpendicular { first, second } => {
            SolverConstraint::Perpendicular { first: lk(*first), second: lk(*second) }
        }
        ConstraintKind::Equal { first, second } => {
            SolverConstraint::EqualLength { first: lk(*first), second: lk(*second) }
        }
        ConstraintKind::Collinear { first, second } => {
            SolverConstraint::Collinear { first: lk(*first), second: lk(*second) }
        }
        ConstraintKind::Angle { from, vertex, to } => {
            SolverConstraint::Angle { vertex: pk(*vertex), first_arm: pk(*from), second_arm: pk(*to), value: angle()? }
        }
        ConstraintKind::Midpoint { point, of } => SolverConstraint::Midpoint { point: pk(*point), of: lk(*of) },
        ConstraintKind::MidpointOnArc { point, of } => {
            SolverConstraint::MidpointOnArc { point: pk(*point), of: ak(*of) }
        }
        ConstraintKind::Tangent { line, centre, .. } => {
            SolverConstraint::TangentLine { line: lk(*line), centre: pk(*centre) }
        }
        ConstraintKind::CircleTangent { first_centre, second_centre, touch } => SolverConstraint::TangentCircles {
            first: pk(*first_centre),
            second: pk(*second_centre),
            touch: match touch {
                Touch::External => SolverTouch::Outside,
                Touch::Internal => SolverTouch::Inside,
            },
        },
        ConstraintKind::Symmetric { first, second, axis } => {
            SolverConstraint::Symmetric { pair: LineKeys { from: pk(*first), to: pk(*second) }, axis: lk(*axis) }
        }
        ConstraintKind::PointOnLine { point, line } => {
            SolverConstraint::PointOnLine { point: pk(*point), line: lk(*line) }
        }
        ConstraintKind::EqualRadius { first_centre, second_centre } => {
            SolverConstraint::EqualRadius { first: pk(*first_centre), second: pk(*second_centre) }
        }
        ConstraintKind::PointOnCircle { point, centre } => {
            SolverConstraint::PointOnCircle { point: pk(*point), centre: pk(*centre) }
        }
        ConstraintKind::PointOnEllipse { point, ellipse } => {
            SolverConstraint::PointOnEllipse { point: pk(*point), ellipse: ek(*ellipse) }
        }
        ConstraintKind::PointOnCurve { point, curve } => {
            SolverConstraint::PointOnCurve { point: pk(*point), curve: curve_var(sketch, curve)? }
        }
        ConstraintKind::TangentCurves { first, second, near, at_end } => SolverConstraint::TangentCurves {
            first: curve_var(sketch, first)?,
            second: curve_var(sketch, second)?,
            near: near.map(|n| TouchPlaces { first: n.first, second: n.second }),
            at_end: at_end.map(pk),
        },
        ConstraintKind::Concentric { first_centre, second_centre } => {
            SolverConstraint::Concentric { first: pk(*first_centre), second: pk(*second_centre) }
        }
        ConstraintKind::AngleLines { first, second } => {
            SolverConstraint::AngleLines { first: lk(*first), second: lk(*second), value: angle()? }
        }
    };
    Some(row)
}

/// The row of a dimension measured to a circle, a line or a curve, its value given.
fn measured_row(sketch: &SketchRec, kind: &ConstraintKind, value: f64) -> Option<SolverConstraint> {
    let length = Length::mm(value);
    let row = match kind {
        ConstraintKind::Diameter { centre, size } => SolverConstraint::Radius {
            centre: pk(*centre),
            value: Length::mm(match size {
                RoundSize::Radius => value,
                RoundSize::Diameter => value / 2.0,
            }),
        },
        ConstraintKind::DistancePL { point, line, side } => SolverConstraint::DistanceToLine {
            point: pk(*point),
            line: lk(*line),
            value: Length::mm(side.sign() * value),
        },
        ConstraintKind::EdgeDistance { first, second } => SolverConstraint::EdgeDistance {
            first: Rim { centre: pk(first.centre), side: rim(first.side) },
            second: Rim { centre: pk(second.centre), side: rim(second.side) },
            value: length,
        },
        ConstraintKind::CurveDistance { from, to } => SolverConstraint::CurveDistance {
            from: curve_var(sketch, from)?,
            to: curve_var(sketch, to)?,
            value: length,
        },
        ConstraintKind::ArcLength { arc } => SolverConstraint::ArcLength { arc: ak(*arc), value: length },
        ConstraintKind::Fixed { .. }
        | ConstraintKind::FixedRadius { .. }
        | ConstraintKind::Horizontal { .. }
        | ConstraintKind::Vertical { .. }
        | ConstraintKind::Orientation { .. }
        | ConstraintKind::Coincident { .. }
        | ConstraintKind::Distance { .. }
        | ConstraintKind::Parallel { .. }
        | ConstraintKind::Perpendicular { .. }
        | ConstraintKind::Equal { .. }
        | ConstraintKind::Collinear { .. }
        | ConstraintKind::Angle { .. }
        | ConstraintKind::Midpoint { .. }
        | ConstraintKind::MidpointOnArc { .. }
        | ConstraintKind::Tangent { .. }
        | ConstraintKind::CircleTangent { .. }
        | ConstraintKind::Symmetric { .. }
        | ConstraintKind::PointOnLine { .. }
        | ConstraintKind::EqualRadius { .. }
        | ConstraintKind::PointOnCircle { .. }
        | ConstraintKind::PointOnEllipse { .. }
        | ConstraintKind::PointOnCurve { .. }
        | ConstraintKind::TangentCurves { .. }
        | ConstraintKind::Concentric { .. }
        | ConstraintKind::AngleLines { .. } => return None,
    };
    Some(row)
}

/// A curve a constraint refers to, as the solver takes it.
pub(in crate::sketch) fn curve_var(sketch: &SketchRec, curve: &CurveRef) -> Option<CurveVar> {
    Some(match curve {
        CurveRef::Point { point } => CurveVar::Point { point: pk(*point) },
        CurveRef::Line(line) => CurveVar::Line(lk(*line)),
        CurveRef::Round { centre } => CurveVar::Circle { centre: pk(*centre) },
        CurveRef::Arc(arc) => CurveVar::Arc(ak(*arc)),
        CurveRef::Oval { ellipse, span } => CurveVar::Ellipse {
            ellipse: ek(*ellipse),
            span: span.map(|s| SolverSpan { from: pk(s.from), to: pk(s.to), winding: winding(s.turning) }),
        },
        CurveRef::Spline { curve } => {
            let entity = sketch.entities.get(*curve)?;
            let EntityKind::Spline { nodes, ends } = &entity.kind else {
                return None;
            };
            CurveVar::Spline(SplineVar {
                nodes: nodes.iter().map(|n| pk(n.point)).collect(),
                handles: nodes.iter().map(SplineNode::tangents).collect(),
                closure: match ends {
                    SplineEnds::Open => Closure::Open,
                    SplineEnds::Closed => Closure::Closed,
                },
            })
        }
    })
}
