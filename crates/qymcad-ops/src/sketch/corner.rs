//! Corners rounded or bevelled: at a point where two curves end, at a pair of curves joined at an end or crossing each
//! other ([`super::crossing`]), at a set of points, at every corner of the sketch. A set is cut all or none: every
//! corner is worked out before one is written, and a corner where the rounding or the bevel does not fit refuses the
//! whole set, named. The places come from [`qymcad_curve2::rounding`] and [`qymcad_curve2::chamfer`], the one corner
//! door, for curves of any kind.
//!
//! The two curves are laid again short of the corner under their ids, and the ties that named them go with them
//! ([`super::carry`]); the arc or the bevel line joins their new ends and a rounding touches them. The sharp corner
//! stays as a point held where each side went on (on the line of a line, the circle of an arc, the ellipse of an arc of
//! one), so the ties and dimensions that stood on the corner keep standing; a bevel keeps its legs as dimensions from
//! the sharp, so its size can be changed afterwards whatever the curves. A point on a spline stops at its end, so the
//! sharp of a rounding is held on the way a spline went on by the line square to the radius there, and the sharp of a
//! bevel is held by the other side and the legs. A side the cut takes whole (its far end where the cut meets it) goes.

use std::collections::BTreeSet;

use qymcad_curve2::{
    ArmPair, ChamferLegs, Curve, End, MeetReach, RoundingMeasure, Span, chamfer, radius_measuring, rounding,
};
use qymcad_doc::{
    AnyId, ConstraintKind, DimLabel, DimMode, Dimension, DistanceAxis, Edit, EntityKind, EntityRec, EntityUse, Id,
    LabelAlong, LabelStand, LinePoints, Refusal, RoundSize, SketchPointRec, SketchRec, StoreEdit, Turning, ValueInput,
};
use qymcad_math::{Angle, Best, Length, Point2, tol};

use super::crossing::{arms_at, corner_of, drop_beyond};
use super::cut::cut_through;
use super::draw::{Touching, default_label, point_on, tangency};
use super::geometry::ends_of;
use super::lay::{Anchors, relay};
use super::work::Work;
use crate::{Applied, CornerCrossing, CornerCut, CornerSet, CornerTool, CrossingAt};

mod held;
mod stretched;
use held::{Leg, Sharp, Shorten, SideCut, carry_equal, hold_sharp, leg, shorten};
pub(super) use held::{leg_end, leg_to, line_points};
pub(super) use stretched::{Touches, arc_between};

/// Two curves leaving a point along one straight within this much of a turn make no corner: what a solve leaves at a
/// tangency is within 1e-6 of a turn, and a rounding of a straight run has nowhere to stand.
const SMOOTH_JOIN: f64 = 1e-6;

/// A corner: the point two curves end at, and the two curves.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Corner {
    /// The point.
    pub(super) point: Id<SketchPointRec>,
    /// The first curve.
    pub(super) first: Id<EntityRec>,
    /// The second curve.
    pub(super) second: Id<EntityRec>,
}

/// A corner a set names: where two curves end, or at the crossing of two curves, which is cut there first.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum Asked {
    /// The corner at a point two curves end at.
    At(Corner),
    /// The corner of the quarter of a crossing a point stands in.
    Crossing(CrossingAt),
}

impl Asked {
    /// The point a refusal of the corner is placed at; a crossing has none yet.
    pub(super) fn place(&self) -> Option<Id<SketchPointRec>> {
        match self {
            Asked::At(corner) => Some(corner.point),
            Asked::Crossing(_) => None,
        }
    }
}

/// The curves of the sketch that end at `point`, a construction line left out: the diagonals of a rectangle drawn from
/// its centre end at its corners and are no side to round. Reported behaviour: a corner of such a rectangle could not
/// be rounded by its point, only by picking its two sides. THE door for the sides of a corner at a point: the
/// operation and the sketch's corner tools read it alike.
#[must_use]
pub fn curves_ending_at(sketch: &SketchRec, point: Id<SketchPointRec>) -> Vec<Id<EntityRec>> {
    sketch
        .entities
        .iter()
        .filter(|e| e.usage != EntityUse::Construction)
        .filter(|e| ends_of(&e.kind).is_some_and(|ends| ends.has(point)))
        .map(|e| e.id)
        .collect()
}

