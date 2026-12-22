//! An exact curve laid as a stored curve of a sketch: the pieces a trim, a break or a corner leaves, the copies of an
//! offset. The ends may be points the sketch has already (the shared end of two pieces, a corner of a chain), a piece
//! laid again under its id keeps its centre and its frame, and every other point is made where the curve puts it.

use qymcad_curve2::{Curve, NodeTangents, Sweep};
use qymcad_doc::{
    ArcPoints, ArriveTangent, EllipseFrame, EllipseSpan, EllipseValues, EntityKind, EntityRec, EntityUse, Id,
    LeaveTangent, LinePoints, Refusal, SketchPointRec, SplineEnds, SplineNode, Turning,
};
use qymcad_math::{Length, Point2, tol};

use super::work::Work;

/// The points a laid curve takes as its ends, where the sketch has them already.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) struct Anchors {
    /// The point the curve starts at.
    pub(super) start: Option<Id<SketchPointRec>>,
    /// The point the curve ends at.
    pub(super) end: Option<Id<SketchPointRec>>,
}

/// A curve laid as a new stored curve.
pub(super) fn lay(
    work: &mut Work<'_, '_>,
    curve: &Curve,
    anchors: Anchors,
    usage: EntityUse,
) -> Result<Id<EntityRec>, Refusal> {
    let kind = kind_for(work, curve, anchors, None)?;
    work.entity(kind, usage)
}

/// A piece of the curve `source` laid as a new stored curve beside the piece that keeps its id: the centre of an arc,
/// the frame of an arc of an ellipse shared with it, so the pieces of one circle keep one radius. Each piece about a
/// centre of its own, a broken circle fell apart into two arcs of radii of their own.
pub(super) fn lay_beside(
    work: &mut Work<'_, '_>,
    piece: &Curve,
    anchors: Anchors,
    source: &EntityRec,
) -> Result<Id<EntityRec>, Refusal> {
    let kind = kind_for(work, piece, anchors, Some(&source.kind))?;
    work.entity(kind, source.usage)
}

/// The stored curve `entity` laid again as `curve`, under its id: its centre or its frame kept and moved, its ends
/// taken from `anchors` or made, and the ties that named it by its points carried onto it ([`super::carry`]).
pub(super) fn relay(
    work: &mut Work<'_, '_>,
    entity: Id<EntityRec>,
    curve: &Curve,
    anchors: Anchors,
) -> Result<(), Refusal> {
    relay_as(work, Relay { entity, curve, anchors, shared: SharedEnd::Follows })
}

/// The stored curve `entity` laid again as a piece a trim or a break leaves: as [`relay`], but a tie naming the line
/// by an end the piece no longer has stays on that end where another curve still stands on it (the corner of a
/// rectangle a side of which is trimmed): carried onto the piece, the rectangle's turn of that side held the cut point
/// and let the corner slide.
pub(super) fn relay_piece(
    work: &mut Work<'_, '_>,
    entity: Id<EntityRec>,
    curve: &Curve,
    anchors: Anchors,
) -> Result<(), Refusal> {
    relay_as(work, Relay { entity, curve, anchors, shared: SharedEnd::Stays })
}

/// What a tie on an end a curve laid again no longer has does.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum SharedEnd {
    /// It follows the curve onto its new end.
    Follows,
    /// It stays where another curve still stands on the end.
    Stays,
}

/// A curve to lay again under its id.
#[derive(Clone, Copy)]
struct Relay<'c> {
    entity: Id<EntityRec>,
    curve: &'c Curve,
    anchors: Anchors,
    shared: SharedEnd,
}

fn relay_as(work: &mut Work<'_, '_>, relay: Relay<'_>) -> Result<(), Refusal> {
    let Relay { entity, curve, anchors, shared } = relay;
    let keep = work.sketch.entities.get(entity).map(|e| e.kind.clone());
    let kind = kind_for(work, curve, anchors, keep.as_ref())?;
    work.reshape(entity, kind.clone());
    if let Some(was) = &keep {
        super::carry::carry(work, super::carry::Relaid { was, now: &kind, shared });
    }
    Ok(())
}

/// The point at `at`: the anchor when one is given (it stands there already), else a new point.
fn end_point(
    work: &mut Work<'_, '_>,
    anchor: Option<Id<SketchPointRec>>,
    at: Point2,
) -> Result<Id<SketchPointRec>, Refusal> {
    match anchor {
        Some(point) => Ok(point),
        None => work.point(at),
    }
}

/// A point kept from the curve laid before, moved to `at`, or a new one.
fn kept_point(
    work: &mut Work<'_, '_>,
    kept: Option<Id<SketchPointRec>>,
    at: Point2,
) -> Result<Id<SketchPointRec>, Refusal> {
    match kept {
        Some(point) => {
            work.move_point(point, at);
            Ok(point)
        }
        None => work.point(at),
    }
}

/// The centre a curve laid again keeps, where it had one: that of a circle or an arc, or of an ellipse, so a circle
/// seen at an angle keeps the point it stands about and what is centred on it.
fn centre_of(kind: &EntityKind) -> Option<Id<SketchPointRec>> {
    if let EntityKind::Ellipse { frame, .. } = kind { Some(frame.centre) } else { kind.round_centre() }
}

