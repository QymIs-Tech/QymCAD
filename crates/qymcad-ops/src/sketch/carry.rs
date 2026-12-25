//! What holds a curve goes with the curve when it is laid again: a trim, a break, an extension or a corner lays a
//! curve shorter or longer under its own id, and every tie that names the curve by its points (a line by its two ends,
//! an arc by its centre and ends, an arc of an ellipse by its span) is carried onto the curve as it is laid now. Left on
//! the points the curve had, a horizontal of a line held a chord nothing draws, and the corner a rounding took away
//! stayed alive as a point of its own: six points where a rounded corner has five.
//!
//! A length is not a direction: an equality of two lines is carried only where the two are still equal after the cut.
//! Carried regardless, it read 55 = 58 for a bevel of 3 on one of two equal sides of 58, and the solve bent everything
//! tied to the drawing to meet it. A dimension of the size of a curve (an arc length, a distance between two points)
//! stays on what it measured.
//!
//! Moved or turned, curves let go of the ties between their points and the points that stay ([`ties_to_what_stays`]):
//! a shape drawn on the origin is held on it, and moved by the tool it leaves it.

use std::collections::BTreeSet;

use qymcad_doc::{
    AnyId, ArcPoints, ConstraintKind, CurveRef, EllipseSpan, EntityKind, Id, LinePoints, SketchPointRec, SketchRec,
    StoreEdit,
};
use qymcad_math::tol;

use super::work::Work;

/// A line named by its ends before and after it was laid again.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct LineMove {
    /// The ends before.
    pub(super) from: LinePoints,
    /// The ends after.
    pub(super) to: LinePoints,
}

impl LineMove {
    /// The line `line` names after the move: the new ends where it named the old ones, either way round.
    fn of(self, line: LinePoints) -> Option<LinePoints> {
        let LineMove { from, to } = self;
        if line.start == from.start && line.end == from.end {
            Some(to)
        } else if line.start == from.end && line.end == from.start {
            Some(LinePoints { start: to.end, end: to.start })
        } else {
            None
        }
    }

    /// Names the line by its new ends wherever `kind` names it as a direction or a straight, a level and an upright
    /// among them; whether it named it.
    pub(super) fn rename(self, kind: &mut ConstraintKind) -> bool {
        if let ConstraintKind::Horizontal { first, second } | ConstraintKind::Vertical { first, second } = kind {
            let Some(to) = self.of(LinePoints { start: *first, end: *second }) else { return false };
            (*first, *second) = (to.start, to.end);
            return true;
        }
        let mut named = false;
        each_line_mut(kind, &mut |line| {
            if let Some(to) = self.of(*line) {
                *line = to;
                named = true;
            }
        });
        named
    }
}

/// A stored curve before and after it was laid again.
#[derive(Clone, Copy)]
pub(super) struct Relaid<'k> {
    /// Its shape before.
    pub(super) was: &'k EntityKind,
    /// Its shape now.
    pub(super) now: &'k EntityKind,
    /// What a tie on an end it no longer has does.
    pub(super) shared: super::lay::SharedEnd,
}

/// Carries every tie that names the curve as it was by its points onto the curve as it is laid now.
pub(super) fn carry(work: &mut Work<'_, '_>, relaid: Relaid<'_>) {
    match (relaid.was, relaid.now) {
        (EntityKind::Line(from), EntityKind::Line(to)) if from != to => {
            let shared = |p: Id<SketchPointRec>| work.sketch.entities.iter().any(|e| e.kind.stands_on(|on| on == p));
            let dropped = [from.start, from.end].into_iter().filter(|p| *p != to.start && *p != to.end);
            let stays = relaid.shared == super::lay::SharedEnd::Stays && dropped.into_iter().any(shared);
            if !stays {
                carry_line(work, LineMove { from: *from, to: *to });
            }
        }
        (EntityKind::Arc(from), EntityKind::Arc(to)) if from != to => {
            carry_arc(work, ArcMove { from: *from, to: *to });
        }
        (EntityKind::Ellipse { span: Some(from), .. }, EntityKind::Ellipse { span: Some(to), .. }) if from != to => {
            carry_span(work, SpanMove { from: *from, to: *to });
        }
        (
            EntityKind::Line(_)
            | EntityKind::Arc(_)
            | EntityKind::Circle { .. }
            | EntityKind::Ellipse { .. }
            | EntityKind::Spline { .. },
            _,
        ) => {}
    }
}