/// The corner at a point: exactly two curves end there and do not go on along one straight through it.
fn corner_at(sketch: &SketchRec, point: Id<SketchPointRec>) -> Option<Corner> {
    let [first, second] = curves_ending_at(sketch, point)[..] else {
        return None;
    };
    turned(sketch, Corner { point, first, second })
}

/// The corners at a point where more than two curves end: every two of them that turn there ([`turned`]), in the
/// order of the curves. Empty where two or fewer end at it: [`corner_at`] reads that point.
pub(super) fn corners_where_many_end(sketch: &SketchRec, point: Id<SketchPointRec>) -> Vec<Corner> {
    let ending = curves_ending_at(sketch, point);
    if ending.len() < 3 {
        return Vec::new();
    }
    ending
        .iter()
        .scan(0_usize, |seen, first| {
            *seen += 1;
            Some(
                ending[*seen..]
                    .iter()
                    .map(|second| Corner { point, first: *first, second: *second })
                    .collect::<Vec<_>>(),
            )
        })
        .flatten()
        .filter_map(|corner| turned(sketch, corner))
        .collect()
}

/// The corner two curves ending at its point make, when they do not leave it along one straight (a joint of 180 deg,
/// or the two folded back onto each other): there a rounding has nowhere to stand.
pub(super) fn turned(sketch: &SketchRec, corner: Corner) -> Option<Corner> {
    if corner.first == corner.second {
        return None;
    }
    let a = arms(sketch, corner)?;
    let pair = ArmPair { first: &a.first, first_end: a.first_end, second: &a.second, second_end: a.second_end };
    let turn = pair.turn()?.to_radians();
    (turn.abs() > SMOOTH_JOIN && (core::f64::consts::PI - turn).abs() > SMOOTH_JOIN).then_some(corner)
}

/// The corner of two curves near a point: where they share an end and turn there, that corner; where they share an
/// end and go on along one straight, refused; where they cross, the corner of the crossing in the quarter `near`
/// stands in; else no corner.
fn pair_asked(sketch: &SketchRec, pair: CornerCrossing) -> Result<Asked, Refusal> {
    let CornerCrossing { first, second, near } = pair;
    let ends = |e: Id<EntityRec>| sketch.entities.get(e).and_then(|r| ends_of(&r.kind));
    let shared: Vec<Id<SketchPointRec>> = match (ends(first), ends(second)) {
        (Some(a), Some(b)) if first != second => {
            [a.start, a.end].into_iter().filter(|p| *p == b.start || *p == b.end).collect()
        }
        (Some(_) | None, _) => Vec::new(),
    };
    // two curves sharing an end make a corner there unless they go on along one straight, as at a picked vertex
    // ([`corner_at`]); sharing both ends, the end where they turn
    let turning = shared.iter().find_map(|point| turned(sketch, Corner { point: *point, first, second }));
    if let Some(corner) = turning {
        return Ok(Asked::At(corner));
    }
    if let Some(point) = shared.first() {
        return Err(super::refusals::straight_joint(*point));
    }
    let crossing = CrossingAt { sketch: sketch.id, first, second, near };
    if first != second && super::cut::crossing_of(sketch, crossing).is_some() {
        Ok(Asked::Crossing(crossing))
    } else {
        Err(super::refusals::not_a_corner_at(None))
    }
}

