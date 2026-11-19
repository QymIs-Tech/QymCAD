//! The zone of a corner under the pointer of a corner tool. The one job owned here: what a click or the hover of a
//! fillet or a chamfer of the sketch names when it stands near a corner rather than on it, read the same way by both.
//!
//! The released corner tools named a corner by the zone of its point, three times the reach of a point (10 px at the
//! normal precision, 30 px), not by the reach of the pick: a point of a corner within the zone outranked a line under
//! the pointer, and where no corner stood a place two curves cross within the zone was the corner (`corner_zone_px`,
//! `crossing_near`). A point no corner stands at (a line going on from a fillet along its tangent) was passed over.
//! Where more than two curves end at one point, the two the pointer stands between are its corner (`vertex_pair`).
//!
//! The zone is read in millimetres of the sheet at the zoom of the pick ([`qymcad_tool::GrabReach::on_screen`]); a
//! construction curve makes no corner.

use core::f64::consts::TAU;

use qymcad_curve2::{Curve, End, MeetReach, meetings_among};
use qymcad_doc::{EntityRec, EntityUse, Id, SketchPointRec, SketchRec};
use qymcad_math::{Point2, Vec2, tol};
use qymcad_pick::SketchHit;
use qymcad_tool::{Pick, SheetPoint, SlotValue};

use crate::common::pointer_on_sheet;

/// The zone of a corner, logical points of the screen: 30, three times the reach of a point (10 at the normal
/// precision).
const ZONE: f64 = 30.0;

/// The reach of a curve, logical points of the screen (8 at the normal precision).
const ON_A_CURVE: f64 = 8.0;

/// The reach of a point, logical points of the screen: a click this near the point of a corner stands on the point,
/// not on a side of it.
pub(super) const ON_A_POINT: f64 = 10.0;

/// What the pointer of a corner tool stands near.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum Zoned {
    /// A point of the sketch at least two curves make a corner at.
    Point(Id<SketchPointRec>),
    /// A place two curves of the drawing cross, neither ending there with the other.
    Crossing {
        /// The one curve.
        curve: Id<EntityRec>,
        /// The other.
        with: Id<EntityRec>,
        /// Where they cross.
        at: Point2,
    },
}

/// Two curves leaving a point, in the turn of the circle.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Arms {
    /// The curve before the pointer, turning counter-clockwise about the point.
    pub(super) first: Id<EntityRec>,
    /// The curve after it.
    pub(super) second: Id<EntityRec>,
}

/// The nearest thing found so far and how far off it stands.
#[derive(Clone, Copy)]
struct Nearest<T> {
    off: f64,
    what: T,
}

/// Keeps `what` when it stands nearer than the nearest found so far.
fn keep<T>(best: &mut Option<Nearest<T>>, off: f64, what: T) {
    if best.as_ref().is_none_or(|found| off < found.off) {
        *best = Some(Nearest { off, what });
    }
}

/// A curve of the drawing and its exact geometry.
struct Laid {
    id: Id<EntityRec>,
    curve: Curve,
}

/// An end of a curve and the point it stands on.
struct EndOn {
    end: End,
    point: Id<SketchPointRec>,
}

/// A curve leaving a point and the angle of the way it leaves.
struct Arm {
    curve: Id<EntityRec>,
    way: Vec2,
    angle: f64,
}

/// THE CORNER UNDER THE POINTER within the zone: the nearest point of the sketch that curves make a corner at, else the
/// nearest place two curves cross. `None` off the sheet or with nothing within the zone.
pub(super) fn zoned(pick: &Pick, sketch: &SketchRec) -> Option<Zoned> {
    let here = pointer_on_sheet(pick.at)?;
    let zone = pick.grab.on_screen(ZONE);
    let mut point: Option<Nearest<Id<SketchPointRec>>> = None;
    for record in sketch.points.iter() {
        let off = record.at.distance(here);
        if off <= zone && makes_a_corner(sketch, record.id) {
            keep(&mut point, off, record.id);
        }
    }
    if let Some(found) = point {
        return Some(Zoned::Point(found.what));
    }
    crossing_near(sketch, here, zone)
}

/// Whether some two curves ending at `point` make a corner there.
pub(super) fn makes_a_corner(sketch: &SketchRec, point: Id<SketchPointRec>) -> bool {
    let arms = arms_at(sketch, point);
    arms.iter().enumerate().any(|(i, one)| arms[i + 1..].iter().any(|other| one.turns_to(other)))
}

impl Arm {
    /// Whether this arm and `other` make a corner: two curves, not leaving along one straight.
    fn turns_to(&self, other: &Arm) -> bool {
        self.curve != other.curve && self.way.cross(other.way).abs() > tol::SAME_WAY
    }
}

/// THE TWO CURVES ENDING AT `point` BETWEEN WHICH `here` STANDS, turning counter-clockwise, when they make a corner:
/// the arms leaving the point sorted by the way they leave, and the sector `here` stands in. `here` on the point names
/// the first pair.
pub(super) fn arms_about(sketch: &SketchRec, point: Id<SketchPointRec>, here: Point2) -> Option<Arms> {
    let at = sketch.points.get(point)?.at;
    let mut arms = arms_at(sketch, point);
    if arms.len() < 2 {
        return None;
    }
    arms.sort_by(|one, other| one.angle.total_cmp(&other.angle));
    let toward = here - at;
    let sector = if toward.length() <= tol::SAME_POINT.mm {
        0
    } else {
        let aim = toward.heading().to_radians().rem_euclid(TAU);
        arms.iter().rposition(|arm| arm.angle <= aim).unwrap_or(arms.len() - 1)
    };
    let first = &arms[sector];
    let second = &arms[(sector + 1) % arms.len()];
    first.turns_to(second).then_some(Arms { first: first.curve, second: second.curve })
}