/// Carries the ties of a line onto its new ends.
fn carry_line(work: &mut Work<'_, '_>, change: LineMove) {
    let length = |work: &Work<'_, '_>, line: LinePoints| -> Option<f64> {
        Some(work.at(line.start)?.distance(work.at(line.end)?))
    };
    let ids: Vec<_> = work.sketch.constraints.ids().collect();
    for id in ids {
        let Some(mut kind) = work.sketch.constraints.get(id).map(|c| c.kind.clone()) else {
            continue;
        };
        let carried = if let ConstraintKind::Equal { first, second } = &mut kind {
            let a = change.of(*first).unwrap_or(*first);
            let b = change.of(*second).unwrap_or(*second);
            let still = match (length(work, a), length(work, b)) {
                (Some(x), Some(y)) => (x - y).abs() <= tol::SAME_POINT.mm,
                (Some(_) | None, _) => false,
            };
            let moved = a != *first || b != *second;
            if moved && still {
                (*first, *second) = (a, b);
            }
            moved && still
        } else {
            change.rename(&mut kind)
        };
        if carried && let Some(c) = StoreEdit::over(&mut work.sketch.constraints).get_mut(id) {
            c.kind = kind;
        }
    }
}

/// An arc named by its points before and after it was laid again.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct ArcMove {
    /// The arc before.
    from: ArcPoints,
    /// The arc after.
    to: ArcPoints,
}

/// Carries the ties naming an arc by its points onto the arc as it is laid now.
fn carry_arc(work: &mut Work<'_, '_>, change: ArcMove) {
    let same = |arc: &ArcPoints| {
        arc.centre == change.from.centre && arc.start == change.from.start && arc.end == change.from.end
    };
    let ids: Vec<_> = work.sketch.constraints.ids().collect();
    let mut constraints = StoreEdit::over(&mut work.sketch.constraints);
    for id in ids {
        let Some(c) = constraints.get_mut(id) else {
            continue;
        };
        if let ConstraintKind::MidpointOnArc { of, .. } = &mut c.kind
            && same(of)
        {
            *of = change.to;
        }
        c.kind.each_curve_mut(&mut |curve| {
            if let CurveRef::Arc(arc) = curve
                && same(arc)
            {
                *arc = change.to;
            }
        });
    }
}

/// The span of an arc of an ellipse before and after it was laid again.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct SpanMove {
    /// The span before.
    from: EllipseSpan,
    /// The span after.
    to: EllipseSpan,
}

/// Carries the curve references naming an arc of an ellipse by its span onto the span as it is laid now.
fn carry_span(work: &mut Work<'_, '_>, change: SpanMove) {
    let ids: Vec<_> = work.sketch.constraints.ids().collect();
    let mut constraints = StoreEdit::over(&mut work.sketch.constraints);
    for id in ids {
        if let Some(c) = constraints.get_mut(id) {
            c.kind.each_curve_mut(&mut |curve| {
                if let CurveRef::Oval { span: Some(span), .. } = curve
                    && *span == change.from
                {
                    *span = change.to;
                }
            });
        }
    }
}