/// The corners a set names.
///
/// # Errors
///
/// The refusal at the point (or the whole set) that is no corner: two curves that do not end there, a pair that goes
/// on along one straight through its joint, or, of picked
/// curves, a pair joining along one straight where no other pair makes a corner.
pub(super) fn corners(sketch: &SketchRec, set: &CornerSet) -> Result<Vec<Asked>, Refusal> {
    let no_corner = super::refusals::not_a_corner_at;
    match set {
        CornerSet::Vertex(point) => {
            corner_at(sketch, *point).map(|c| vec![Asked::At(c)]).ok_or_else(|| no_corner(Some(*point)))
        }
        CornerSet::Pair { first, second, near } => {
            pair_asked(sketch, CornerCrossing { first: *first, second: *second, near: *near }).map(|asked| vec![asked])
        }
        // the points first: the cut of a crossing lets the pieces beyond its quarter go ([`drop_beyond`]), one of which
        // may end at a corner the set names at a point
        CornerSet::Set { points, crossings } => points
            .iter()
            .map(|p| corner_at(sketch, *p).map(Asked::At).ok_or_else(|| no_corner(Some(*p))))
            .chain(crossings.iter().map(|crossing| pair_asked(sketch, *crossing)))
            .collect(),
        CornerSet::Curves(picked) => {
            let pairs = super::pairs::corner_pairs(sketch, picked);
            if pairs.corners.is_empty() {
                return Err(pairs
                    .straight
                    .first()
                    .map_or_else(|| no_corner(None), |p| super::refusals::straight_joint(*p)));
            }
            Ok(pairs
                .corners
                .iter()
                .map(|c| Asked::At(Corner { point: c.point, first: c.first, second: c.second }))
                .collect())
        }
        CornerSet::All => {
            let found: Vec<Asked> = sketch
                .points
                .ids()
                .filter(|p| !sketch.frame.holds(*p))
                .filter_map(|p| corner_at(sketch, p))
                .filter(|c| sketch.draws(c.first) && sketch.draws(c.second))
                .map(Asked::At)
                .collect();
            if found.is_empty() { Err(no_corner(None)) } else { Ok(found) }
        }
    }
}

/// The two sides of a corner as exact curves, each with the end that stands on the corner.
struct Arms {
    /// The first curve.
    first: Curve,
    /// Its end on the corner.
    first_end: End,
    /// The second curve.
    second: Curve,
    /// Its end on the corner.
    second_end: End,
}

/// One side of a corner: the curve and its end on the corner.
struct Side {
    /// The curve.
    curve: Curve,
    /// Its end on the corner.
    end: End,
}

/// The side `entity` of the corner at `point`.
fn side(sketch: &SketchRec, entity: Id<EntityRec>, point: Id<SketchPointRec>) -> Option<Side> {
    let record = sketch.entities.get(entity)?;
    let ends = ends_of(&record.kind)?;
    let end = if ends.end == point { End::Finish } else { End::Start };
    Some(Side { curve: sketch.curve(record)?, end })
}

/// The arms of a corner.
fn arms(sketch: &SketchRec, corner: Corner) -> Option<Arms> {
    let first = side(sketch, corner.first, corner.point)?;
    let second = side(sketch, corner.second, corner.point)?;
    Some(Arms { first: first.curve, first_end: first.end, second: second.curve, second_end: second.end })
}

/// Where a corner is cut: the place on each curve.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Cut {
    /// The corner cut.
    sharp: Point2,
    /// The place on the first curve.
    first: f64,
    /// The point there.
    pub(super) first_at: Point2,
    /// The place on the second curve.
    second: f64,
    /// The point there.
    pub(super) second_at: Point2,
    /// The centre of the rounding, for a rounding.
    pub(super) centre: Option<Point2>,
}

/// The sizes a corner tool gives, worked out.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum Size {
    /// A rounding.
    Round(RoundBy),
    /// A bevel.
    Bevel(BevelBy),
}

/// How the size of a rounding is given; the radius on a corner follows from the turn of that corner.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum RoundBy {
    /// Its radius.
    Radius(f64),
    /// The straight distance between the two points where it touches the curves: `2 r sin(turn / 2)`.
    Chord(f64),
    /// The length of its arc: `r turn`.
    Arc(f64),
}

/// How the size of a bevel is given.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum BevelBy {
    /// Equal legs, the cut between their ends this long.
    Equal {
        /// The length of the cut.
        cut: f64,
    },
    /// A leg on each curve.
    Legs {
        /// The leg on the first curve.
        first: f64,
        /// The leg on the second curve.
        second: f64,
    },
    /// A leg on the first curve and the angle of the bevel from it.
    Angled {
        /// The leg on the first curve.
        leg: f64,
        /// The angle.
        angle: Angle,
    },
}

/// The radius a rounding of `by` takes on the corner of `pair`; `None` where the corner does not turn.
pub(super) fn radius_on(pair: ArmPair<'_>, by: RoundBy) -> Option<f64> {
    let measuring = |measure, asked| {
        pair.turn().filter(|t| t.to_radians() > SMOOTH_JOIN)?;
        radius_measuring(pair, measure, Length::mm(asked)).map(|radius| radius.mm)
    };
    let radius = match by {
        RoundBy::Radius(radius) => radius,
        RoundBy::Chord(chord) => measuring(RoundingMeasure::Chord, chord)?,
        RoundBy::Arc(length) => measuring(RoundingMeasure::Arc, length)?,
    };
    (radius.is_finite() && radius > tol::SAME_POINT.mm).then_some(radius)
}

