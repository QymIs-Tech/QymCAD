//! Two points of a sketch made one: what a coincidence of two ends of curves asked by the person is written as
//! ([`join_of`]), and what a cut at a crossing does with the ends that meet there. Every curve, constraint, figure, projection and offset that named
//! the point that goes names the one that stays, through the document's one remap of references
//! ([`qymcad_doc::Record::remap`]); a constraint left tying a point to itself goes. Held as one point, the two cannot
//! drift apart by a solve's residual, and a corner drawn by two lines is a corner of the regions.
//!
//! After a cut, the points of curves standing within [`tol::WELD`] of each other are made one the same way
//! ([`weld_close`]): a trim whose cut lands on the end of the curve that cut it, a break at the end of a curve touching
//! the one broken, leave two points in one place, and a corner of two points is no corner of the regions or of a
//! rounding.
//!
//! A stitch the person asks makes one the points standing within its reach the same way ([`weld_within`]), the ends of
//! curves by the origin with it, taking only the pairs after which a sketch that solved still solves.
//!
//! Some pairs stay two points held by a coincidence: two centres (every round curve owns its centre, which carries its
//! radius in the solve), the two ends of one curve (it would have no size), a point of the axes' frame (the anchor and
//! the guides are nobody's geometry), and two driven points (each follows its own source).

use std::collections::BTreeSet;

use qymcad_curve2::weld::Grid;
use qymcad_doc::{
    AnyId, ConstraintKind, CurveRef, EllipseFrame, EntityKind, EntityRec, Evaluation, Id, IdMap, IdMove, LinePoints,
    Record, SketchPointRec, SketchRec, StoreEdit,
};
use qymcad_math::{Length, tol};

use crate::TrialProbe;

use super::carry::each_line_mut;
use super::work::Work;

/// Two points to make one.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Merge {
    /// The point that stays, where it stands.
    pub(super) keep: Id<SketchPointRec>,
    /// The point that goes.
    pub(super) gone: Id<SketchPointRec>,
}

/// Whether a point is driven: laid from a source (a projection that follows its body, an offset copy), never moved by a
/// solve.
fn driven(sketch: &SketchRec, point: Id<SketchPointRec>) -> bool {
    let of_copy = |copies: &[Id<EntityRec>]| {
        copies.iter().filter_map(|c| sketch.entities.get(*c)).any(|e| e.kind.stands_on(|on| on == point))
    };
    sketch.projections.iter().any(|p| super::project::drives(p) && p.points.contains(&point))
        || sketch.offsets.iter().any(|o| of_copy(&o.copies))
}

/// Two points asked to stand at one place, in the order they were named.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Meet {
    /// The point named first.
    pub(super) first: Id<SketchPointRec>,
    /// The point named second.
    pub(super) second: Id<SketchPointRec>,
}

/// The two points a cut makes one where they stand together, the one that stays first: the origin, else a driven
/// point, else the point named first. `None` where they stay two points held by a coincidence. A coincidence the
/// person asks for makes two points one by [`join_of`].
pub(super) fn merge_of(sketch: &SketchRec, meet: Meet) -> Option<Merge> {
    let Meet { first, second } = meet;
    let frame = sketch.frame;
    let axes = [frame.anchor, frame.x_guide, frame.y_guide];
    if first == second || axes.contains(&first) || axes.contains(&second) {
        return None;
    }
    if !sketch.points.contains(first) || !sketch.points.contains(second) {
        return None;
    }
    let centre = |p| sketch.entities.iter().any(|e| e.kind.round_centre() == Some(p));
    let one_curve = sketch.entities.iter().any(|e| {
        let on = e.kind.points();
        on.contains(&first) && on.contains(&second)
    });
    if (centre(first) && centre(second)) || one_curve {
        return None;
    }
    let (a, b) = (driven(sketch, first), driven(sketch, second));
    if a && b {
        return None;
    }
    if second == frame.origin || (b && first != frame.origin) {
        Some(Merge { keep: second, gone: first })
    } else {
        Some(Merge { keep: first, gone: second })
    }
}