/// How many curves of the drawing end at `point`.
pub(super) fn arm_count(sketch: &SketchRec, point: Id<SketchPointRec>) -> usize {
    qymcad_ops::curves_ending_at(sketch, point).len()
}

/// The curves of the drawing ending at `point`, each with the way it leaves: the sides of a corner the operation reads
/// ([`qymcad_ops::curves_ending_at`]), their ends by its rule too, so a spline or an arc of an ellipse is an arm as it
/// is a side.
fn arms_at(sketch: &SketchRec, point: Id<SketchPointRec>) -> Vec<Arm> {
    let mut arms = Vec::new();
    for record in qymcad_ops::curves_ending_at(sketch, point).into_iter().filter_map(|id| sketch.entities.get(id)) {
        let Some(ends) = qymcad_ops::ends_of(&record.kind) else { continue };
        let Some(curve) = sketch.curve(record) else { continue };
        for on in [EndOn { end: End::Start, point: ends.start }, EndOn { end: End::Finish, point: ends.end }] {
            if on.point == point
                && let Some(way) = leaving(&curve, on.end)
            {
                arms.push(Arm { curve: record.id, way, angle: way.heading().to_radians().rem_euclid(TAU) });
            }
        }
    }
    arms
}

/// The way `curve` leaves its end `end`.
fn leaving(curve: &Curve, end: End) -> Option<Vec2> {
    let range = curve.range();
    let (t, sign) = match end {
        End::Start => (range.from, 1.0),
        End::Finish => (range.to, -1.0),
    };
    curve.tangent(t).map(|way| way.get() * sign)
}

/// The nearest place within `zone` of `here` where two curves of the drawing near `here` cross, one of them through
/// the place (not both ending there: that is a corner of the drawing), by the sketch's stitch as the cut of the corner
/// finds it.
fn crossing_near(sketch: &SketchRec, here: Point2, zone: f64) -> Option<Zoned> {
    let near: Vec<Laid> = sketch
        .entities
        .iter()
        .filter(|e| e.usage == EntityUse::Geometry)
        .filter_map(|e| sketch.curve(e).map(|curve| Laid { id: e.id, curve }))
        .filter(|laid| laid.curve.nearest(here).point.distance(here) <= zone)
        .collect();
    let curves: Vec<&Curve> = near.iter().map(|laid| &laid.curve).collect();
    let mut best: Option<Nearest<Zoned>> = None;
    for listed in meetings_among(&curves, MeetReach::Stitch) {
        let Some(one) = near.get(listed.first) else { continue };
        let Some(other) = near.get(listed.second) else { continue };
        let meeting = listed.meeting;
        let through = inside(&one.curve, meeting.on_first) || inside(&other.curve, meeting.on_second);
        let off = meeting.at.distance(here);
        if through && off <= zone {
            keep(&mut best, off, Zoned::Crossing { curve: one.id, with: other.id, at: meeting.at });
        }
    }
    best.map(|found| found.what)
}

/// Whether the place `t` lies inside a curve: anywhere on a closed curve, short of both ends on an open one.
fn inside(curve: &Curve, t: f64) -> bool {
    let range = curve.range();
    let slack = tol::RANK.share * (range.to - range.from).abs().max(1.0);
    curve.is_closed() || (t > range.from + slack && t < range.to - slack)
}

/// THE CURVE UNDER THE POINTER where the view gave the place of the sheet: a click on a curve that lies along an axis of
/// the sheet is snapped to the axis, a bare place, while the corner tool takes the empty sheet. The curve of the sketch
/// nearest the pointer within the reach of a curve, as a click on it gives it; `None` with none that near.
pub(super) fn curve_under(pick: &Pick, sketch: &SketchRec) -> Option<SlotValue> {
    let here = pointer_on_sheet(pick.at)?;
    nearest_curve(sketch, here, curve_reach(pick), None).map(SlotValue::Sheet)
}

/// How near a curve the pointer of `pick` stands on it, in the units of the sheet at the zoom of the pick.
pub(super) fn curve_reach(pick: &Pick) -> f64 {
    pick.grab.on_screen(ON_A_CURVE)
}

/// The curve of the sketch nearest `here` within `reach`, the curve `but` left out, and the place on it nearest `here`;
/// `None` with none that near.
pub(super) fn nearest_curve(
    sketch: &SketchRec,
    here: Point2,
    reach: f64,
    but: Option<Id<EntityRec>>,
) -> Option<SheetPoint> {
    let mut best: Option<Nearest<SheetPoint>> = None;
    for record in sketch.entities.iter().filter(|record| Some(record.id) != but) {
        let Some(curve) = sketch.curve(record) else { continue };
        let at = curve.nearest(here).point;
        let off = at.distance(here);
        if off <= reach {
            let on = Some(SketchHit::Curve { curve: record.id, at });
            keep(&mut best, off, SheetPoint { sketch: sketch.id, at, on });
        }
    }
    best.map(|found| found.what)
}