/// Where a corner is cut for a size; `None` where it does not fit.
pub(super) fn cut_of(sketch: &SketchRec, asked: &Asked, size: Size) -> Option<Cut> {
    match asked {
        Asked::At(corner) => {
            let a = arms(sketch, *corner)?;
            cut_of_pair(
                ArmPair { first: &a.first, first_end: a.first_end, second: &a.second, second_end: a.second_end },
                size,
            )
        }
        Asked::Crossing(op) => {
            let a = arms_at(sketch, *op)?;
            cut_of_pair(
                ArmPair { first: &a.first, first_end: End::Start, second: &a.second, second_end: End::Start },
                size,
            )
        }
    }
}

/// Where the corner of two arms is cut for a size.
fn cut_of_pair(pair: ArmPair<'_>, size: Size) -> Option<Cut> {
    match size {
        Size::Round(by) => {
            let r = rounding(pair, Length::mm(radius_on(pair, by)?))?;
            Some(Cut {
                sharp: pair.corner(),
                first: r.first.t,
                first_at: r.first.point,
                second: r.second.t,
                second_at: r.second.point,
                centre: Some(r.centre),
            })
        }
        Size::Bevel(by) => {
            let legs = match by {
                BevelBy::Equal { cut } => ChamferLegs::Equal { cut: Length::mm(cut) },
                BevelBy::Legs { first, second } => {
                    ChamferLegs::Two { first: Length::mm(first), second: Length::mm(second) }
                }
                BevelBy::Angled { leg, angle } => ChamferLegs::LengthAngle { length: Length::mm(leg), angle },
            };
            let c = chamfer(pair, legs)?;
            Some(Cut {
                sharp: pair.corner(),
                first: c.first.t,
                first_at: c.first.point,
                second: c.second.t,
                second_at: c.second.point,
                centre: None,
            })
        }
    }
}

/// A corner as it stands now and the corner asked for.
#[derive(Clone, Copy)]
struct Found {
    now: Corner,
    asked: Corner,
}

/// The corner `now` with its two curves in the order of `asked`, when they are the same two curves.
fn ordered_as(found: Found) -> Corner {
    let Found { now, asked } = found;
    if now.first == asked.second && now.second == asked.first {
        Corner { point: now.point, first: now.second, second: now.first }
    } else {
        now
    }
}

/// Rounds or bevels corners, all of the set or none.
pub(super) fn corner(edit: &mut Edit<'_>, op: &CornerCut, size: Size) -> Result<Applied, Refusal> {
    let mut work = Work::open(edit, op.sketch)?;
    let set = corners(&work.sketch, &op.corners)?;
    let mut sharp = Vec::new();
    let mut gone: Vec<AnyId> = Vec::new();
    let mut pieces = CutPieces::default();
    let mut before: BTreeSet<Id<EntityRec>> = BTreeSet::new();
    let mut carriers: [Option<Curve>; 2] = [None, None];
    for asked in set {
        let fresh = match asked {
            // the corner as the curves stand after the corners cut before it, its curves in the order asked: the
            // first leg of a bevel lies on the curve the person named first
            Asked::At(at) => corner_at(&work.sketch, at.point).map_or(at, |now| ordered_as(Found { now, asked: at })),
            Asked::Crossing(named) => {
                let crossing = pieces.crossing(&work.sketch, Named { crossing: named, gone: &gone });
                before = work.sketch.entities.ids().collect();
                carriers = [crossing.first, crossing.second]
                    .map(|curve| work.sketch.entities.get(curve).and_then(|e| work.sketch.curve(e)));
                let at = super::cut::crossing_of(&work.sketch, crossing).ok_or_else(super::refusals::no_crossing)?;
                let through = cut_through(&mut work, crossing, at)?;
                gone.extend(through.dropped.iter().copied());
                corner_of(&work, &through, crossing).ok_or_else(|| super::refusals::corner_does_not_fit(None))?
            }
        };
        let cut = cut_of(&work.sketch, &Asked::At(fresh), size)
            .ok_or_else(|| super::refusals::corner_does_not_fit(Some(fresh.point)))?;
        gone.extend(cut_corner(&mut work, fresh, cut, &op.tool)?.into_iter().map(AnyId::Entity));
        if let Asked::Crossing(named) = asked {
            gone.extend(drop_beyond(&mut work, fresh)?);
            // every piece the step made - the cut at the crossing, the halves beyond it split at their next crossing
            // - is a piece of the named curve whose run its middle lies on, as that curve stood before the step: the
            // arc of a rounding and the line of a bevel are pieces of neither
            let made: Vec<Id<EntityRec>> = work.sketch.entities.ids().filter(|id| !before.contains(id)).collect();
            let on = |carrier: &Option<Curve>| -> Vec<Id<EntityRec>> {
                made.iter()
                    .copied()
                    .filter(|id| {
                        let Some(run) = carrier.as_ref() else { return false };
                        work.sketch.entities.get(*id).and_then(|e| work.sketch.curve(e)).is_some_and(|piece| {
                            let middle = piece.half_way().point;
                            run.nearest(middle).point.distance(middle) <= tol::SAME_POINT.mm
                        })
                    })
                    .collect()
            };
            let [first_run, second_run] = &carriers;
            pieces.cut(named.first, &on(first_run));
            pieces.cut(named.second, &on(second_run));
        }
        sharp.push(fresh.point);
    }
    let applied = work.close()?;
    super::cut::finish(edit, applied, &super::cut::Leftovers { sketch: op.sketch, gone: &gone, keep: &sharp })
}

