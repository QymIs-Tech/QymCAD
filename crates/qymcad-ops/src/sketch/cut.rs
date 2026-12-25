//! Curves cut where other curves cross them: trimmed back to the nearest crossings around a point, extended to the
//! next curve they meet, broken in two, cut at the crossing of two, and trimmed along a dragged path. The crossings
//! come from [`qymcad_curve2::Curve::meet`], the one intersection door, by the sketch's stitch
//! ([`MeetReach::Stitch`]), so a trim, a corner, an extension and a snap cut where one another see the curves cross.
//! A construction curve bounds a trim as geometry does.
//!
//! A piece laid again keeps the id of the curve it is cut from when it starts where the curve started, and the ties
//! naming the curve by its points go with it ([`super::carry`]); a new end made at a crossing is held on the curve that
//! cut it; every tie on an end that is cut away moves to the new end; the two pieces a trim leaves of a line stay on one
//! straight, the halves of a broken line keep what held it level or upright; points of curves the cut leaves standing
//! in one place are made one ([`super::merge::weld_close`]); a point no curve stands on after the cut goes.

use std::collections::BTreeSet;

use qymcad_curve2::{Curve, End, MeetReach, Segment2, Span};
use qymcad_doc::{
    AnyId, ConstraintKind, Edit, EntityKind, EntityRec, FigureShape, Id, LinePoints, Refusal, SketchPointRec,
    SketchRec, StoreEdit,
};
use qymcad_math::{Point2, tol};

use super::draw::point_on;
use super::geometry::ends_of;
use super::items::{anchors_let_go, lone_middles};
use super::lay::{Anchors, lay_beside, relay, relay_piece};
use super::merge::{Meet, merge, merge_of, tied_to_themselves, weld_close};
use super::shapes::is_line_between;
use super::work::Work;
use crate::remove::{deletion, remove_all};

mod held;

use crate::{Applied, BreakAt, Cascade, CrossingAt, ExtendCurve, ExtendEnds, ExtendTill, TrialProbe, TrimAt, TrimPath};
use held::end_joined;

mod extend;
mod stands;
pub(super) use extend::{ExtendPlaces, extend, extend_places, extensions, power_trim};
pub use extend::{step_cuts, trail_crosses};
pub(super) use held::{EndPlace, places_the_end};

/// A place a curve is crossed: its parameter on the curve, the point, and the curve crossing it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Crossing {
    /// The parameter on the crossed curve.
    pub(super) t: f64,
    /// Where.
    pub(super) at: Point2,
    /// The curve that crosses it.
    pub(super) by: Id<EntityRec>,
}

/// Every place the other curves of the sketch cross the curve `entity`, in the order of its parameter.
pub(super) fn crossings(sketch: &SketchRec, entity: Id<EntityRec>) -> Vec<Crossing> {
    let Some(curve) = sketch.entities.get(entity).and_then(|e| sketch.curve(e)) else {
        return Vec::new();
    };
    let mut out: Vec<Crossing> = sketch
        .entities
        .iter()
        .filter(|e| e.id != entity)
        .filter_map(|e| sketch.curve(e).map(|c| (e.id, c)))
        .flat_map(|(by, other)| {
            curve.meet(&other, MeetReach::Stitch).into_iter().map(move |m| Crossing { t: m.on_first, at: m.at, by })
        })
        .collect();
    out.sort_by(|a, b| a.t.total_cmp(&b.t));
    out
}

/// The crossings inside an open curve: those at its ends cut nothing.
fn inner(curve: &Curve, all: Vec<Crossing>) -> Vec<Crossing> {
    let ends = curve.ends();
    all.into_iter()
        .filter(|c| {
            ends.is_none_or(|e| {
                c.at.distance(e.start) > tol::SAME_POINT.mm && c.at.distance(e.end) > tol::SAME_POINT.mm
            })
        })
        .collect()
}

/// What a trim of a curve at a place comes to.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum TrimPlan {
    /// No crossing bounds the piece: the whole curve goes.
    Whole,
    /// The piece from the start to the crossing goes.
    Head(Crossing),
    /// The piece from the crossing to the end goes.
    Tail(Crossing),
    /// The piece between two crossings goes.
    Middle {
        /// The crossing before the place.
        before: Crossing,
        /// The crossing after it.
        after: Crossing,
    },
}