/// TWO ENDS OF CURVES A COINCIDENCE TIES ARE ONE POINT: the corner they make is a corner as a point both curves end at
/// is, and a fillet, a chamfer and a contour take it so. The point named first stays. `None` where they are not two
/// ends of curves (a lone point, a centre), are both ends of one curve, or one cannot move - a point of the frame (the
/// frame of reference is never adopted as somebody's geometry), a driven point: they stay two points held by the
/// coincidence. Reported behaviour: two lines, their ends tied by a coincidence, could not be rounded or chamfered in
/// the corner they made - the corner was two points, and no curve ended at either with another.
pub(super) fn join_of(sketch: &SketchRec, meet: Meet) -> Option<Merge> {
    let Meet { first, second } = meet;
    let ending = |p: Id<SketchPointRec>| -> Vec<Id<EntityRec>> {
        sketch
            .entities
            .iter()
            .filter(|e| super::geometry::ends_of(&e.kind).is_some_and(|ends| ends.has(p)))
            .map(|e| e.id)
            .collect()
    };
    let (at_first, at_second) = (ending(first), ending(second));
    let fixed = |p: Id<SketchPointRec>| sketch.frame.holds(p) || driven(sketch, p);
    let shared = at_first.iter().any(|e| at_second.contains(e));
    if first == second || at_first.is_empty() || at_second.is_empty() || shared || fixed(first) || fixed(second) {
        return None;
    }
    Some(Merge { keep: first, gone: second })
}

/// Where two points made one by a coincidence stand: where a solve of the coincidence brings them, half way between
/// them, or where a pinned one of them stands.
pub(super) fn meeting_place(sketch: &SketchRec, merge: Merge) -> Option<qymcad_math::Point2> {
    let at = |p: Id<SketchPointRec>| sketch.point_at(p);
    let pinned = |p: Id<SketchPointRec>| {
        sketch.constraints.iter().any(|c| matches!(c.kind, ConstraintKind::Fixed { point } if point == p))
    };
    let (keep, gone) = (at(merge.keep)?, at(merge.gone)?);
    Some(if pinned(merge.keep) {
        keep
    } else if pinned(merge.gone) {
        gone
    } else {
        keep.lerp(gone, 0.5)
    })
}

/// Makes the two points one: the point that goes leaves the sketch and every reference to it names the one that stays.
/// Answers the constraints left tying a point to itself, for the delete policy once the sketch is put back.
pub(super) fn merge(work: &mut Work<'_, '_>, merge: Merge) -> Vec<AnyId> {
    merge_in(&mut work.sketch, merge)
}

/// [`merge`] on a sketch record.
fn merge_in(sketch: &mut SketchRec, merge: Merge) -> Vec<AnyId> {
    let _gone = StoreEdit::over(&mut sketch.points).remove(merge.gone);
    let mut map = IdMap::default();
    map.insert(IdMove { from: merge.gone, to: merge.keep });
    sketch.remap(&map);
    tied_to_themselves(sketch)
}

/// Every constraint of `sketch` that ties a point to itself or to a curve it is a point of ([`degenerate`]): what a
/// merge or a curve laid again by other points leaves holding nothing.
pub(super) fn tied_to_themselves(sketch: &SketchRec) -> Vec<AnyId> {
    sketch.constraints.iter().filter(|c| degenerate(sketch, &c.kind)).map(|c| AnyId::Constraint(c.id)).collect()
}

/// What a weld of close points did.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(super) struct Welded {
    /// The points made one with another and gone.
    pub(super) gone: Vec<Id<SketchPointRec>>,
    /// The constraints left tying a point to itself, for the delete policy once the sketch is put back.
    pub(super) dropped: Vec<AnyId>,
}

/// Makes one point of every two points of curves standing within [`tol::WELD`] of each other, by [`merge_of`] and
/// [`merge`]: the pairs it keeps two stay two. The frame is left out (geometry is glued to the origin only by a
/// coincidence the person asks for, or a stitch), and so are the points of `apart` (the sharp point a rounding keeps).
pub(super) fn weld_close(work: &mut Work<'_, '_>, apart: &[Id<SketchPointRec>]) -> Welded {
    weld_pass(&mut work.sketch, apart, Reach { within: tol::WELD, takes: Takes::Every, origin: Origin::Apart })
}