/// Hands every line a constraint names by its ends as a direction or a straight to `f`, to be changed in place: a
/// turn, a parallel, a square, a collinear, an angle, a touching, a point on it, a distance to it, a mirror axis, a
/// curve reference to it. The middle of a segment and an equality of lengths are of the segment, not of its straight,
/// and are not handed.
pub(super) fn each_line_mut(kind: &mut ConstraintKind, f: &mut dyn FnMut(&mut LinePoints)) {
    match kind {
        ConstraintKind::Orientation { side, .. } => f(side),
        ConstraintKind::Parallel { first, second }
        | ConstraintKind::Perpendicular { first, second }
        | ConstraintKind::Collinear { first, second }
        | ConstraintKind::AngleLines { first, second } => {
            f(first);
            f(second);
        }
        ConstraintKind::Tangent { line, .. }
        | ConstraintKind::PointOnLine { line, .. }
        | ConstraintKind::DistancePL { line, .. }
        | ConstraintKind::Symmetric { axis: line, .. } => f(line),
        ConstraintKind::PointOnCurve { .. }
        | ConstraintKind::TangentCurves { .. }
        | ConstraintKind::CurveDistance { .. } => {
            kind.each_curve_mut(&mut |curve| {
                if let CurveRef::Line(line) = curve {
                    f(line);
                }
            });
        }
        ConstraintKind::Fixed { .. }
        | ConstraintKind::FixedRadius { .. }
        | ConstraintKind::Horizontal { .. }
        | ConstraintKind::Vertical { .. }
        | ConstraintKind::Coincident { .. }
        | ConstraintKind::Distance { .. }
        | ConstraintKind::Equal { .. }
        | ConstraintKind::Angle { .. }
        | ConstraintKind::Midpoint { .. }
        | ConstraintKind::MidpointOnArc { .. }
        | ConstraintKind::CircleTangent { .. }
        | ConstraintKind::EqualRadius { .. }
        | ConstraintKind::PointOnCircle { .. }
        | ConstraintKind::PointOnEllipse { .. }
        | ConstraintKind::Concentric { .. }
        | ConstraintKind::Diameter { .. }
        | ConstraintKind::EdgeDistance { .. }
        | ConstraintKind::ArcLength { .. } => {}
    }
}

/// EVERY POINT A CONSTRAINT OF `kind` STANDS ON IN `sketch`, the points of the splines it names by their id among them,
/// which [`ConstraintKind::each_point`] does not know: a distance between two splines names no point of its own.
pub(super) fn each_point_held(sketch: &SketchRec, kind: &ConstraintKind, f: &mut dyn FnMut(Id<SketchPointRec>)) {
    kind.each_point(f);
    let by_curve = matches!(
        kind,
        ConstraintKind::PointOnCurve { .. }
            | ConstraintKind::TangentCurves { .. }
            | ConstraintKind::CurveDistance { .. }
    );
    if !by_curve {
        return;
    }
    let mut named = kind.clone();
    named.each_curve_mut(&mut |curve| {
        if let CurveRef::Spline { curve } = curve
            && let Some(spline) = sketch.entities.get(*curve)
        {
            spline.kind.points().into_iter().for_each(&mut *f);
        }
    });
}

/// The ties between a point of `going` and a point that stays, which a move takes out: what moves keeps the ties among
/// its own points and every dimension. A pin and the constraints a figure holds itself by stay.
pub(super) fn ties_to_what_stays(sketch: &SketchRec, going: &BTreeSet<Id<SketchPointRec>>) -> Vec<AnyId> {
    let own: BTreeSet<_> = sketch.figures.iter().flat_map(|f| f.own.iter().copied()).collect();
    sketch
        .constraints
        .iter()
        .filter(|c| c.dimension.is_none() && !own.contains(&c.id))
        .filter(|c| !matches!(c.kind, ConstraintKind::Fixed { .. }))
        .filter(|c| {
            let mut moves = false;
            let mut stays = false;
            each_point_held(sketch, &c.kind, &mut |p| {
                if going.contains(&p) {
                    moves = true;
                } else {
                    stays = true;
                }
            });
            moves && stays
        })
        .map(|c| AnyId::Constraint(c.id))
        .collect()
}
