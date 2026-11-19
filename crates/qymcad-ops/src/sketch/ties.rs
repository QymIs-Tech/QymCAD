//! The ties a drawing suggests for what it lands on and lines up with, when it asks for them ([`crate::Ties::Auto`]):
//! a new point on the middle of a line is held there, on any other place of a curve (the middle of an arc too) it is held on the
//! curve, on an axis of the sheet it is held on the axis (a point on the line through the frame's anchor and the
//! guide of that axis, so it stays there when the origin moves); a new line square to a line it shares an end with is held square to it, one lying along a line drawn before
//! is held parallel to the nearest such line, one as long as a line drawn before is held equal to the nearest such
//! line. A place is met to the rounding of the numbers (the tool snaps the point onto it); a direction and a length
//! within the lean a hand leaves, as the released line tool took them (`infer_on_segment`): a segment leaning off an
//! axis by up to 0.06 of its run is level or upright, one within a cosine of 0.06 of square to the segment before is
//! square to it, one within a sine of 0.06 of a slanted line of its shape is parallel to the nearest such, and one
//! within 2 % of the length of a line it joins is equal to it; the solve then sets it so. A tie is only suggested, and
//! the drawing keeps it only where it holds something the sketch does not hold already ([`super::draw`]).

use std::collections::BTreeSet;

use qymcad_doc::{ConstraintKind, EntityKind, EntityRec, Id, LinePoints, SketchPointRec};
use qymcad_math::{Point2, tol};

use super::draw::point_on;
use super::geometry::{axes, off_line};
use super::work::Work;

/// How far the length of a segment may differ from a line it joins and still be equal to it: 2 % of the longer one.
const EQUAL_SHARE: f64 = 0.02;

/// Whether a run leans within [`tol::DRAWN_LEAN`] of the X axis (level) or of the Y axis (upright).
pub(super) fn along_axis(run: qymcad_math::Vec2) -> Option<Axis> {
    if run.length() <= tol::SAME_POINT.mm {
        None
    } else if run.y.abs() <= run.x.abs() * tol::DRAWN_LEAN {
        Some(Axis::Level)
    } else if run.x.abs() <= run.y.abs() * tol::DRAWN_LEAN {
        Some(Axis::Upright)
    } else {
        None
    }
}

/// The axis a segment runs along.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Axis {
    /// The X axis.
    Level,
    /// The Y axis.
    Upright,
}

/// The ties of a new point that landed on a curve drawn before (at the middle of a line, or on the curve) and
/// on an axis of the sheet (on the X axis, the Y axis, or both at the origin).
pub(super) fn on_curves(
    work: &Work<'_, '_>,
    point: Id<SketchPointRec>,
    before: &BTreeSet<Id<EntityRec>>,
    ties: &mut Vec<ConstraintKind>,
) {
    let Some(at) = work.at(point) else {
        return;
    };
    let mut found = Vec::new();
    for entity in work.sketch.entities.iter().filter(|e| before.contains(&e.id)) {
        if entity.kind.points().contains(&point) {
            continue;
        }
        let Some(curve) = work.sketch.curve(entity) else {
            continue;
        };
        if curve.nearest(at).point.distance(at) > tol::SAME_POINT.mm {
            continue;
        }
        let range = curve.range();
        let middle = curve.at(f64::midpoint(range.from, range.to)).distance(at) <= tol::SAME_POINT.mm;
        found.push(match &entity.kind {
            // held at the middle of a line only: a point at the middle of an arc is held on its circle
            EntityKind::Line(line) if middle => ConstraintKind::Midpoint { point, of: *line },
            EntityKind::Line(_)
            | EntityKind::Arc(_)
            | EntityKind::Circle { .. }
            | EntityKind::Ellipse { .. }
            | EntityKind::Spline { .. } => point_on(&entity.kind, entity.id, point),
        });
    }
    // A POINT ON A CENTRE LINE OF A CIRCLE is held on it as on a line: level with the centre on the level one, upright
    // of it on the upright one, where the centre line runs (a quarter of the radius past the rim). Snapped there and
    // held by nothing, the start of a line on a quadrant, held to the rim alone, slid along it.
    for entity in work.sketch.entities.iter().filter(|e| before.contains(&e.id)) {
        let EntityKind::Circle { centre, radius } = entity.kind else { continue };
        let Some(c) = work.at(centre) else { continue };
        let runs = radius.mm * CENTRE_LINE_RUNS;
        if c.distance(at) <= tol::SAME_POINT.mm {
            continue;
        }
        if (at.y - c.y).abs() <= tol::SAME_POINT.mm && (at.x - c.x).abs() <= runs {
            found.push(ConstraintKind::Horizontal { first: centre, second: point });
        }
        if (at.x - c.x).abs() <= tol::SAME_POINT.mm && (at.y - c.y).abs() <= runs {
            found.push(ConstraintKind::Vertical { first: centre, second: point });
        }
    }
    for axis in axes(&work.sketch) {
        if off_line(&work.sketch, at, axis).is_some_and(|off| off <= tol::SAME_POINT.mm) {
            found.push(ConstraintKind::PointOnLine { point, line: axis });
        }
    }
    // two at most: a point on a crossing of two curves is held on both, and nothing more holds it
    ties.extend(found.into_iter().take(2));
}

/// How far a centre line of a circle runs from its centre, as a share of the radius.
const CENTRE_LINE_RUNS: f64 = 1.25;

/// A line of the sketch with its ends where they stand.
#[derive(Clone, Copy)]
struct Placed {
    /// The line by its ends.
    line: LinePoints,
    /// Where it starts.
    from: Point2,
    /// Where it ends.
    to: Point2,
}

