//! A curve of a projection laid again as a curve of ANOTHER KIND: the edge it follows was a circle and is seen as an
//! ellipse, was straight and is bent, or its spline runs through another number of nodes ([`relaid::of_another_kind`]).
//! The one job owned here is what goes with such a curve. Its record keeps its id, the points that still mean the same
//! (its ends, the centre of a round curve and of an ellipse, the nodes of a spline by their share of the run) keep
//! theirs, and every tie that names the curve by its old kind is written for the kind it is now: a point on a circle
//! becomes a point on an ellipse, a distance from a line a distance from an arc. A tie that says nothing of the new
//! kind (a parallel of an arc, the radius of an ellipse) is let go, and the session names it to the person.
//!
//! The ties of a curve laid again as its own kind are carried by [`super::carry`].
//!
//! [`relaid::of_another_kind`]: super::relaid::of_another_kind

use std::collections::BTreeSet;

use qymcad_curve2::{Curve, Ends2};
use qymcad_doc::{
    AnyId, ArcPoints, ConstraintKind, CurveRef, EdgeEnd, EdgeSide, EllipseFrame, EntityKind, EntityRec, Id, LinePoints,
    Refusal, SketchPointRec, SketchRec, StoreEdit,
};
use qymcad_math::Point2;

use super::carry::each_line_mut;
use super::draw::point_on;
use super::geometry::{curve_ref, ends_of};
use super::lay::{Anchors, relay};
use super::project::{HeldEnd, hold_ends, shared};
use super::touch::{TouchPair, tangency};
use super::work::Work;

/// A stored curve and the curve of another kind its edge lays now.
#[derive(Clone, Copy)]
pub(super) struct Turned<'c> {
    /// The stored curve.
    pub(super) entity: Id<EntityRec>,
    /// What its edge lays.
    pub(super) curve: &'c Curve,
}

/// A curve laid again as another kind: its id and the shape it had.
pub(super) struct Recast {
    /// The curve.
    entity: Id<EntityRec>,
    /// Its shape before.
    was: EntityKind,
}

/// Lays `turned` again under its id as the kind its edge has now. Its ends are the points of `ends` standing where it
/// ends (the vertices it shares with the curves of the projection laid before it), else its own old ends moved there,
/// else new points; `ends` gains them. The ties on it are carried afterwards, once every curve of the sketch stands in
/// its place ([`carry_ties`]). `None` when the sketch holds no such curve.
pub(super) fn recast(
    work: &mut Work<'_, '_>,
    turned: Turned<'_>,
    ends: &mut Vec<HeldEnd>,
) -> Result<Option<Recast>, Refusal> {
    let Turned { entity, curve } = turned;
    let Some(was) = work.sketch.entities.get(entity).map(|e| e.kind.clone()) else { return Ok(None) };
    let anchors = curve.ends().map_or_else(Anchors::default, |at| anchored(work, &was, ends, at));
    carry_nodes(work, &was, curve);
    relay(work, entity, curve, anchors)?;
    if let Some(kind) = work.sketch.entities.get(entity).map(|e| e.kind.clone()) {
        hold_ends(work, &kind, ends);
    }
    Ok(Some(Recast { entity, was }))
}

/// The points a curve ending at `at` takes as its ends: those of `held` standing there, else its own ends of before no
/// other curve holds elsewhere, the nearer one first, moved to their places.
fn anchored(work: &mut Work<'_, '_>, was: &EntityKind, held: &[HeldEnd], at: Ends2) -> Anchors {
    let mut own: Vec<Id<SketchPointRec>> = ends_of(was)
        .map(|ends| vec![ends.start, ends.end])
        .unwrap_or_default()
        .into_iter()
        .filter(|point| !held.iter().any(|end| end.point == *point))
        .collect();
    let start = shared(held, at.start);
    let end = shared(held, at.end);
    Anchors {
        start: start.or_else(|| take_nearest(work, &mut own, at.start)),
        end: end.or_else(|| take_nearest(work, &mut own, at.end)),
    }
}