/// THE PIECES OF THE CURVES A SET CUT AT ITS CROSSINGS, by the curve the set named: a curve cut at one crossing of the
/// set stands in pieces at the next one, and the next is found on the piece that crosses there. Measured: two uprights
/// crossing one line, the second crossing of a set was refused (`sketch-no-crossing`), its line cut at the first.
#[derive(Default)]
struct CutPieces {
    /// The pieces of each curve cut so far, the curve itself among them while it stands.
    of: std::collections::BTreeMap<Id<EntityRec>, Vec<Id<EntityRec>>>,
}

impl CutPieces {
    /// The pieces `cut` the curve `named` - or a piece of it - stands in now.
    fn cut(&mut self, named: Id<EntityRec>, cut: &[Id<EntityRec>]) {
        let held = self.of.entry(named).or_insert_with(|| vec![named]);
        for piece in cut {
            if !held.contains(piece) {
                held.push(*piece);
            }
        }
    }

    /// The crossing named on the pieces its curves stand in: the pair of pieces still in `sketch`, and not among the
    /// curves an earlier step lets go, whose crossing is nearest where it was named; as named where no curve of it was
    /// cut. A piece let go stays in the sketch until the cut finishes, and found there it took the crossing: measured,
    /// the second of two crossings on one line was refused (the corner did not fit) on the piece between them.
    fn crossing(&self, sketch: &SketchRec, asked: Named<'_>) -> CrossingAt {
        let Named { crossing: named, gone } = asked;
        let standing = |curve: Id<EntityRec>| -> Vec<Id<EntityRec>> {
            self.of
                .get(&curve)
                .map_or_else(|| vec![curve], Clone::clone)
                .into_iter()
                .filter(|piece| sketch.entities.contains(*piece) && !gone.contains(&AnyId::Entity(*piece)))
                .collect()
        };
        let mut best = Best::least();
        for first in standing(named.first) {
            for second in standing(named.second) {
                let tried = CrossingAt { first, second, ..named };
                if let Some(at) = super::cut::crossing_of(sketch, tried) {
                    best.offer(at.distance(named.near), tried);
                }
            }
        }
        best.found().unwrap_or(named)
    }
}

/// A crossing a set names, and the curves the steps before it let go.
#[derive(Clone, Copy)]
struct Named<'n> {
    /// The crossing as the set names it.
    crossing: CrossingAt,
    /// The curves let go so far.
    gone: &'n [AnyId],
}

/// A side of a corner as it stood before the cut.
#[derive(Clone, Copy)]
struct Before {
    /// The curve.
    entity: Id<EntityRec>,
    /// Its far end, away from the corner.
    far: Id<SketchPointRec>,
    /// Whether it is a spline.
    spline: Spline,
}