/// A STITCH: the points of curves standing within `within` of each other made one, the ends of curves by the origin
/// made one with it: what a stitch of a sketch asks with the reach the person's pointer has on the sheet. A sketch that
/// solved before (with the numbers of `evaluation`, asked of `probe`) is stitched only by pairs after which it still
/// solves; one that did not solve takes every pair. Reported behaviour: the ends drawn 0.7 above the points of the frame
/// were stitched to each other, two level lines given one end at two heights, the sketch no longer solved and the whole
/// stitch was refused.
pub(super) fn weld_within(
    work: &mut Work<'_, '_>,
    within: Length,
    evaluation: &Evaluation,
    probe: &dyn TrialProbe,
) -> Welded {
    stitch_in(&mut work.sketch, within, evaluation, probe)
}

/// HOW MANY POINTS A STITCH OF `sketch` WITHIN `within` WOULD MAKE ONE WITH ANOTHER, the sketch left as it is: the
/// count the released panel said after its stitch ("Points stitched: n"), read before the step is asked, so a stitch
/// that finds nothing is said and asks no step. The pairs are those the stitch takes ([`weld_within`]).
#[must_use]
pub fn stitched_points(sketch: &SketchRec, within: Length, evaluation: &Evaluation, probe: &dyn TrialProbe) -> usize {
    let mut copy = sketch.clone();
    stitch_in(&mut copy, within, evaluation, probe).gone.len()
}

/// [`weld_within`] on a sketch record. Every pair is tried at once first, one solve: where the sketch solves with all
/// of them one, that is the stitch whether the sketch solved before or not (one that did not takes every pair), and
/// the sketch as it stands is not solved at all - a solve of the whole sketch less for the count of the panel and
/// for the step alike. Only where that does not solve is the sketch as it stands asked: one that solved goes pair by
/// pair, a solve each (a curve holds itself by rows no constraint names, an arc its ends on its circle, so no pair is
/// taken unasked); one that did not takes every pair.
fn stitch_in(sketch: &mut SketchRec, within: Length, evaluation: &Evaluation, probe: &dyn TrialProbe) -> Welded {
    let solves = |s: &SketchRec| super::solve::solves(s, evaluation, probe);
    let reach = Reach { within, takes: Takes::Every, origin: Origin::Joined };
    let mut all = sketch.clone();
    let welded = weld_pass(&mut all, &[], reach);
    let mut tried = all.clone();
    without(&mut tried, &welded.dropped);
    if solves(&tried) || !solves(sketch) {
        *sketch = all;
        return welded;
    }
    weld_pass(sketch, &[], Reach { takes: Takes::Solving(&solves), ..reach })
}

/// How far a weld reaches, which of the pairs within it it takes, and whether the origin is one of the points.
#[derive(Clone, Copy)]
struct Reach<'s> {
    within: Length,
    takes: Takes<'s>,
    origin: Origin,
}

/// Whether a weld brings the ends of curves by the origin to it.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Origin {
    /// The frame is left out.
    Apart,
    /// An end of a curve within reach of the origin, not on it already and not held (pinned, laid by a projection or
    /// an offset), is made one with it. The guides of the axes are marks a unit off the origin, no geometry: nothing
    /// comes to them. A point drawn on the origin stands there of its own: drawing gave it a point of its own, and the
    /// person did not tie it.
    Joined,
}

/// Which pairs within reach a weld makes one.
#[derive(Clone, Copy)]
enum Takes<'s> {
    /// Every pair [`merge_of`] lets be one.
    Every,
    /// Only pairs after which the sketch still solves, by the check given, pair by pair (a stitch tries them all at
    /// once before, [`stitch_in`]).
    Solving(&'s dyn Fn(&SketchRec) -> bool),
}

/// A sketch as it stands once the points `merge` makes one are one and the constraints the merge left tying a point
/// to itself are gone, as a stitch leaves it.
fn merged(sketch: &SketchRec, merge: Merge) -> SketchRec {
    let mut trial = sketch.clone();
    let dropped = merge_in(&mut trial, merge);
    without(&mut trial, &dropped);
    trial
}