/// The point of `own` standing nearest to `at`, taken out of `own` and moved there; `None` when none is left.
fn take_nearest(work: &mut Work<'_, '_>, own: &mut Vec<Id<SketchPointRec>>, at: Point2) -> Option<Id<SketchPointRec>> {
    let gap = |point: &Id<SketchPointRec>| work.at(*point).map_or(f64::INFINITY, |stands| stands.distance(at));
    let nearest = own.iter().copied().min_by(|a, b| gap(a).total_cmp(&gap(b)))?;
    own.retain(|point| *point != nearest);
    work.move_point(nearest, at);
    Some(nearest)
}

/// Moves the inner nodes of the spline `was` onto the nodes of `curve` at the nearest share of the run, each new node
/// taken once: laid again, a node standing where an old one stands keeps its point and the ties on it
/// ([`super::lay::relay`]). Nothing is moved when either is no spline, or one is closed and the other open.
fn carry_nodes(work: &mut Work<'_, '_>, was: &EntityKind, curve: &Curve) {
    let (EntityKind::Spline { nodes, ends }, Curve::Spline(spline)) = (was, curve) else { return };
    if super::lay::spline_ends(curve) != *ends {
        return;
    }
    let places = spline.hermite().nodes;
    let closed = curve.is_closed();
    // the spans a run is shared out by: one a node round a closed spline, one fewer along an open one
    let open = usize::from(!closed);
    let old_spans = nodes.len().saturating_sub(open);
    let new_spans = places.len().saturating_sub(open);
    if old_spans == 0 || new_spans == 0 {
        return;
    }
    let mut taken: BTreeSet<usize> = if closed { BTreeSet::new() } else { BTreeSet::from([0, new_spans]) };
    for (index, node) in nodes.iter().enumerate() {
        if !closed && (index == 0 || index == old_spans) {
            continue;
        }
        let nearest = (2 * index * new_spans + old_spans) / (2 * old_spans);
        let place = if closed { nearest % new_spans } else { nearest };
        if taken.insert(place)
            && let Some(to) = places.get(place)
        {
            work.move_point(node.point, *to);
        }
    }
}

/// The points the curves of `recasts` stood on and no curve stands on now, the frame of the sheet left out.
pub(super) fn left_alone(sketch: &SketchRec, recasts: &[Recast]) -> Vec<AnyId> {
    let used: BTreeSet<Id<SketchPointRec>> = sketch.entities.iter().flat_map(|e| e.kind.points()).collect();
    let stood: BTreeSet<Id<SketchPointRec>> = recasts.iter().flat_map(|one| one.was.points()).collect();
    stood
        .into_iter()
        .filter(|point| !used.contains(point) && !sketch.frame.holds(*point))
        .map(AnyId::SketchPoint)
        .collect()
}

/// Writes every tie that names the curve of `recast` by its old kind for the kind it is now, and answers the ties the
/// new kind gives no meaning, to be removed. Read once every curve stands in its place: which side two curves touch on
/// is read off the sketch.
pub(super) fn carry_ties(work: &mut Work<'_, '_>, recast: &Recast) -> Vec<AnyId> {
    let mut gone = Vec::new();
    let Some(kind) = work.sketch.entities.get(recast.entity).map(|e| e.kind.clone()) else { return gone };
    let named = Named::of(&work.sketch, recast, &kind);
    let ids: Vec<_> = work.sketch.constraints.ids().collect();
    for id in ids {
        let Some(tie) = work.sketch.constraints.get(id).map(|c| c.kind.clone()) else { continue };
        match named.carried(&work.sketch, &tie) {
            Tie::Stands => {}
            Tie::Becomes(tie) => {
                if let Some(held) = StoreEdit::over(&mut work.sketch.constraints).get_mut(id) {
                    held.kind = tie;
                }
            }
            Tie::Gone => gone.push(AnyId::Constraint(id)),
        }
    }
    gone
}