/// What a trim of the curve `entity` near `near` takes away.
pub(super) fn trim_plan(sketch: &SketchRec, entity: Id<EntityRec>, near: Point2) -> Option<TrimPlan> {
    let curve = sketch.entities.get(entity).and_then(|e| sketch.curve(e))?;
    let t = curve.nearest(near).t;
    let all = inner(&curve, crossings(sketch, entity));
    let before = all.iter().rev().find(|c| c.t < t).copied();
    let after = all.iter().find(|c| c.t > t).copied();
    Some(if curve.is_closed() {
        let (Some(first), Some(last)) = (all.first(), all.last()) else {
            return Some(TrimPlan::Whole);
        };
        if all.len() < 2 {
            return Some(TrimPlan::Whole);
        }
        TrimPlan::Middle { before: before.unwrap_or(*last), after: after.unwrap_or(*first) }
    } else {
        match (before, after) {
            (None, None) => TrimPlan::Whole,
            (Some(b), None) => TrimPlan::Tail(b),
            (None, Some(a)) => TrimPlan::Head(a),
            (Some(b), Some(a)) => TrimPlan::Middle { before: b, after: a },
        }
    })
}

/// Trims a curve at a place, the ties it lays or gives other points judged by `probe` ([`stands::keep_what_holds`]).
pub(super) fn trim(edit: &mut Edit<'_>, op: TrimAt, probe: &dyn TrialProbe) -> Result<Applied, Refusal> {
    let mut applied = trim_one(edit, op)?;
    stands::keep_what_holds(edit, op.sketch, &mut applied, probe)?;
    Ok(applied)
}

/// Trims a curve at a place, every new end held on the curve that cut it.
fn trim_one(edit: &mut Edit<'_>, op: TrimAt) -> Result<Applied, Refusal> {
    let mut work = Work::open(edit, op.sketch)?;
    let plan = trim_plan(&work.sketch, op.entity, op.near).ok_or_else(super::refusals::no_size)?;
    let entity = work.sketch.entities.get(op.entity).cloned().ok_or_else(|| Refusal::gone(AnyId::Entity(op.entity)))?;
    let curve = work.sketch.curve(&entity).ok_or_else(super::refusals::no_size)?;
    let ends = ends_of(&entity.kind);
    let range = curve.range();
    let was = work.sketch.clone();
    let mut pieces = vec![op.entity];
    let mut gone = broken_figures(&work.sketch, &[op.entity]);
    match plan {
        TrimPlan::Whole => gone.push(AnyId::Entity(op.entity)),
        TrimPlan::Head(cut) => {
            let point = cut_point(&mut work, cut)?;
            relay_piece(
                &mut work,
                op.entity,
                &curve.piece(Span { from: cut.t, to: range.to }),
                Anchors { start: Some(point), end: ends.map(|e| e.end) },
            )?;
            if let Some(ends) = ends {
                lift(&mut work, PointMove { from: ends.start, to: point });
            }
        }
        TrimPlan::Tail(cut) => {
            let point = cut_point(&mut work, cut)?;
            relay_piece(
                &mut work,
                op.entity,
                &curve.piece(Span { from: range.from, to: cut.t }),
                Anchors { start: ends.map(|e| e.start), end: Some(point) },
            )?;
            if let Some(ends) = ends {
                lift(&mut work, PointMove { from: ends.end, to: point });
            }
        }
        TrimPlan::Middle { before, after } => {
            let first = cut_point(&mut work, before)?;
            let second = cut_point(&mut work, after)?;
            if curve.is_closed() {
                relay_piece(
                    &mut work,
                    op.entity,
                    &curve.piece(Span { from: after.t, to: before.t }),
                    Anchors { start: Some(second), end: Some(first) },
                )?;
            } else {
                relay_piece(
                    &mut work,
                    op.entity,
                    &curve.piece(Span { from: range.from, to: before.t }),
                    Anchors { start: ends.map(|e| e.start), end: Some(first) },
                )?;
                let rest = lay_beside(
                    &mut work,
                    &curve.piece(Span { from: after.t, to: range.to }),
                    Anchors { start: Some(second), end: ends.map(|e| e.end) },
                    &entity,
                )?;
                one_straight(&mut work, Pieces { kept: op.entity, rest })?;
                pieces.push(rest);
            }
        }
    }
    gone.extend(stands::settle_on_pieces(&mut work, stands::Cut { was: &was, pieces: &pieces }));
    let applied = work.close()?;
    finish(edit, applied, &Leftovers { sketch: op.sketch, gone: &gone, keep: &[] })
}

