//! THE CORNERS OF A REGULAR POLYGON AS THE SOLVER HOLDS THEM: each corner the one before it turned about the centre
//! by 360 deg / n, n the count the person gave - a number of the person alone, never the solver's. The one job owned
//! here: those rows, and the constraints of the figure they hold instead.
//!
//! The figure lays its corners on its circle (or its sides touching it) with every side equal to the first. Equal
//! chords of one circle may fold back on one another: a corner dragged through the centre folded a hexagon into a
//! zigzag of corners laid on one another, equal sides on the circle all the same, and it read as fewer sides.
//! Reported behaviour: a polygon dragged by a corner fell apart. The turns hold the count: n - 1 of them, two rows
//! each, and the first corner on its circle (the first side touching it) - 2n - 1 rows, the centre, the
//! radius and the turn left free, and no other polygon than the regular one solves them.

use std::collections::BTreeSet;

use qymcad_curve2::Winding;
use qymcad_doc::{
    ConstraintKind, ConstraintRec, EntityKind, FigureRec, FigureShape, Id, LinePoints, SketchPointRec, SketchRec,
};
use qymcad_math::Angle;
use qymcad_solver::sketch::{SketchProblem, SolverConstraint, Turning};

use super::{RowKey, driving, pk};

/// The corners of a polygon figure in order, the start of each side, and its centre.
struct Ring {
    corners: Vec<Id<SketchPointRec>>,
    centre: Id<SketchPointRec>,
}

/// The ring of `figure`, when it is a regular polygon of at least three sides whose sides, after its circle, are lines
/// running end to start round the ring; `None` for a figure a cut or a delete left otherwise, held by its own
/// constraints as they stand.
fn ring_of(sketch: &SketchRec, figure: &FigureRec) -> Option<Ring> {
    let FigureShape::Polygon(polygon) = &figure.shape else { return None };
    let centre = sketch.entities.get(polygon.circle)?.kind.round_centre()?;
    let sides: Vec<LinePoints> = figure
        .curves
        .iter()
        .filter(|curve| **curve != polygon.circle)
        .map(|curve| match sketch.entities.get(*curve).map(|e| &e.kind) {
            Some(EntityKind::Line(line)) => Some(*line),
            Some(
                EntityKind::Arc(_) | EntityKind::Circle { .. } | EntityKind::Ellipse { .. } | EntityKind::Spline { .. },
            )
            | None => None,
        })
        .collect::<Option<_>>()?;
    let closed = sides.iter().zip(sides.iter().cycle().skip(1)).all(|(side, next)| side.end == next.start);
    (sides.len() >= 3 && closed).then(|| Ring { corners: sides.iter().map(|side| side.start).collect(), centre })
}

/// The turn from one corner to the next of a ring of `count` corners running `way`.
fn turn(way: Winding, count: usize) -> Angle {
    let step = qymcad_curve2::polygon::RegularRing::step(count);
    match way {
        Winding::CounterClockwise => step,
        Winding::Clockwise => Angle::radians(-step.to_radians()),
    }
}

/// The way the corners of `ring` run as they stand ([`Winding::of_signed`] of the first two spokes).
fn way(sketch: &SketchRec, ring: &Ring) -> Winding {
    let at = |point: Id<SketchPointRec>| sketch.point_at(point);
    let Some(middle) = at(ring.centre) else { return Winding::CounterClockwise };
    let spoke = |k: usize| ring.corners.get(k).and_then(|corner| at(*corner)).map(|corner| corner - middle);
    let Some(first) = spoke(0) else { return Winding::CounterClockwise };
    let Some(second) = spoke(1) else { return Winding::CounterClockwise };
    Winding::of_signed(first.cross(second))
}

/// The rows of every regular polygon of `sketch`: each corner but the first the one before it turned by 360 deg / n.
pub(super) fn steps(sketch: &SketchRec, problem: &mut SketchProblem) {
    for figure in sketch.figures.iter() {
        let Some(ring) = ring_of(sketch, figure) else { continue };
        let turn = turn(way(sketch, &ring), ring.corners.len());
        for pair in ring.corners.windows(2) {
            let [from, to] = pair else { continue };
            let turning = Turning { centre: pk(ring.centre), from: pk(*from), to: pk(*to), turn };
            problem.constraints.push(driving(RowKey::PolygonStep.key(to.raw()), SolverConstraint::Turned(turning)));
        }
    }
}

/// THE CONSTRAINTS OF REGULAR POLYGONS THE TURNS HOLD INSTEAD: every side equal to the first, every corner but the
/// first on the circle, every side but the first touching it, and the two corners held equally far from the centre.
pub(super) fn stepped(sketch: &SketchRec) -> BTreeSet<Id<ConstraintRec>> {
    let mut out = BTreeSet::new();
    for figure in sketch.figures.iter() {
        let Some(ring) = ring_of(sketch, figure) else { continue };
        let first = ring.corners.first().copied();
        for own in figure.own.iter().filter_map(|c| sketch.constraints.get(*c)) {
            let replaced = matches!(own.kind, ConstraintKind::Equal { .. })
                || matches!(own.kind, ConstraintKind::PointOnCircle { point, .. } if Some(point) != first)
                || matches!(own.kind, ConstraintKind::Tangent { line, .. } if Some(line.start) != first);
            if replaced {
                out.insert(own.id);
            }
        }
    }
    out
}