/// A side of a rounding cut back, and the point the arc touches it at.
#[derive(Clone, Copy)]
struct Touched {
    /// The side as it stood before the cut.
    side: Before,
    /// The point the arc touches it at, its new end by the corner.
    at: Id<SketchPointRec>,
}

/// The two sides of a rounding, cut back.
#[derive(Clone, Copy)]
struct Rounded {
    /// The first side.
    first: Touched,
    /// The second side.
    second: Touched,
}

/// THE SHARP OF A ROUNDING WITH A SPLINE SIDE STANDS WHERE ITS HOLDS PUT IT: on the line of touching of the spline
/// ([`hold_sharp`]) and on the way on of the other side, the meeting of the two ways on past the points of touching
/// nearest the corner. Left at the corner, the line of touching missed it and the solve after the cut moved every point
/// of the corner to meet the hold: a line rounded R2 to a spline left the ends of the arc 6.59e-5 off the curves and
/// the far end of the line off its place. `None` where no side is a spline (the corner stands on both ways already) or
/// the ways do not meet.
fn sharp_of_rounding(work: &Work<'_, '_>, sides: Rounded, corner: Id<SketchPointRec>) -> Option<Point2> {
    if sides.first.side.spline == Spline::No && sides.second.side.spline == Spline::No {
        return None;
    }
    let now = work.at(corner)?;
    let way = |touched: Touched| {
        let record = work.sketch.entities.get(touched.side.entity)?;
        let ends = ends_of(&record.kind)?;
        let end = if ends.end == touched.at { End::Finish } else { End::Start };
        work.sketch.curve(record)?.way_on(end)
    };
    let first = way(sides.first)?;
    let second = way(sides.second)?;
    first
        .meet(&second, MeetReach::Stitch)
        .into_iter()
        .map(|m| m.at)
        .min_by(|a, b| a.distance(now).total_cmp(&b.distance(now)))
}

/// Whether a side is a spline, whose way on past its end is no point of it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Spline {
    /// A spline.
    Yes,
    /// Any other curve.
    No,
}

/// The side `entity` of the corner at `corner` before the cut.
fn before(work: &Work<'_, '_>, entity: Id<EntityRec>, corner: Id<SketchPointRec>) -> Option<Before> {
    let record = work.sketch.entities.get(entity)?;
    let ends = ends_of(&record.kind)?;
    let far = if ends.end == corner { ends.start } else { ends.end };
    let spline = if matches!(record.kind, EntityKind::Spline { .. }) { Spline::Yes } else { Spline::No };
    Some(Before { entity, far, spline })
}

/// Cuts one corner; answers the sides the cut took whole, which go.
fn cut_corner(
    work: &mut Work<'_, '_>,
    corner: Corner,
    cut: Cut,
    tool: &CornerTool,
) -> Result<Vec<Id<EntityRec>>, Refusal> {
    let (Some(first), Some(second)) =
        (before(work, corner.first, corner.point), before(work, corner.second, corner.point))
    else {
        return Ok(Vec::new());
    };
    let usage = work.sketch.entities.get(corner.first).map_or(EntityUse::Geometry, |e| e.usage);
    let mut eaten = Vec::new();
    let first_at = cut_point(work, first, cut.first_at, &mut eaten)?;
    let second_at = cut_point(work, second, cut.second_at, &mut eaten)?;
    if !eaten.contains(&first.entity) {
        shorten(work, Shorten { entity: corner.first, corner: corner.point, t: cut.first, at: first_at })?;
    }
    if !eaten.contains(&second.entity) {
        shorten(work, Shorten { entity: corner.second, corner: corner.point, t: cut.second, at: second_at })?;
    }
    let side = |s: Before, at: Id<SketchPointRec>| {
        (!eaten.contains(&s.entity) && line_points(&work.sketch, s.entity).is_some())
            .then_some(SideCut { far: s.far, at })
    };
    let cuts = [side(first, first_at), side(second, second_at)];
    carry_equal(work, corner.point, &cuts);
    let sides =
        Rounded { first: Touched { side: first, at: first_at }, second: Touched { side: second, at: second_at } };
    let centre = lay_cut(work, Laying { sides, usage, eaten: &eaten, sharp: corner.point }, cut, tool)?;
    let whole = !eaten.contains(&first.entity) && !eaten.contains(&second.entity);
    if centre.is_some()
        && whole
        && let Some(place) = sharp_of_rounding(work, sides, corner.point)
    {
        work.move_point(corner.point, place);
    }
    if !eaten.contains(&first.entity) {
        hold_sharp(work, Sharp { point: corner.point, side: first, at: first_at, centre })?;
    }
    if !eaten.contains(&second.entity) {
        hold_sharp(work, Sharp { point: corner.point, side: second, at: second_at, centre })?;
    }
    bevel_kept(work, tool, BevelAt { point: corner.point, first: sides.first, second_at, cut })?;
    Ok(eaten)
}