/// The stored shape of `curve`.
fn kind_for(
    work: &mut Work<'_, '_>,
    curve: &Curve,
    anchors: Anchors,
    keep: Option<&EntityKind>,
) -> Result<EntityKind, Refusal> {
    match curve {
        Curve::Line(segment) => {
            let start = end_point(work, anchors.start, segment.from)?;
            let end = end_point(work, anchors.end, segment.to)?;
            Ok(EntityKind::Line(LinePoints { start, end }))
        }
        Curve::Round(arc) => {
            let kept = keep.and_then(centre_of);
            let centre = kept_point(work, kept, arc.centre)?;
            match arc.sweep {
                Sweep::Whole => Ok(EntityKind::Circle { centre, radius: Length::mm(arc.radius) }),
                Sweep::Part(angle) => {
                    let start = end_point(work, anchors.start, curve.at(0.0))?;
                    let end = end_point(work, anchors.end, curve.at(1.0))?;
                    Ok(EntityKind::Arc(ArcPoints {
                        centre,
                        start,
                        end,
                        turning: Turning::of_signed(angle.to_radians()),
                    }))
                }
            }
        }
        Curve::Oval(oval) => {
            let (kept, values) = match keep {
                Some(EntityKind::Ellipse { frame, values, .. }) => (Some(*frame), values.as_ref().clone()),
                Some(
                    EntityKind::Line(_) | EntityKind::Arc(_) | EntityKind::Circle { .. } | EntityKind::Spline { .. },
                )
                | None => (None, EllipseValues { width: None, height: None, turn: None }),
            };
            let frame = EllipseFrame {
                centre: kept_point(work, keep.and_then(centre_of), oval.centre)?,
                major: kept_point(work, kept.map(|f| f.major), oval.centre + oval.major)?,
                minor: kept_point(work, kept.map(|f| f.minor), oval.centre + oval.minor)?,
            };
            let span = match oval.sweep {
                Sweep::Whole => None,
                Sweep::Part(angle) => Some(EllipseSpan {
                    from: end_point(work, anchors.start, curve.at(0.0))?,
                    to: end_point(work, anchors.end, curve.at(1.0))?,
                    turning: Turning::of_signed(angle.to_radians()),
                }),
            };
            Ok(EntityKind::Ellipse { frame, span, values: Box::new(values) })
        }
        Curve::Spline(spline) => {
            let through = spline.hermite();
            let last = through.nodes.len().saturating_sub(1);
            let closed = curve.is_closed();
            // A NODE STANDING WHERE A NODE OF THE SPLINE LAID BEFORE STOOD KEEPS ITS POINT, and the ties on it, in
            // every laying again of a spline (an extension, a trim, a break, a drag), each old point taken once: the
            // end a spline joined to another curve grows past stays that curve's end as a node within
            let mut before: Vec<Id<SketchPointRec>> = match keep {
                Some(EntityKind::Spline { nodes, .. }) => nodes
                    .iter()
                    .map(|n| n.point)
                    .filter(|p| Some(*p) != anchors.start && Some(*p) != anchors.end)
                    .collect(),
                Some(
                    EntityKind::Line(_) | EntityKind::Arc(_) | EntityKind::Circle { .. } | EntityKind::Ellipse { .. },
                )
                | None => Vec::new(),
            };
            let mut nodes = Vec::with_capacity(through.nodes.len());
            for (index, at) in through.nodes.iter().enumerate() {
                let anchor = match (closed, index) {
                    (false, 0) => anchors.start,
                    (false, i) if i == last => anchors.end,
                    (true | false, _) => {
                        let kept = work.standing_at(before.iter().copied(), *at);
                        before.retain(|p| Some(*p) != kept);
                        kept
                    }
                };
                let point = end_point(work, anchor, *at)?;
                nodes.push(spline_node(point, through.handles.get(index).copied().flatten()));
            }
            Ok(EntityKind::Spline { nodes, ends: spline_ends(curve) })
        }
    }
}

/// The node of a stored spline at `point`, held by the tangents of `handle`: one tangent where the curve arrives and
/// leaves the same way, none where the node follows its neighbours.
pub(super) fn spline_node(point: Id<SketchPointRec>, handle: Option<NodeTangents>) -> SplineNode {
    let (arrive, leave) = match handle {
        Some(h) if (h.leave - h.arrive).length() <= tol::DIRECTION => {
            (ArriveTangent::Given(h.arrive), LeaveTangent::AsArrived)
        }
        Some(h) => (ArriveTangent::Given(h.arrive), LeaveTangent::Given(h.leave)),
        None => (ArriveTangent::Automatic, LeaveTangent::AsArrived),
    };
    SplineNode { point, arrive, leave }
}

/// How a stored spline laid as `curve` ends: closed on itself or open.
pub(super) fn spline_ends(curve: &Curve) -> SplineEnds {
    if curve.is_closed() { SplineEnds::Closed } else { SplineEnds::Open }
}

/// An arc laid about a point the sketch has already: the joint arc of an offset chain, centred on the corner of the
/// source it rounds, so the corner carries it when it moves.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct About {
    /// The point the arc is centred on.
    pub(super) centre: Id<SketchPointRec>,
    /// The points it takes as its ends.
    pub(super) anchors: Anchors,
}

/// A part of a circle laid as a new stored arc about the point `about.centre`; any other curve is laid as [`lay`] lays
/// it.
pub(super) fn lay_about(
    work: &mut Work<'_, '_>,
    curve: &Curve,
    about: About,
    usage: EntityUse,
) -> Result<Id<EntityRec>, Refusal> {
    let Curve::Round(arc) = curve else {
        return lay(work, curve, about.anchors, usage);
    };
    let Sweep::Part(angle) = arc.sweep else {
        return lay(work, curve, about.anchors, usage);
    };
    let start = end_point(work, about.anchors.start, curve.at(0.0))?;
    let end = end_point(work, about.anchors.end, curve.at(1.0))?;
    let kind = EntityKind::Arc(ArcPoints {
        centre: about.centre,
        start,
        end,
        turning: Turning::of_signed(angle.to_radians()),
    });
    work.entity(kind, usage)
}
