//! The curves of a sketch's projections as the rebuild laid them again from the body it built
//! ([`crate::DerivedFacts::projected_curves`]): what the contours of the sketch are found from in place of the stored
//! points of those curves, and what the stored points are written back from when the person edits the sketch.
//!
//! The rebuild lays a curve of a projection that follows its body again from the edge it names on every rebuild, while
//! the stored points stay where the last edit of the sketch left them. Reading the stored points, the contours of a
//! sketch whose body was edited since would be found from where the body was; reading the re-laid curves, they are
//! found from where it is. The stored points are written back in the settle of an edit of the sketch, before its solve,
//! so the ties between drawn curves and projected ones are solved against the body as it stands.
//!
//! A curve is written back point by point, under its ids, when the re-laid curve is of its kind (a line as a line, an
//! arc as an arc, a spline through as many nodes); a curve whose edge changed kind keeps its stored points, and the
//! contours read the re-laid curve for it all the same.

use std::collections::BTreeMap;

use qymcad_curve2::{Curve, Sweep};
use qymcad_doc::{EntityKind, EntityRec, Id, SketchPointRec, SketchRec, StoreEdit, Turning};
use qymcad_math::{Angle, Length, Point2};

use super::project::drives;
use crate::DerivedFacts;

/// The curves of the projections of `sketch` that follow their body, by the stored curve each lays again, as `facts`
/// give them. Empty when nothing is derived for the sketch.
pub(super) fn relaid(sketch: &SketchRec, facts: &dyn DerivedFacts) -> BTreeMap<Id<EntityRec>, Curve> {
    let mut out = BTreeMap::new();
    let Some(edges) = facts.projected_curves(sketch.id) else {
        return out;
    };
    qymcad_math::work::did(qymcad_math::work::WorkKind::RecordWalked, sketch.projections.len());
    for curve in sketch.projections.iter().filter(|p| drives(p)).flat_map(|p| p.curves.iter()) {
        if let Some(edge) = edges.iter().find(|e| e.name == curve.edge) {
            out.insert(curve.entity, edge.curve.clone());
        }
    }
    out
}

/// WHETHER A CURVE OF A PROJECTION OF `sketch` STANDS OFF WHERE ITS BODY LAYS IT NOW: a point of it the re-laid curve
/// puts more than [`qymcad_math::tol::SKETCH_WELD`] away from where it is stored, or a whole circle whose radius it
/// changes by more than that. The body was rebuilt since the sketch was last edited; the sketch is to follow it.
/// Reported behaviour: a face projected as construction stayed where it was after the part was rebuilt, and every
/// curve dimensioned to it with it. Reported behaviour: a circle projected off a cylinder grew with its diameter while
/// the circle made equal to it kept its size - the centre stood still, and no point was seen to move.
pub(super) fn relaid_moved(sketch: &SketchRec, facts: &dyn DerivedFacts) -> bool {
    let relaid = relaid(sketch, facts);
    let weld = qymcad_math::tol::SKETCH_WELD.mm;
    relaid.keys().any(|entity| {
        let Some(record) = sketch.entities.get(*entity) else { return false };
        let Some(placed) = relaid.get(entity).and_then(|curve| placed(sketch, &record.kind, curve)) else {
            return false;
        };
        let moved = placed
            .points
            .iter()
            .any(|moved| sketch.point_at(moved.point).is_some_and(|at| at.distance(moved.to) > weld));
        // a whole circle re-laid keeps its centre: only its radius says it moved
        let resized = if let EntityKind::Circle { radius, .. } = &record.kind
            && let Some(now) = placed.radius
        {
            (now.mm - radius.mm).abs() > weld
        } else {
            false
        };
        moved || resized
    })
}

/// A point of the sketch moved to where a re-laid curve puts it.
pub(super) struct Moved {
    /// The point.
    pub(super) point: Id<SketchPointRec>,
    /// Where it goes.
    pub(super) to: Point2,
}

/// Where the points of the stored curve `kind` go for it to stand as its re-laid `curve`: what the projection reads
/// its ends from, where the body stands now. Empty when `curve` is of another kind.
pub(super) fn places(sketch: &SketchRec, kind: &EntityKind, curve: &Curve) -> Vec<Moved> {
    placed(sketch, kind, curve).map(|p| p.points).unwrap_or_default()
}

/// What a stored curve is written as to stand where its re-laid curve stands.
struct Placed {
    /// The points moved.
    points: Vec<Moved>,
    /// The radius of a whole circle.
    radius: Option<Length>,
}

