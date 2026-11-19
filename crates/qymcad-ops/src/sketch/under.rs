//! The edges of the bodies under a drawing taken into the sketch ([`crate::DrawShape::under`]): an end of a line, a
//! corner of a rectangle drawn by two corners or by its centre, and the centre of a circle drawn by its centre, put on a
//! grey edge of the body the sketch stands on, take that edge in first, as construction that follows its body
//! ([`super::project::project_edge`]), and the point put there is held to it: coincident with its end, on it along it.
//! What is drawn then moves with the body. The released drawing tools took the same places in (`auto_project_under`);
//! a corner of a rectangle by three points, the nodes of a spline and the clicks of the other shapes take nothing.
//!
//! An edge taken in already (a projection of the same edge stands in the sketch) is not taken again: the point is held
//! to the curve it laid. An edge the derived data cannot lay is passed over, and the point is drawn held by nothing, as
//! a click on the empty sheet.

use qymcad_doc::{ConstraintKind, EntityRec, Id, ProjectionSource};
use qymcad_math::{Length, Point2};

use super::draw::{Laid, point_on};
use super::geometry::ends_of;
use super::project::project_edge;
use super::work::Work;
use crate::{CircleBy, DerivedFacts, DrawShape, EdgeUnder, LineBy, RectBy, Shape, Spot};

/// How near the end of an edge a place on it stands to be that end: the snap puts a click within its reach of an end
/// onto the end, read off the polyline the sheet shows, and the vertex of a body stands within its tolerance (1e-7 mm
/// for a block) of the end of the curve laid from the edge.
const AT_THE_END: Length = Length::mm(1e-3);

/// An edge taken in: the curve it laid, and the place a point was put on it.
pub(super) struct TakenIn {
    /// The curve of the sketch the edge stands as.
    curve: Id<EntityRec>,
    /// Where the click landed on it.
    at: Point2,
}

/// The places of a shape that take the edge under them in: the points the shape puts where it was clicked.
fn takes_in(shape: &Shape) -> Vec<Point2> {
    let at = |spot: &Spot| match spot {
        Spot::At(place) => Some(*place),
        Spot::On(_) => None,
    };
    match shape {
        Shape::Line(LineBy { from, to }) => at(from).into_iter().chain(at(to)).collect(),
        Shape::Rect(RectBy::Corners { first, opposite }) => at(first).into_iter().chain([*opposite]).collect(),
        Shape::Rect(RectBy::Centre { centre, corner }) => at(centre).into_iter().chain([*corner]).collect(),
        Shape::Circle(CircleBy::Centre { centre, rim: _ }) => at(centre).into_iter().collect(),
        Shape::Rect(RectBy::ThreePoints { .. })
        | Shape::Circle(CircleBy::ThreePoints { .. } | CircleBy::Touching { .. })
        | Shape::Point(_)
        | Shape::Polyline(_)
        | Shape::Arc(_)
        | Shape::Polygon(_)
        | Shape::Slot(_)
        | Shape::Ellipse(_)
        | Shape::EllipseArc(_)
        | Shape::Spline(_)
        | Shape::Text(_)
        | Shape::Note(_) => Vec::new(),
    }
}

/// Takes in each edge under a place of the shape that takes one ([`takes_in`]); answers the curves they stand as.
pub(super) fn take_in(work: &mut Work<'_, '_>, op: &DrawShape, facts: &dyn DerivedFacts) -> Vec<TakenIn> {
    let places = takes_in(&op.shape);
    let mut taken = Vec::new();
    for under in op.under.iter().filter(|u| places.iter().any(|p| p.distance(u.at) <= AT_THE_END.mm)) {
        if let Some(curve) = standing(work, under).or_else(|| project_edge(work, &under.edge, facts).ok()) {
            taken.push(TakenIn { curve, at: under.at });
        }
    }
    taken
}

/// The curve a projection of the edge laid already, when one stands in the sketch.
fn standing(work: &Work<'_, '_>, under: &EdgeUnder) -> Option<Id<EntityRec>> {
    work.sketch.projections.iter().find_map(|projection| match &projection.source {
        ProjectionSource::Edge { body, edge } if *body == under.edge.body && *edge == under.edge.edges => {
            projection.curves.first().map(|c| c.entity)
        }
        ProjectionSource::Edge { .. } | ProjectionSource::Face { .. } => None,
    })
}

/// The ties holding each new point put on an edge taken in to its curve: coincident with the end it stands at, on the
/// curve elsewhere.
pub(super) fn held_to(work: &Work<'_, '_>, laid: &Laid, taken: &[TakenIn]) -> Vec<ConstraintKind> {
    let mut ties = Vec::new();
    for one in taken {
        let Some(entity) = work.sketch.entities.get(one.curve) else { continue };
        let put =
            laid.landed().iter().copied().find(|p| work.at(*p).is_some_and(|at| at.distance(one.at) <= AT_THE_END.mm));
        let Some(point) = put else { continue };
        let end = ends_of(&entity.kind).and_then(|ends| {
            [ends.start, ends.end]
                .into_iter()
                .find(|e| work.at(*e).is_some_and(|at| at.distance(one.at) <= AT_THE_END.mm))
        });
        ties.push(match end {
            Some(end) => ConstraintKind::Coincident { first: end, second: point },
            None => point_on(&entity.kind, entity.id, point),
        });
    }
    ties
}