/// The two pieces a trim leaves of a curve.
#[derive(Clone, Copy)]
struct Pieces {
    /// The piece that keeps the curve's id.
    kept: Id<EntityRec>,
    /// The piece laid after it.
    rest: Id<EntityRec>,
}

/// Holds the two pieces a trim leaves of a line on one straight: the inner cut points held on the line through the
/// outermost points, which the solver cannot collapse (the residual is divided by the length). Laid free, a dimension
/// edited later spread them into a parallelogram and the notch between them flew away.
fn one_straight(work: &mut Work<'_, '_>, pieces: Pieces) -> Result<(), Refusal> {
    let Pieces { kept: first, rest: second } = pieces;
    let line = |e: Id<EntityRec>| match work.sketch.entities.get(e).map(|r| &r.kind) {
        Some(EntityKind::Line(line)) => Some(*line),
        Some(
            EntityKind::Arc(_) | EntityKind::Circle { .. } | EntityKind::Ellipse { .. } | EntityKind::Spline { .. },
        )
        | None => None,
    };
    if let (Some(a), Some(b)) = (line(first), line(second)) {
        let through = LinePoints { start: a.start, end: b.end };
        for point in [a.end, b.start] {
            if point != through.start && point != through.end {
                work.constraint(ConstraintKind::PointOnLine { point, line: through })?;
            }
        }
    }
    Ok(())
}

/// A new point at a crossing, held on the curve that made it.
fn cut_point(work: &mut Work<'_, '_>, cut: Crossing) -> Result<Id<SketchPointRec>, Refusal> {
    let point = work.point(cut.at)?;
    let by = work.sketch.entities.get(cut.by).map(|e| e.kind.clone());
    if let Some(kind) = by {
        work.constraint(point_on(&kind, cut.by, point))?;
    }
    Ok(point)
}

/// A point put in place of another.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct PointMove {
    /// The point that goes.
    from: Id<SketchPointRec>,
    /// The point that takes its place.
    to: Id<SketchPointRec>,
}

/// Moves the ties that are not dimensions from a point cut away to the new end that takes its place, but those that
/// only put the old end where it stood ([`places_the_end`]: a hold on a curve, at a middle, a coincidence with a point
/// that ends no curve): the new end is held on the curve that cut it, and the old end's hold on another curve, carried
/// over, contradicted it. Reported behaviour: a grid of lines trimmed twice along one row, the second trim carried the
/// first cut end's hold on the line x = 10 to its new end on the line x = 20, and the solve pulled both lines to
/// x = 16.
fn lift(work: &mut Work<'_, '_>, change: PointMove) {
    let PointMove { from, to } = change;
    let still = work.sketch.entities.iter().any(|e| e.kind.stands_on(|on| on == from));
    if still {
        return;
    }
    let ends_a_curve: BTreeSet<Id<SketchPointRec>> =
        work.sketch.entities.iter().flat_map(|e| e.kind.points()).collect();
    let place = EndPlace { end: from, ends_a_curve: &ends_a_curve };
    let ids: Vec<_> = work
        .sketch
        .constraints
        .iter()
        .filter(|c| c.dimension.is_none() && !places_the_end(&c.kind, place))
        .map(|c| c.id)
        .collect();
    let mut constraints = StoreEdit::over(&mut work.sketch.constraints);
    for id in ids {
        if let Some(c) = constraints.get_mut(id) {
            c.kind.each_point_mut(&mut |p| {
                if *p == from {
                    *p = to;
                }
            });
        }
    }
}

/// What a cut leaves to remove once the sketch is put back.
pub(super) struct Leftovers<'g> {
    /// The sketch.
    pub(super) sketch: Id<SketchRec>,
    /// The records the cut let go of.
    pub(super) gone: &'g [AnyId],
    /// The points kept though no curve stands on them (the sharp point of a rounded corner).
    pub(super) keep: &'g [Id<SketchPointRec>],
}