/// `sketch` without the constraints of `dropped`.
fn without(sketch: &mut SketchRec, dropped: &[AnyId]) {
    let mut constraints = StoreEdit::over(&mut sketch.constraints);
    for id in dropped {
        if let AnyId::Constraint(c) = id {
            let _gone = constraints.remove(*c);
        }
    }
}

/// One pass of a weld over the points of curves: first the points of curves with each other, then, when the origin is
/// joined, the ends of curves left within reach of it with the origin. In that order a point the origin does not take
/// (held, no end, or drawn on the origin) is still made one with a point beside it: an end drawn on the origin and an
/// end 0.5 from it are one point, and a free end beside a pinned one goes to the pinned one, not to the origin.
fn weld_pass(sketch: &mut SketchRec, apart: &[Id<SketchPointRec>], reach: Reach<'_>) -> Welded {
    let mut welded = Welded::default();
    let standing: BTreeSet<Id<SketchPointRec>> = sketch
        .entities
        .iter()
        .flat_map(|e| e.kind.points())
        .filter(|p| !sketch.frame.holds(*p) && !apart.contains(p))
        .collect();
    let mut grid = Grid::new(reach.within);
    let mut kept: Vec<Id<SketchPointRec>> = Vec::new();
    // a point its neighbour would not be made one with: the origin may still take it
    let mut refused: Vec<Id<SketchPointRec>> = Vec::new();
    for point in standing {
        let Some(at) = sketch.point_at(point) else {
            continue;
        };
        let Ok(slot) = grid.weld(at) else {
            continue;
        };
        let Some(first) = kept.get(slot.index()).copied() else {
            kept.push(point);
            continue;
        };
        match take(sketch, Meet { first, second: point }, reach.takes, &mut welded) {
            Some(keep) => {
                if let Some(slot) = kept.get_mut(slot.index()) {
                    *slot = keep;
                }
            }
            None => refused.push(point),
        }
    }
    if reach.origin == Origin::Joined {
        kept.extend(refused);
        to_the_origin(sketch, &kept, reach, &mut welded);
    }
    welded
}

/// The ends of curves among `kept` within reach of the origin made one with it, each by `reach.takes`: an end not held
/// (pinned, laid by a projection or an offset) and not on the origin already.
fn to_the_origin(sketch: &mut SketchRec, kept: &[Id<SketchPointRec>], reach: Reach<'_>, welded: &mut Welded) {
    let origin = sketch.frame.origin;
    let Some(at_origin) = sketch.point_at(origin) else {
        return;
    };
    let held = super::translate::held_points(sketch);
    let ends: BTreeSet<Id<SketchPointRec>> = sketch
        .entities
        .iter()
        .filter_map(|e| super::geometry::ends_of(&e.kind))
        .flat_map(|ends| [ends.start, ends.end])
        .collect();
    for point in kept {
        let Some(at) = sketch.point_at(*point) else {
            continue;
        };
        let apart = at_origin.distance(at);
        if held.contains(point) || !ends.contains(point) || apart <= tol::SAME_POINT.mm || apart >= reach.within.mm {
            continue;
        }
        let _keep = take(sketch, Meet { first: origin, second: *point }, reach.takes, welded);
    }
}

/// The two points of `meet` made one where [`merge_of`] lets them be one and `takes` takes the pair: the point kept,
/// the point gone and the constraints left tying a point to itself written into `welded`.
fn take(sketch: &mut SketchRec, meet: Meet, takes: Takes<'_>, welded: &mut Welded) -> Option<Id<SketchPointRec>> {
    let made_one = merge_of(sketch, meet)?;
    let takes_it = match takes {
        Takes::Every => true,
        Takes::Solving(solves) => solves(&merged(sketch, made_one)),
    };
    if !takes_it {
        return None;
    }
    welded.dropped.extend(merge_in(sketch, made_one));
    welded.gone.push(made_one.gone);
    Some(made_one.keep)
}