/// The two sides of a corner cut back, the use the cut takes from the first curve, and the curves the cut ate.
#[derive(Clone, Copy)]
struct Laying<'e> {
    sides: Rounded,
    usage: EntityUse,
    eaten: &'e [Id<EntityRec>],
    /// The sharp corner the cut stands in.
    sharp: Id<SketchPointRec>,
}

/// The cut laid between the two sides: a rounding's arc, touching each side left and holding its size as a
/// dimension, with its centre; for a bevel the line of the cut, and no centre.
fn lay_cut(
    work: &mut Work<'_, '_>,
    laying: Laying<'_>,
    cut: Cut,
    tool: &CornerTool,
) -> Result<Option<Id<SketchPointRec>>, Refusal> {
    let Laying { sides: Rounded { first, second }, usage, eaten, sharp } = laying;
    if let CornerTool::FilletTwo { .. } = tool {
        let left: Vec<Id<EntityRec>> =
            [first.side.entity, second.side.entity].into_iter().filter(|side| !eaten.contains(side)).collect();
        let stretch = stretched::Stretch { sharp, first_at: first.at, second_at: second.at, sides: &left, usage };
        stretched::lay(work, &stretch)?;
        return Ok(None);
    }
    let (Some(kept), Some(centre_at)) = (kept_round(tool), cut.centre) else {
        work.entity(EntityKind::Line(LinePoints { start: first.at, end: second.at }), usage)?;
        return Ok(None);
    };
    let centre = work.point(centre_at)?;
    let turning = Turning::of_signed((cut.first_at - centre_at).cross(cut.second_at - centre_at));
    let arc = qymcad_doc::ArcPoints { centre, start: first.at, end: second.at, turning };
    let id = work.entity(EntityKind::Arc(arc), usage)?;
    for side in [first.side, second.side].iter().filter(|s| !eaten.contains(&s.entity)) {
        if let Some(tie) = tangency(work, Touching { other: side.entity, round: id }) {
            work.constraint(tie)?;
        }
    }
    let value = Dimension {
        value: qymcad_doc::Value::typed(kept.value.clone()),
        mode: DimMode::Driving,
        label: default_label(),
        kept: None,
    };
    work.constraint_with(round_measure(kept.by, arc), Some(value))?;
    Ok(Some(centre))
}

/// A bevel cut at the corner `point`: its first side cut back, the end of the cut on the second, and the cut.
#[derive(Clone, Copy)]
struct BevelAt {
    point: Id<SketchPointRec>,
    first: Touched,
    second_at: Id<SketchPointRec>,
    cut: Cut,
}

/// The size of a bevel held as dimensions; a rounding holds its own in [`lay_cut`].
fn bevel_kept(work: &mut Work<'_, '_>, tool: &CornerTool, at: BevelAt) -> Result<(), Refusal> {
    // THE BEVEL KEEPS ITS SIZE AS DIMENSIONS, so it can be changed afterwards and the cut follows: a bevel of equal legs
    // by its cut, its two legs from the sharp held equal; two legs each from the sharp; a leg and the angle between the
    // way of the first side to the sharp and the cut, the arc of the angle 1.25 of the cut out
    let BevelAt { point, first: Touched { side: first, at: first_at }, second_at, cut } = at;
    match tool {
        CornerTool::ChamferEqual { cut: length } => {
            let cut_line = ConstraintKind::Distance { first: first_at, second: second_at, axis: DistanceAxis::Aligned };
            let held = Dimension {
                value: qymcad_doc::Value::typed(length.clone()),
                mode: DimMode::Driving,
                label: default_label(),
                kept: None,
            };
            work.constraint_with(cut_line, Some(held))?;
            work.constraint(ConstraintKind::Equal {
                first: LinePoints { start: point, end: first_at },
                second: LinePoints { start: point, end: second_at },
            })?;
        }
        CornerTool::Chamfer { first: one, second: two } | CornerTool::FilletTwo { first: one, second: two } => {
            leg(work, Leg { from: point, to: first_at }, one)?;
            leg(work, Leg { from: point, to: second_at }, two)?;
        }
        CornerTool::ChamferAngle { leg: one, angle } => {
            leg(work, Leg { from: point, to: first_at }, one)?;
            let way = if line_points(&work.sketch, first.entity).is_some() { first.far } else { point };
            let at = bevel_angle(BevelLine { start: first_at, end: second_at }, way);
            let arc = 1.25 * cut.first_at.distance(cut.second_at);
            let label = DimLabel { stand: LabelStand::Off(Length::mm(arc)), along: LabelAlong::Default };
            let held =
                Dimension { value: qymcad_doc::Value::typed(angle.clone()), mode: DimMode::Driving, label, kept: None };
            work.constraint_with(at, Some(held))?;
        }
        CornerTool::Fillet { .. } | CornerTool::FilletChord { .. } | CornerTool::FilletArc { .. } => {}
    }
    Ok(())
}