/// Makes one point of the points of curves the cut left standing in one place ([`weld_close`]), then removes what the
/// cut let go of from the sketch put back by `applied`, and the points no curve stands on any more that stood on a
/// curve before or were made by the edit: a lone point the person placed stays, one made for a dimension goes with it.
pub(super) fn finish(edit: &mut Edit<'_>, mut applied: Applied, left: &Leftovers<'_>) -> Result<Applied, Refusal> {
    let Leftovers { sketch, gone, keep } = *left;
    // a tie that tied a point to itself before the cut is not of the cut and stays
    let held = edit.base().view().sketch(sketch).map(tied_to_themselves).unwrap_or_default();
    let mut work = Work::open(edit, sketch)?;
    let welded = weld_close(&mut work, keep);
    // a tie moved with an end to the end of the piece it names holds that piece on itself
    let empty: Vec<AnyId> = tied_to_themselves(&work.sketch).into_iter().filter(|tie| !held.contains(tie)).collect();
    work.close()?;
    for point in welded.gone.iter().map(|p| AnyId::SketchPoint(*p)) {
        if applied.made.contains(&point) {
            applied.made.retain(|m| *m != point);
        } else {
            applied.removed.push(point);
        }
    }
    let mut roots: Vec<AnyId> = gone.to_vec();
    roots.extend(empty);
    roots.extend(left_alone(edit, left));
    let mut doomed = deletion(edit.view().as_view(), &roots, Cascade::Alone);
    let with_them = |s: &SketchRec| [middles_let_go(edit, s, &doomed), anchors_let_go(s, &doomed)].concat();
    let let_go = edit.view().sketch(sketch).map(with_them).unwrap_or_default();
    if !let_go.is_empty() {
        roots.extend(let_go);
        doomed = deletion(edit.view().as_view(), &roots, Cascade::Alone);
    }
    remove_all(edit, &doomed)?;
    applied.removed.extend(doomed);
    Ok(applied)
}

/// The points no curve stands on once those of `left` are gone, that stood on a curve before the edit or were made by
/// it, but those kept.
fn left_alone(edit: &Edit<'_>, left: &Leftovers<'_>) -> Vec<AnyId> {
    let base = edit.base().view();
    let was = base.sketch(left.sketch);
    let view = edit.view();
    let Some(now) = view.sketch(left.sketch) else { return Vec::new() };
    let going: BTreeSet<Id<EntityRec>> =
        left.gone.iter().filter_map(|g| if let AnyId::Entity(e) = g { Some(*e) } else { None }).collect();
    let used: BTreeSet<Id<SketchPointRec>> =
        now.entities.iter().filter(|e| !going.contains(&e.id)).flat_map(|e| e.kind.points()).collect();
    let placed = placed_alone(was);
    let alone = now.points.ids().filter(|p| !used.contains(p) && !now.frame.holds(*p) && !left.keep.contains(p));
    alone.filter(|p| !placed.contains(p)).map(AnyId::SketchPoint).collect()
}

/// The points no curve stood on before the edit: those the person placed, and the centres of rectangles.
fn placed_alone(was: Option<&SketchRec>) -> BTreeSet<Id<SketchPointRec>> {
    let Some(was) = was else { return BTreeSet::new() };
    let mut placed: BTreeSet<Id<SketchPointRec>> = was.points.ids().collect();
    for point in was.entities.iter().flat_map(|e| e.kind.points()) {
        placed.remove(&point);
    }
    placed
}

/// The middles the cut leaves holding nothing ([`lone_middles`]), but a point the person placed there and
/// the centre of a rectangle that stays one: the centre of a rectangle whose corner was trimmed away goes with the
/// corner.
fn middles_let_go(edit: &Edit<'_>, sketch: &SketchRec, doomed: &BTreeSet<AnyId>) -> Vec<AnyId> {
    let base = edit.base().view();
    let was = base.sketch(sketch.id);
    let mut stay = rectangle_centres(sketch, doomed);
    stay.extend(was.map(at_middles_of_lines).unwrap_or_default().intersection(&placed_alone(was)));
    lone_middles(sketch, doomed)
        .into_iter()
        .filter(|middle| !matches!(middle, AnyId::SketchPoint(point) if stay.contains(point)))
        .collect()
}