impl Placed {
    /// The length.
    fn length(self) -> f64 {
        self.from.distance(self.to)
    }
}

/// The lines of the sketch drawn before `line` (by id: ids grow as records are made), with their ends where they stand.
fn earlier(work: &Work<'_, '_>, line: Id<EntityRec>) -> Vec<Placed> {
    work.sketch
        .entities
        .iter()
        .filter(|e| e.id < line)
        .filter_map(|e| match e.kind {
            EntityKind::Line(l) => placed(work, l),
            EntityKind::Arc(_) | EntityKind::Circle { .. } | EntityKind::Ellipse { .. } | EntityKind::Spline { .. } => {
                None
            }
        })
        .collect()
}

/// A line with its ends where they stand; `None` for a line of no length.
fn placed(work: &Work<'_, '_>, line: LinePoints) -> Option<Placed> {
    let (from, to) = (work.at(line.start)?, work.at(line.end)?);
    (from.distance(to) > tol::SAME_POINT.mm).then_some(Placed { line, from, to })
}

/// The ties a new line suggests with the curves drawn before it: square to the line it starts from; parallel to the
/// slanted line of its own shape (joined to it through a chain of shared points) it most nearly lies along (a level or
/// upright tie holds a line along an axis); neither for a line along an axis itself, which its level or upright tie
/// holds; equal to the line it shares an end with whose length is nearest its own; touching a circle or an arc it
/// touches on the line itself. A line of another shape is never tied parallel: a second triangle drawn beside a first
/// was held by three parallels to it, and an edit of one moved the other.
pub(super) fn lined_up(work: &Work<'_, '_>, entity: Id<EntityRec>, ties: &mut Vec<ConstraintKind>) {
    let Some(EntityKind::Line(line)) = work.sketch.entities.get(entity).map(|e| e.kind.clone()) else {
        return;
    };
    let Some(me) = placed(work, line) else {
        return;
    };
    let others = earlier(work, entity);
    let way = me.to - me.from;
    let share = |a: LinePoints, b: LinePoints| [a.start, a.end].iter().any(|p| *p == b.start || *p == b.end);
    let cos = |o: &Placed| way.dot(o.to - o.from) / (me.length() * o.length());
    let starts_from = |o: &Placed| o.line.start == line.start || o.line.end == line.start;
    let level = along_axis(way).is_some();
    if !level {
        for other in others.iter().filter(|o| starts_from(o)) {
            if cos(other).abs() < tol::DRAWN_LEAN {
                ties.push(ConstraintKind::Perpendicular { first: other.line, second: line });
            }
        }
    }
    let joined = shape_of(work, line);
    let sine = |o: &Placed| way.cross(o.to - o.from).abs() / (me.length() * o.length());
    let along = |o: &Placed| {
        along_axis(o.to - o.from).is_none()
            && (joined.contains(&o.line.start) || joined.contains(&o.line.end))
            && sine(o) < tol::DRAWN_LEAN
    };
    let least = |keep: &dyn Fn(&Placed) -> bool, by: &dyn Fn(&Placed) -> f64| {
        others.iter().filter(|o| keep(o)).min_by(|a, b| by(a).total_cmp(&by(b))).copied()
    };
    if !level && let Some(along) = least(&along, &sine) {
        ties.push(ConstraintKind::Parallel { first: along.line, second: line });
    }
    let off_length = |o: &Placed| (o.length() - me.length()).abs() / o.length().max(me.length());
    let same = |o: &Placed| share(o.line, line) && off_length(o) < EQUAL_SHARE;
    if let Some(same) = least(&same, &off_length) {
        ties.push(ConstraintKind::Equal { first: same.line, second: line });
    }
    // touching a round curve on the line itself: an end the touching would come past is not pulled onto the curve, as
    // the line drawn did not ask for it
    for round in work.sketch.entities.iter().filter(|e| e.id < entity) {
        let (EntityKind::Circle { .. } | EntityKind::Arc(_)) = round.kind else { continue };
        let Some(curve) = work.sketch.curve(round) else { continue };
        let Some(centre) = round.kind.round_centre().and_then(|c| work.at(c)) else { continue };
        let radius = curve.nearest(centre).point.distance(centre);
        let foot = me.from.lerp(me.to, (centre - me.from).dot(way) / way.dot(way));
        let within = (centre - me.from).dot(way) >= 0.0 && (centre - me.to).dot(way) <= 0.0;
        if !within || (foot.distance(centre) - radius).abs() > tol::SAME_POINT.mm {
            continue;
        }
        let pair = super::touch::TouchPair {
            first: qymcad_doc::CurveRef::Line(line),
            second: super::geometry::curve_ref(&round.kind, round.id),
        };
        if let Some(found) = super::touch::tangency(&work.sketch, &pair)
            && found.held.is_none()
        {
            ties.push(found.touching);
        }
    }
}

/// The points of the shape `line` belongs to: joined to it through a chain of curves sharing points.
fn shape_of(work: &Work<'_, '_>, line: LinePoints) -> BTreeSet<Id<SketchPointRec>> {
    let mut shape: BTreeSet<Id<SketchPointRec>> = [line.start, line.end].into_iter().collect();
    loop {
        let before = shape.len();
        for e in work.sketch.entities.iter() {
            let points = e.kind.points();
            if points.iter().any(|p| shape.contains(p)) {
                shape.extend(points);
            }
        }
        if shape.len() == before {
            return shape;
        }
    }
}