/// The size a rounding keeps: how it was given and the value typed.
#[derive(Clone, Copy)]
pub(super) struct KeptRound<'v> {
    /// How the size was given.
    pub(super) by: KeptBy,
    /// The value.
    pub(super) value: &'v ValueInput,
}

/// Which measure of a rounding is its dimension.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum KeptBy {
    /// The radius.
    Radius,
    /// The chord between its ends.
    Chord,
    /// The length of its arc.
    Arc,
}

/// The size a rounding tool keeps; `None` for a bevel.
pub(super) fn kept_round(tool: &CornerTool) -> Option<KeptRound<'_>> {
    match tool {
        CornerTool::Fillet { radius } => Some(KeptRound { by: KeptBy::Radius, value: radius }),
        CornerTool::FilletChord { chord } => Some(KeptRound { by: KeptBy::Chord, value: chord }),
        CornerTool::FilletArc { length } => Some(KeptRound { by: KeptBy::Arc, value: length }),
        CornerTool::FilletTwo { .. }
        | CornerTool::ChamferEqual { .. }
        | CornerTool::Chamfer { .. }
        | CornerTool::ChamferAngle { .. } => None,
    }
}

/// A bevel line: from the end on the first side to the end on the second.
#[derive(Clone, Copy)]
pub(super) struct BevelLine {
    /// The end on the first side.
    pub(super) start: Id<SketchPointRec>,
    /// The end on the second side.
    pub(super) end: Id<SketchPointRec>,
}

/// THE ANGLE OF A BEVEL: between the way of its first side to the sharp and the bevel line, at the bevel's first end.
/// The way is the line from `way` (the far end of a first side that is a line, or the sharp itself on any other curve)
/// to the bevel's first end.
pub(super) fn bevel_angle(line: BevelLine, way: Id<SketchPointRec>) -> ConstraintKind {
    ConstraintKind::AngleLines {
        first: LinePoints { start: way, end: line.start },
        second: LinePoints { start: line.start, end: line.end },
    }
}

/// The dimension a rounding `arc` keeps its size by: the radius about its centre, the straight distance between its
/// ends, or the length of its arc.
pub(super) fn round_measure(by: KeptBy, arc: qymcad_doc::ArcPoints) -> ConstraintKind {
    match by {
        KeptBy::Radius => ConstraintKind::Diameter { centre: arc.centre, size: RoundSize::Radius },
        KeptBy::Chord => ConstraintKind::Distance { first: arc.start, second: arc.end, axis: DistanceAxis::Aligned },
        KeptBy::Arc => ConstraintKind::ArcLength { arc },
    }
}

/// The point the cut meets a side at: its far end where the cut takes the side whole (the side then goes), else a new
/// point.
fn cut_point(
    work: &mut Work<'_, '_>,
    side: Before,
    at: Point2,
    eaten: &mut Vec<Id<EntityRec>>,
) -> Result<Id<SketchPointRec>, Refusal> {
    if work.at(side.far).is_some_and(|far| far.distance(at) <= tol::SAME_POINT.mm) {
        eaten.push(side.entity);
        return Ok(side.far);
    }
    work.point(at)
}