/// The points of `sketch` held at the middle of a line drawn in it. The centre of a rectangle is held at the middle of
/// its diagonal, and none is drawn there unless the rectangle was asked with its diagonals.
fn at_middles_of_lines(sketch: &SketchRec) -> BTreeSet<Id<SketchPointRec>> {
    let drawn = |line: LinePoints| sketch.entities.iter().any(|e| is_line_between(&e.kind, line));
    let held = |kind: &ConstraintKind| {
        if let ConstraintKind::Midpoint { point, of } = kind { drawn(*of).then_some(*point) } else { None }
    };
    let centres = rectangle_centres(sketch, &BTreeSet::new());
    sketch.constraints.iter().filter_map(|c| held(&c.kind)).filter(|point| !centres.contains(point)).collect()
}

/// The centres of the rectangles of `sketch` that are not among the `doomed`.
fn rectangle_centres(sketch: &SketchRec, doomed: &BTreeSet<AnyId>) -> BTreeSet<Id<SketchPointRec>> {
    sketch
        .figures
        .iter()
        .filter(|figure| !doomed.contains(&AnyId::Figure(figure.id)))
        .filter_map(|figure| match &figure.shape {
            FigureShape::Rectangle(frame) => Some(frame.centre),
            FigureShape::Polygon(_) | FigureShape::Slot => None,
        })
        .collect()
}

/// Breaks a curve in two at a point; a closed curve is broken there and half way round.
pub(super) fn break_at(edit: &mut Edit<'_>, op: BreakAt) -> Result<Applied, Refusal> {
    let mut work = Work::open(edit, op.sketch)?;
    let split = split(&mut work, op.entity, op.at)?;
    let applied = work.close()?;
    finish(edit, applied, &Leftovers { sketch: op.sketch, gone: &split.untrue, keep: &[] })
}

/// A curve split in two.
pub(super) struct Split {
    /// The point the two pieces share.
    pub(super) point: Id<SketchPointRec>,
    /// The ties true of neither piece, to be let go.
    pub(super) untrue: Vec<AnyId>,
}

/// Splits a curve at the place nearest `at`. The halves of a line keep what
/// held it level or upright: left on the line's far ends only, the point between was free to leave the line - two
/// constraints and seven freedoms where there are three and six.
pub(super) fn split(work: &mut Work<'_, '_>, entity: Id<EntityRec>, at: Point2) -> Result<Split, Refusal> {
    let was = work.sketch.clone();
    let record = work.sketch.entities.get(entity).cloned().ok_or_else(|| Refusal::gone(AnyId::Entity(entity)))?;
    let curve = work.sketch.curve(&record).ok_or_else(super::refusals::no_size)?;
    let t = curve.nearest(at).t;
    let range = curve.range();
    let point = work.point(curve.at(t))?;
    let rest = if let Some(ends) = ends_of(&record.kind) {
        relay_piece(
            work,
            entity,
            &curve.piece(Span { from: range.from, to: t }),
            Anchors { start: Some(ends.start), end: Some(point) },
        )?;
        let rest = lay_beside(
            work,
            &curve.piece(Span { from: t, to: range.to }),
            Anchors { start: Some(point), end: Some(ends.end) },
            &record,
        )?;
        if matches!(record.kind, EntityKind::Line(_)) {
            level_halves(work, Halves { start: ends.start, middle: point, end: ends.end })?;
        }
        rest
    } else {
        let half = half_way(&curve, t);
        let other = work.point(curve.at(half))?;
        relay_piece(
            work,
            entity,
            &curve.piece(Span { from: t, to: half }),
            Anchors { start: Some(point), end: Some(other) },
        )?;
        lay_beside(
            work,
            &curve.piece(Span { from: half, to: t }),
            Anchors { start: Some(other), end: Some(point) },
            &record,
        )?
    };
    let untrue = stands::settle_on_pieces(work, stands::Cut { was: &was, pieces: &[entity, rest] });
    Ok(Split { point, untrue })
}