/// Writes the points of every curve of `relaid` into `sketch` where its re-laid curve puts them, and the radius of a
/// whole circle. A curve whose re-laid curve is of another kind is left as it stands.
pub(super) fn write_back(sketch: &mut SketchRec, relaid: &BTreeMap<Id<EntityRec>, Curve>) {
    let mut radii: Vec<Radius> = Vec::new();
    let mut moves: Vec<Moved> = Vec::new();
    for (entity, curve) in relaid {
        let Some(placed) = sketch.entities.get(*entity).and_then(|e| placed(sketch, &e.kind, curve)) else {
            continue;
        };
        moves.extend(placed.points);
        if let Some(radius) = placed.radius {
            radii.push(Radius { entity: *entity, radius });
        }
    }
    let mut points = StoreEdit::over(&mut sketch.points);
    for moved in moves {
        if let Some(p) = points.get_mut(moved.point) {
            p.at = moved.to;
        }
    }
    let mut entities = StoreEdit::over(&mut sketch.entities);
    for one in radii {
        if let Some(e) = entities.get_mut(one.entity)
            && let EntityKind::Circle { radius, .. } = &mut e.kind
        {
            *radius = one.radius;
        }
    }
}

/// The radius a whole circle is written with.
struct Radius {
    /// The circle.
    entity: Id<EntityRec>,
    /// Its radius.
    radius: Length,
}

/// The ends of a run, the way the stored curve runs: its start at the start of the re-laid curve when both turn the
/// same way, else at its end (the same arc, walked from its other end).
fn run_ends(curve: &Curve, sweep: Angle, stored: Turning) -> Ends {
    if Turning::of_signed(sweep.to_radians()) == stored {
        Ends { start: curve.at(0.0), end: curve.at(1.0) }
    } else {
        Ends { start: curve.at(1.0), end: curve.at(0.0) }
    }
}

/// Where the two ends of a stored arc or line go.
struct Ends {
    /// Its first end.
    start: Point2,
    /// Its second end.
    end: Point2,
}

/// Where the points of a stored curve go for it to stand as `curve`; `None` when `curve` is of another kind. A line
/// keeps the way it runs: a re-laid edge that runs against it puts the stored start at its far end, as an arc keeps its
/// turning ([`run_ends`]), so a dimension of a point from the line keeps the side it was laid on.
fn placed(sketch: &SketchRec, kind: &EntityKind, curve: &Curve) -> Option<Placed> {
    let to = |point: Id<SketchPointRec>, at: Point2| Moved { point, to: at };
    match (kind, curve) {
        (EntityKind::Line(line), Curve::Line(segment)) => {
            let stored = sketch.segment(*line);
            let against = stored.is_some_and(|was| (was.to - was.from).dot(segment.to - segment.from) < 0.0);
            let ends = if against {
                Ends { start: segment.to, end: segment.from }
            } else {
                Ends { start: segment.from, end: segment.to }
            };
            Some(Placed { points: vec![to(line.start, ends.start), to(line.end, ends.end)], radius: None })
        }
        (EntityKind::Arc(arc), Curve::Round(round)) => {
            let Sweep::Part(sweep) = round.sweep else { return None };
            let ends = run_ends(curve, sweep, arc.turning);
            Some(Placed {
                points: vec![to(arc.centre, round.centre), to(arc.start, ends.start), to(arc.end, ends.end)],
                radius: None,
            })
        }
        (EntityKind::Circle { centre, .. }, Curve::Round(round)) => match round.sweep {
            Sweep::Whole => {
                Some(Placed { points: vec![to(*centre, round.centre)], radius: Some(Length::mm(round.radius)) })
            }
            Sweep::Part(_) => None,
        },
        (EntityKind::Ellipse { frame, span, .. }, Curve::Oval(oval)) => {
            let mut points = vec![
                to(frame.centre, oval.centre),
                to(frame.major, oval.centre + oval.major),
                to(frame.minor, oval.centre + oval.minor),
            ];
            match (span, oval.sweep) {
                (None, Sweep::Whole) => {}
                (Some(span), Sweep::Part(sweep)) => {
                    let ends = run_ends(curve, sweep, span.turning);
                    points.extend([to(span.from, ends.start), to(span.to, ends.end)]);
                }
                (None, Sweep::Part(_)) | (Some(_), Sweep::Whole) => return None,
            }
            Some(Placed { points, radius: None })
        }
        (EntityKind::Spline { nodes, ends }, Curve::Spline(spline)) => {
            let through = spline.hermite();
            if through.nodes.len() != nodes.len() || super::lay::spline_ends(curve) != *ends {
                return None;
            }
            let points = nodes.iter().zip(&through.nodes).map(|(node, at)| to(node.point, *at)).collect();
            Some(Placed { points, radius: None })
        }
        (
            EntityKind::Line(_)
            | EntityKind::Arc(_)
            | EntityKind::Circle { .. }
            | EntityKind::Ellipse { .. }
            | EntityKind::Spline { .. },
            Curve::Line(_) | Curve::Round(_) | Curve::Oval(_) | Curve::Spline(_),
        ) => None,
    }
}