/// Whether a constraint ties a point to itself: a pair of one point, a line from a point to itself, a point held on
/// a line it ends, on a circle or an ellipse an arc of which ends there, on a spline it is a node of. The curve holds
/// its own points: a corner of two curves trimmed at one crossing kept both ties of its ends to them, and both were
/// redundant.
fn degenerate(sketch: &SketchRec, kind: &ConstraintKind) -> bool {
    let line = |l: &LinePoints| l.start == l.end;
    let mut lines = false;
    each_line_mut(&mut kind.clone(), &mut |l| lines |= line(l));
    lines
        || match kind {
            ConstraintKind::Horizontal { first, second }
            | ConstraintKind::Vertical { first, second }
            | ConstraintKind::Coincident { first, second }
            | ConstraintKind::Distance { first, second, .. }
            | ConstraintKind::Concentric { first_centre: first, second_centre: second }
            | ConstraintKind::EqualRadius { first_centre: first, second_centre: second }
            | ConstraintKind::CircleTangent { first_centre: first, second_centre: second, .. } => first == second,
            ConstraintKind::Equal { first, second } => line(first) || line(second),
            ConstraintKind::Midpoint { point, of } => line(of) || *point == of.start || *point == of.end,
            ConstraintKind::PointOnLine { point, line: on } => *point == on.start || *point == on.end,
            ConstraintKind::PointOnCircle { point, centre } => {
                on_its_own_curve(sketch, *point, &CurveRef::Round { centre: *centre })
            }
            ConstraintKind::PointOnEllipse { point, ellipse } => ends_one_of_oval(sketch, *point, ellipse),
            ConstraintKind::PointOnCurve { point, curve } => on_its_own_curve(sketch, *point, curve),
            ConstraintKind::Fixed { .. }
            | ConstraintKind::FixedRadius { .. }
            | ConstraintKind::Orientation { .. }
            | ConstraintKind::Parallel { .. }
            | ConstraintKind::Perpendicular { .. }
            | ConstraintKind::Collinear { .. }
            | ConstraintKind::Angle { .. }
            | ConstraintKind::MidpointOnArc { .. }
            | ConstraintKind::Tangent { .. }
            | ConstraintKind::Symmetric { .. }
            | ConstraintKind::TangentCurves { .. }
            | ConstraintKind::AngleLines { .. }
            | ConstraintKind::Diameter { .. }
            | ConstraintKind::DistancePL { .. }
            | ConstraintKind::EdgeDistance { .. }
            | ConstraintKind::CurveDistance { .. }
            | ConstraintKind::ArcLength { .. } => false,
        }
}

/// Whether `point` is an end or a node of a curve lying on `curve`.
fn on_its_own_curve(sketch: &SketchRec, point: Id<SketchPointRec>, curve: &CurveRef) -> bool {
    match curve {
        CurveRef::Point { point: other } => point == *other,
        CurveRef::Line(line) => point == line.start || point == line.end,
        CurveRef::Round { centre } => {
            ends_one(sketch, point, |kind| matches!(kind, EntityKind::Arc(arc) if arc.centre == *centre))
        }
        CurveRef::Arc(arc) => point == arc.start || point == arc.end,
        CurveRef::Oval { ellipse, .. } => ends_one_of_oval(sketch, point, ellipse),
        CurveRef::Spline { curve } => sketch.entities.get(*curve).is_some_and(|e| e.kind.points().contains(&point)),
    }
}

/// Whether `point` is an end of an arc of the ellipse `oval`.
fn ends_one_of_oval(sketch: &SketchRec, point: Id<SketchPointRec>, oval: &EllipseFrame) -> bool {
    ends_one(sketch, point, |kind| matches!(kind, EntityKind::Ellipse { frame, .. } if frame == oval))
}

/// Whether `point` is an end of a curve `of_kind` takes.
fn ends_one(sketch: &SketchRec, point: Id<SketchPointRec>, of_kind: impl Fn(&EntityKind) -> bool) -> bool {
    let ends = |entity: &EntityRec| super::geometry::ends_of(&entity.kind).is_some_and(|ends| ends.has(point));
    sketch.entities.iter().any(|entity| of_kind(&entity.kind) && ends(entity))
}