/// The place half way round a closed curve from the place `t`: where a closed curve broken at `t` is broken too, so it
/// falls into two pieces with ends.
pub(super) fn half_way(curve: &Curve, t: f64) -> f64 {
    let range = curve.range();
    let width = range.to - range.from;
    range.from + (t - range.from + 0.5 * width).rem_euclid(width)
}

/// The places of the sheet a break of `op` cuts its curve at: the place of the curve nearest the point asked, and on a
/// closed curve the place half way round from it, as [`split`] cuts it. Nothing at an end of the curve, where a break
/// cuts nothing and is refused, or for a curve that is not there.
pub(super) fn break_places(sketch: &SketchRec, op: &BreakAt) -> Vec<Point2> {
    let Some(record) = sketch.entities.get(op.entity) else { return Vec::new() };
    let Some(curve) = sketch.curve(record) else { return Vec::new() };
    if at_an_end(sketch, op.entity, op.at) {
        return Vec::new();
    }
    let t = curve.nearest(op.at).t;
    let mut places = vec![curve.at(t)];
    if ends_of(&record.kind).is_none() {
        places.push(curve.at(half_way(&curve, t)));
    }
    places
}

/// The three points of a line broken in two: its ends and the point between the halves.
#[derive(Clone, Copy)]
struct Halves {
    /// The start of the line.
    start: Id<SketchPointRec>,
    /// The point the halves share.
    middle: Id<SketchPointRec>,
    /// The end of the line.
    end: Id<SketchPointRec>,
}

/// Gives the second half of a broken line the level or upright tie the first half carried from the whole line.
fn level_halves(work: &mut Work<'_, '_>, halves: Halves) -> Result<(), Refusal> {
    let Halves { start, middle, end } = halves;
    let first =
        |a: Id<SketchPointRec>, b: Id<SketchPointRec>| (a == start && b == middle) || (a == middle && b == start);
    let ties: Vec<ConstraintKind> = work
        .sketch
        .constraints
        .iter()
        .filter_map(|c| {
            if let ConstraintKind::Horizontal { first: a, second: b } = c.kind
                && first(a, b)
            {
                Some(ConstraintKind::Horizontal { first: middle, second: end })
            } else if let ConstraintKind::Vertical { first: a, second: b } = c.kind
                && first(a, b)
            {
                Some(ConstraintKind::Vertical { first: middle, second: end })
            } else {
                None
            }
        })
        .collect();
    for tie in ties {
        work.constraint(tie)?;
    }
    Ok(())
}

/// Whether a place of a curve is at one of its ends, where a break cuts nothing.
pub(super) fn at_an_end(sketch: &SketchRec, entity: Id<EntityRec>, at: Point2) -> bool {
    let Some(curve) = sketch.entities.get(entity).and_then(|e| sketch.curve(e)) else {
        return true;
    };
    let p = curve.nearest(at).point;
    curve.ends().is_some_and(|e| p.distance(e.start) <= tol::SAME_POINT.mm || p.distance(e.end) <= tol::SAME_POINT.mm)
}

/// THE CROSSING A CUT AT A CROSSING CUTS: the crossing of the two curves nearest `op.near`, refused where there is
/// none or where it is an end of both - two curves that only meet there are cut nowhere. The check of the cut and the
/// cut ask it alike.
pub(super) fn crossing_to_cut(sketch: &SketchRec, op: CrossingAt) -> Result<Point2, Refusal> {
    let at = crossing_of(sketch, op).ok_or_else(super::refusals::no_crossing)?;
    if at_an_end(sketch, op.first, at) && at_an_end(sketch, op.second, at) {
        return Err(super::refusals::no_crossing());
    }
    Ok(at)
}

/// The crossing of two curves nearest a point.
pub(super) fn crossing_of(sketch: &SketchRec, op: CrossingAt) -> Option<Point2> {
    let first = sketch.entities.get(op.first).and_then(|e| sketch.curve(e))?;
    let second = sketch.entities.get(op.second).and_then(|e| sketch.curve(e))?;
    first
        .meet(&second, MeetReach::Stitch)
        .into_iter()
        .map(|m| m.at)
        .min_by(|a, b| a.distance(op.near).total_cmp(&b.distance(op.near)))
}