/// What becomes of a tie when the curve it names is laid as another kind.
enum Tie {
    /// It does not name the curve by its kind, or says the same of the new one.
    Stands,
    /// It is written so for the new kind.
    Becomes(ConstraintKind),
    /// It has no meaning for the new kind.
    Gone,
}

/// The names a tie could know the old curve by, and the curve as it is laid now. A name another curve of the sketch
/// still answers to (a second circle about one centre) is not the old curve's, and the ties on it stand.
struct Named<'k> {
    /// The curve.
    entity: Id<EntityRec>,
    /// Its shape now.
    kind: &'k EntityKind,
    /// The ends of the line it was.
    line: Option<LinePoints>,
    /// The centre it was round about, where it is round no more.
    centre: Option<Id<SketchPointRec>>,
    /// The arc it was.
    arc: Option<ArcPoints>,
    /// The frame of the ellipse it was.
    frame: Option<EllipseFrame>,
    /// Itself, where it was a spline.
    spline: Option<Id<EntityRec>>,
}

impl<'k> Named<'k> {
    /// The names of the curve of `recast`, laid as `kind` now.
    fn of(sketch: &SketchRec, recast: &Recast, kind: &'k EntityKind) -> Named<'k> {
        let mut named =
            Named { entity: recast.entity, kind, line: None, centre: None, arc: None, frame: None, spline: None };
        match &recast.was {
            EntityKind::Line(line) => named.line = Some(*line),
            EntityKind::Arc(arc) => named.arc = Some(*arc),
            EntityKind::Circle { .. } => {}
            EntityKind::Ellipse { frame, .. } => named.frame = Some(*frame),
            EntityKind::Spline { .. } => named.spline = Some(recast.entity),
        }
        let round =
            |centre: &Id<SketchPointRec>| sketch.entities.iter().any(|e| e.kind.round_centre() == Some(*centre));
        named.centre = recast.was.round_centre().filter(|centre| !round(centre));
        named
    }

    /// What `tie` becomes.
    fn carried(&self, sketch: &SketchRec, tie: &ConstraintKind) -> Tie {
        if let Some(point) = self.point_held(tie) {
            return if self.kind.stands_on(|on| on == point) {
                Tie::Gone
            } else {
                Tie::Becomes(point_on(self.kind, self.entity, point))
            };
        }
        if let Some(other) = self.touched_with(sketch, tie) {
            let pair = TouchPair { first: curve_ref(self.kind, self.entity), second: other };
            return tangency(sketch, &pair).map_or(Tie::Gone, |found| Tie::Becomes(found.touching));
        }
        if let ConstraintKind::DistancePL { point, line, .. } = tie
            && self.is_line(*line)
        {
            let from = CurveRef::Point { point: *point };
            return Tie::Becomes(ConstraintKind::CurveDistance { from, to: curve_ref(self.kind, self.entity) });
        }
        if let ConstraintKind::Midpoint { point, of } = tie
            && self.is_line(*of)
            && let EntityKind::Arc(arc) = self.kind
        {
            return Tie::Becomes(ConstraintKind::MidpointOnArc { point: *point, of: *arc });
        }
        if let ConstraintKind::MidpointOnArc { point, of } = tie
            && self.is_arc(*of)
            && let EntityKind::Line(line) = self.kind
        {
            return Tie::Becomes(ConstraintKind::Midpoint { point: *point, of: *line });
        }
        if self.of_the_old_kind_alone(tie) {
            return Tie::Gone;
        }
        let mut now = tie.clone();
        now.each_curve_mut(&mut |curve| {
            if self.is_curve(curve) {
                *curve = curve_ref(self.kind, self.entity);
            }
        });
        if now == *tie { Tie::Stands } else { Tie::Becomes(now) }
    }

    /// The point `tie` holds on the old curve.
    fn point_held(&self, tie: &ConstraintKind) -> Option<Id<SketchPointRec>> {
        if let ConstraintKind::PointOnLine { point, line } = tie {
            self.is_line(*line).then_some(*point)
        } else if let ConstraintKind::PointOnCircle { point, centre } = tie {
            self.is_centre(*centre).then_some(*point)
        } else if let ConstraintKind::PointOnEllipse { point, ellipse } = tie {
            (self.frame == Some(*ellipse)).then_some(*point)
        } else if let ConstraintKind::PointOnCurve { point, curve } = tie {
            self.is_curve(curve).then_some(*point)
        } else {
            None
        }
    }

    /// The curve `tie` makes the old curve touch.
    fn touched_with(&self, sketch: &SketchRec, tie: &ConstraintKind) -> Option<CurveRef> {
        let round = |centre: Id<SketchPointRec>| {
            let curve = sketch.entities.iter().find(|e| e.kind.round_centre() == Some(centre))?;
            Some(curve_ref(&curve.kind, curve.id))
        };
        if let ConstraintKind::Tangent { line, centre, .. } = tie {
            if self.is_line(*line) { round(*centre) } else { self.is_centre(*centre).then_some(CurveRef::Line(*line)) }
        } else if let ConstraintKind::CircleTangent { first_centre, second_centre, .. } = tie {
            if self.is_centre(*first_centre) {
                round(*second_centre)
            } else if self.is_centre(*second_centre) {
                round(*first_centre)
            } else {
                None
            }
        } else if let ConstraintKind::TangentCurves { first, second, .. } = tie {
            if self.is_curve(first) { Some(second.clone()) } else { self.is_curve(second).then(|| first.clone()) }
        } else {
            None
        }
    }

    /// Whether `tie` says something of the old curve only its kind has: a direction or a length of a line, a radius of
    /// a round curve, the length or the middle of an arc.
    fn of_the_old_kind_alone(&self, tie: &ConstraintKind) -> bool {
        if let ConstraintKind::Equal { first, second } = tie {
            return self.is_line(*first) || self.is_line(*second);
        }
        if let ConstraintKind::Midpoint { of, .. } = tie {
            return self.is_line(*of);
        }
        if let ConstraintKind::ArcLength { arc } | ConstraintKind::MidpointOnArc { of: arc, .. } = tie {
            return self.is_arc(*arc);
        }
        if let ConstraintKind::EqualRadius { first_centre, second_centre }
        | ConstraintKind::CircleTangent { first_centre, second_centre, .. } = tie
        {
            return self.is_centre(*first_centre) || self.is_centre(*second_centre);
        }
        if let ConstraintKind::Diameter { centre, .. } | ConstraintKind::FixedRadius { centre } = tie {
            return self.is_centre(*centre);
        }
        if let ConstraintKind::EdgeDistance { first, second } = tie {
            let by_radius = |end: &EdgeEnd| end.side != EdgeSide::Centre && self.is_centre(end.centre);
            return by_radius(first) || by_radius(second);
        }
        if let ConstraintKind::CurveDistance { .. } = tie {
            return false;
        }
        let mut along = false;
        each_line_mut(&mut tie.clone(), &mut |line| along |= self.is_line(*line));
        along
    }

    /// Whether `line` names the line the curve was, either way round.
    fn is_line(&self, line: LinePoints) -> bool {
        self.line.is_some_and(|was| was == line || (was.start == line.end && was.end == line.start))
    }

    /// Whether `centre` names the round curve it was.
    fn is_centre(&self, centre: Id<SketchPointRec>) -> bool {
        self.centre == Some(centre)
    }

    /// Whether `arc` names the arc it was.
    fn is_arc(&self, arc: ArcPoints) -> bool {
        self.arc == Some(arc)
    }

    /// Whether `curve` names the curve it was.
    fn is_curve(&self, curve: &CurveRef) -> bool {
        match curve {
            CurveRef::Point { .. } => false,
            CurveRef::Line(line) => self.is_line(*line),
            CurveRef::Round { centre } => self.is_centre(*centre),
            CurveRef::Arc(arc) => self.is_arc(*arc),
            CurveRef::Oval { ellipse, .. } => self.frame == Some(*ellipse),
            CurveRef::Spline { curve } => self.spline == Some(*curve),
        }
    }
}