/// Cuts two curves where they cross, both pieces of each meeting at one point there; a curve the crossing is an end
/// of is not cut, its end taken as the shared point. Refused where the crossing is an end of both: two curves that
/// only meet there are cut nowhere.
pub(super) fn cut_at_crossing(edit: &mut Edit<'_>, op: CrossingAt) -> Result<Applied, Refusal> {
    let mut work = Work::open(edit, op.sketch)?;
    let at = crossing_to_cut(&work.sketch, op)?;
    let mut gone = broken_figures(&work.sketch, &[op.first, op.second]);
    let through = cut_through(&mut work, op, at)?;
    gone.extend(through.dropped);
    let applied = work.close()?;
    finish(edit, applied, &Leftovers { sketch: op.sketch, gone: &gone, keep: &[] })
}

/// A FIGURE WHOSE CURVE A CUT REPLACED IS A FIGURE NO MORE: a polygon or a slot a side or an end of which is trimmed or
/// cut loses its record and the constraints it held itself by, its curves left plain. A rectangle stays one, held by
/// the turns of its sides on its corners.
fn broken_figures(sketch: &SketchRec, cut: &[Id<EntityRec>]) -> Vec<AnyId> {
    let mut out = Vec::new();
    for figure in sketch.figures.iter() {
        let plain = matches!(figure.shape, FigureShape::Polygon(_) | FigureShape::Slot);
        if plain && figure.curves.iter().any(|c| cut.contains(c)) {
            out.push(AnyId::Figure(figure.id));
            out.extend(figure.own.iter().map(|c| AnyId::Constraint(*c)));
        }
    }
    out
}

/// Two curves cut at their crossing.
pub(super) struct Through {
    /// The point the pieces share.
    pub(super) point: Id<SketchPointRec>,
    /// The pieces of the first curve that end at the point.
    pub(super) first: Vec<Id<EntityRec>>,
    /// The pieces of the second curve that end at the point.
    pub(super) second: Vec<Id<EntityRec>>,
    /// The constraints the meeting of the two ends left tying a point to itself, and those true of no piece.
    pub(super) dropped: Vec<AnyId>,
}

/// Cuts the curves `op.first` and `op.second` at their crossing `at`, in the working copy: each one the crossing is
/// not an end of is split there, and the two points at the crossing are made one ([`super::merge`]), or
/// held coincident where they stay two.
pub(super) fn cut_through(work: &mut Work<'_, '_>, op: CrossingAt, at: Point2) -> Result<Through, Refusal> {
    let first = cut_one(work, op.first, at)?;
    let second = cut_one(work, op.second, at)?;
    let mut dropped: Vec<AnyId> = first.untrue.into_iter().chain(second.untrue).collect();
    let point = if first.point == second.point {
        first.point
    } else if let Some(made_one) = merge_of(&work.sketch, Meet { first: first.point, second: second.point }) {
        dropped.extend(merge(work, made_one));
        made_one.keep
    } else {
        work.constraint(ConstraintKind::Coincident { first: first.point, second: second.point })?;
        first.point
    };
    Ok(Through { point, first: first.pieces, second: second.pieces, dropped })
}

/// One curve cut at a crossing: the point there and the pieces ending at it.
struct OneCut {
    /// The point at the crossing.
    point: Id<SketchPointRec>,
    /// The pieces ending there.
    pieces: Vec<Id<EntityRec>>,
    /// The ties true of neither piece.
    untrue: Vec<AnyId>,
}

/// Cuts one curve at `at`, or takes its end standing there.
fn cut_one(work: &mut Work<'_, '_>, entity: Id<EntityRec>, at: Point2) -> Result<OneCut, Refusal> {
    let end = work
        .sketch
        .entities
        .get(entity)
        .and_then(|e| ends_of(&e.kind))
        .and_then(|ends| work.standing_at([ends.start, ends.end], at));
    if let Some(point) = end {
        return Ok(OneCut { point, pieces: vec![entity], untrue: Vec::new() });
    }
    let before: BTreeSet<Id<EntityRec>> = work.sketch.entities.ids().collect();
    let Split { point, untrue } = split(work, entity, at)?;
    let mut pieces = vec![entity];
    pieces.extend(work.sketch.entities.ids().filter(|e| !before.contains(e)));
    Ok(OneCut { point, pieces, untrue })
}
