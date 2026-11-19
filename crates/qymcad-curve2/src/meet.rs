//! Where two plane curves meet: THE intersection door of the program ([`Curve::meet`]). Regions, offsets and the picks
//! of the view ask it by the touch distance ([`MeetReach::Touch`]); trim, break, extend, the corners of a sketch and its
//! snaps by the sketch's stitch ([`MeetReach::Stitch`]), so every tool of a sketch agrees on where two curves cross.
//!
//! A line and a line, a line and a circle, two circles are met in closed form. Any other pair is laid out as points,
//! every two pieces of the layouts that come within a few sags of each other give starts, and each start is settled
//! onto both curves at once: the tangent lines at the two points are crossed and the crossing is brought back onto
//! each curve by [`Curve::nearest`]. The settled place is as precise as the curves, not as their laid points. The
//! parameter is never clamped: on a closed curve the nearest point may lie past the seam, so a crossing at or next to
//! the seam of a circle, an ellipse or a closed spline is found like any other. Reported behaviour: Newton steps that
//! clamped the parameter to [0, 1] lost crossings next to the seam of a circle.
//!
//! By the touch distance, two curves that touch without crossing come within it (`tol::touch_for_radius` of the
//! larger radius of the two, a line counting as radius 0; two circles touch within that of the smaller) at the nearest
//! place of the two; a touch is found where they do, at the middle of the two nearest points. The solver drives a
//! tangency to its own precision, not to zero, so a touch is judged in length. A line drawn to stop on a circle, which
//! a solve leaves a little short or past it, meets the circle the same way.
//!
//! A curve meets itself ([`Curve::meet_itself`]) where a spline loops over its own way; a line, an arc and an ellipse
//! never do.

use core::f64::consts::TAU;

use qymcad_math::{Length, Point2, tol};

use crate::Curve;

mod closed;
mod laid;

use closed::{line_line, line_round, round_round};
pub(crate) use laid::{Reading, golden_least};
use laid::{laid_meetings, self_crossings};

/// How near two curves must come to meet: the one choice a caller of [`Curve::meet`] makes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MeetReach {
    /// Within the touch distance of the pair (`tol::touch_for_radius` of the larger radius): regions, offsets and the
    /// picks of the view. Two lines that overlap meet at the ends of the overlap, two arcs of one circle likewise.
    Touch,
    /// Within the stitch a sketch joins its points at (`tol::SAME_POINT`): trim, break, extend, the corners of a sketch
    /// and its snaps. Two lines on one straight never meet, nor two arcs of one circle, not even at an end they share:
    /// a line drawn on from the end of another is no crossing of the two. Asked by the touch distance, a trim cut a
    /// line passing 0.09 mm off a circle of radius 100 (touch distance 0.1 mm) and a line of 100 mm at the ends of a
    /// line of 20 mm lying on it.
    Stitch,
}

/// A place two curves share: the parameter along the first, the parameter along the second, and the point.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Meeting {
    /// The parameter of the meeting along the curve `meet` was asked of.
    pub on_first: f64,
    /// The parameter along the curve passed to `meet`.
    pub on_second: f64,
    /// The point: the middle of the two curves' points at those parameters, which stand within the touch distance of
    /// each other (within `tol::SAME_POINT` where the curves cross).
    pub at: Point2,
}

/// A place two curves of a list meet: the places of the two in the list, the first before the second, and where.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ListedMeeting {
    /// The place in the list of the curve listed first.
    pub first: usize,
    /// The place of the curve it meets, listed after it.
    pub second: usize,
    /// Where they meet, with the parameter along each.
    pub meeting: Meeting,
}

/// EVERY PLACE TWO OF `curves` MEET within `reach`, each pair once, in the order of the list: the one walk over the
/// pairs of a list that the pick, the snap and the corner zone of a sketch read. The caller narrows the list to the
/// curves passing near the pointer first: every pair of 70 000 pieces met each frame took 15 s.
#[must_use]
pub fn meetings_among(curves: &[&Curve], reach: MeetReach) -> Vec<ListedMeeting> {
    let mut out = Vec::new();
    for (first, one) in curves.iter().enumerate() {
        for (second, other) in curves.iter().enumerate().skip(first + 1) {
            let found = one.meet(other, reach);
            out.extend(found.into_iter().map(|meeting| ListedMeeting { first, second, meeting }));
        }
    }
    out
}

impl Curve {
    /// THE PLACES WHERE THIS CURVE MEETS `other` within `reach`, crossing or touching, each once (two places within
    /// `tol::SAME_POINT` are one; two touches within the touch distance are one), in the order of the parameter along
    /// this curve. An end of either curve lying on the other is a meeting. By [`MeetReach::Touch`] two lines that
    /// overlap meet at the ends of the overlap, two arcs of one circle likewise, and a whole circle on top of another has
    /// no single place and gives none; by [`MeetReach::Stitch`] two curves on one straight or one circle never meet. A
    /// curve that is not finite, or reaches past `tol::MAX_COORD`, meets nothing.
    ///
    /// The places are worked out with the two curves in one order whichever is asked of the other, and the answer
    /// turned round when asked the other way: the search of a touch walks the pieces of the first curve, and asked
    /// both ways an arc of 195 mm over an ellipse of 15 mm gave three meetings one way and five the other.
    #[must_use]
    pub fn meet(&self, other: &Curve, reach: MeetReach) -> Vec<Meeting> {
        if self.worked_after(other) {
            let mut turned: Vec<Meeting> = other
                .meet_in_order(self, reach)
                .into_iter()
                .map(|m| Meeting { on_first: m.on_second, on_second: m.on_first, at: m.at })
                .collect();
            turned.sort_by(|x, y| x.on_first.total_cmp(&y.on_first));
            return turned;
        }
        self.meet_in_order(other, reach)
    }

    /// The meetings of this curve and `other` within `reach`, worked out with this one first.
    fn meet_in_order(&self, other: &Curve, reach: MeetReach) -> Vec<Meeting> {
        if !within_reach(self) || !within_reach(other) {
            return Vec::new();
        }
        let within = match reach {
            MeetReach::Touch => {
                let touch = tol::touch_for_radius(Length::mm(bend_radius(self).max(bend_radius(other)))).mm;
                Within { touch, holds: touch, merge: tol::SAME_POINT.mm }
            }
            MeetReach::Stitch if self.shares_carrier_with(other) => return Vec::new(),
            MeetReach::Stitch => Within { touch: tol::SAME_POINT.mm, holds: STITCH, merge: STITCH },
        };
        let Within { touch, holds, merge } = within;
        let pair = Both { first: self, second: other, touch, holds, merge };
        let mut found: Vec<Found> = match (self, other) {
            (Curve::Line(first), Curve::Line(second)) => {
                line_line(&Both { first, second, touch, holds, merge }).into_iter().collect()
            }
            (Curve::Line(line), Curve::Round(round)) | (Curve::Round(round), Curve::Line(line)) => {
                confirmed(&pair, line_round(line, round, touch))
            }
            (Curve::Round(first), Curve::Round(second)) => {
                confirmed(&pair, round_round(&Both { first, second, touch, holds, merge }))
            }
            (
                Curve::Line(_) | Curve::Round(_) | Curve::Oval(_) | Curve::Spline(_),
                Curve::Oval(_) | Curve::Spline(_),
            )
            | (Curve::Oval(_) | Curve::Spline(_), Curve::Line(_) | Curve::Round(_)) => laid_meetings(&pair),
        };
        found.extend(ends_on(&pair));
        distinct(found)
    }

    /// THE PLACES WHERE THIS CURVE CROSSES ITSELF, each once, `on_first` the earlier parameter and `on_second` the
    /// later: where a spline loops over its own way (a figure of eight, a loop). Empty for a segment, an arc and an
    /// ellipse, which never do, and for a curve that is not finite or reaches past `tol::MAX_COORD`.
    #[must_use]
    pub fn meet_itself(&self) -> Vec<Meeting> {
        match self {
            Curve::Spline(_) if within_reach(self) => self_crossings(self),
            Curve::Line(_) | Curve::Round(_) | Curve::Oval(_) | Curve::Spline(_) => Vec::new(),
        }
    }
}

impl Curve {
    /// Whether this curve is worked out after `other` when the two meet: by kind (a segment, an arc, an ellipse, a
    /// spline), then by the radius its touch is read for, then by where it starts. Two curves equal by all three meet
    /// alike either way round.
    fn worked_after(&self, other: &Curve) -> bool {
        let rank = |curve: &Curve| match curve {
            Curve::Line(_) => 0_u8,
            Curve::Round(_) => 1,
            Curve::Oval(_) => 2,
            Curve::Spline(_) => 3,
        };
        let start = |curve: &Curve| curve.at(curve.range().from);
        let (a, b) = (start(self), start(other));
        rank(self)
            .cmp(&rank(other))
            .then_with(|| bend_radius(self).total_cmp(&bend_radius(other)))
            .then_with(|| a.x.total_cmp(&b.x))
            .then_with(|| a.y.total_cmp(&b.y))
            .is_gt()
    }
}

/// Two things of one kind asked of together, in the order asked (the first curve and the one passed to `meet`), and
/// the distance within which they touch.
#[derive(Debug)]
struct Both<'a, C> {
    first: &'a C,
    second: &'a C,
    /// The touch distance of the pair, mm.
    touch: f64,
    /// How near a place must lie to each curve to be a place of both, mm.
    holds: f64,
    /// Within how far two crossings are one, mm.
    merge: f64,
}

/// THE DISTANCES A PAIR MEETS BY, mm: how near two whole curves come to touch, how near a place must lie to each curve
/// to be a place of both, and within how far two crossings are one.
#[derive(Clone, Copy, Debug)]
struct Within {
    touch: f64,
    holds: f64,
    merge: f64,
}

/// TEN STITCHES, mm: the distance the released sketch took two places within as one and a curve within as holding a
/// place (`SAME * 10.0` of its intersection rule) - what [`MeetReach::Stitch`] confirms and merges by; two whole curves
/// touch there within one stitch, as the released rule had them. Taken at one stitch, a line crossing an arc half a
/// micrometre past the arc's end was lost to trim and break.
const STITCH: f64 = 10.0 * tol::SAME_POINT.mm;

/// The radius a curve's touch distance is read for: zero for a segment, the radius of an arc, the semi-major axis of an
/// ellipse, and for a spline the radius of a circle as long as it.
pub(crate) fn bend_radius(curve: &Curve) -> f64 {
    match curve {
        Curve::Line(_) => 0.0,
        Curve::Round(arc) => arc.radius,
        Curve::Oval(oval) => oval.major.length(),
        Curve::Spline(_) => curve.length() / TAU,
    }
}

/// A meeting with how far apart the two curves' points stand at it: zero to rounding for a crossing, up to the touch
/// distance for a touch or an end that stops on the other curve.
#[derive(Clone, Copy, Debug)]
struct Found {
    meeting: Meeting,
    gap: f64,
    /// How near another meeting must stand to be this one: `tol::SAME_POINT` for a crossing, the touch distance for a
    /// touch, whose place is found only to the flatness of the gap there.
    reach: f64,
}

/// How far apart two curves stand at a meeting, and the touch distance of the pair.
#[derive(Clone, Copy, Debug)]
struct Apart {
    /// The distance between the curves there.
    gap: f64,
    /// The pair's touch distance.
    touch: f64,
    /// Within how far two crossings are one.
    merge: f64,
}

impl Found {
    /// A meeting where the curves stand `gap` apart: a crossing when that is within `tol::SAME_POINT`, one with
    /// another within `merge`; a touch of the pair's touch distance `touch` otherwise.
    fn new(meeting: Meeting, apart: Apart) -> Found {
        let Apart { gap, touch, merge } = apart;
        let reach = if gap <= tol::SAME_POINT.mm { merge } else { touch };
        Found { meeting, gap, reach }
    }
}

impl Curve {
    /// True when this curve and `second` lie on one straight or on one circle, to the stitch: two lines whose ways are
    /// parallel with the ends of the second on the straight of this one, two arcs about one centre of one radius. A sketch
    /// finds no crossing of two such curves ([`MeetReach::Stitch`]).
    fn shares_carrier_with(&self, second: &Curve) -> bool {
        let stitch = tol::SAME_POINT.mm;
        match (self, second) {
            (Curve::Line(one), Curve::Line(two)) => {
                let (Some(way_one), Some(way_two)) = ((one.to - one.from).unit(), (two.to - two.from).unit()) else {
                    return false;
                };
                let way = way_one.get();
                let off_straight = |p: Point2| (p - one.from).cross(way).abs();
                way.cross(way_two.get()).abs() <= tol::PARALLEL.sin()
                    && off_straight(two.from) <= stitch
                    && off_straight(two.to) <= stitch
            }
            (Curve::Round(one), Curve::Round(two)) => {
                one.centre.distance(two.centre) <= stitch && (one.radius - two.radius).abs() <= stitch
            }
            (Curve::Line(_) | Curve::Round(_) | Curve::Oval(_) | Curve::Spline(_), _) => false,
        }
    }
}

/// True when every number of the curve is finite and no point of it lies past `tol::MAX_COORD`: no point of a curve
/// stands farther from its start than its length.
fn within_reach(curve: &Curve) -> bool {
    if !curve.is_finite() {
        return false;
    }
    let start = curve.at(curve.range().from);
    let reach = curve.length();
    start.x.abs() + reach <= tol::MAX_COORD.mm && start.y.abs() + reach <= tol::MAX_COORD.mm
}

/// The meetings kept once each: a meeting within the reach of a kept one, or the kept one within its reach, is that
/// one. Of two that are one, the one where the curves stand closer is kept.
fn distinct(found: Vec<Found>) -> Vec<Meeting> {
    let mut kept: Vec<Found> = Vec::new();
    for f in found {
        let same = kept.iter_mut().find(|k| k.meeting.at.distance(f.meeting.at) <= k.reach.max(f.reach));
        match same {
            Some(k) if f.gap < k.gap => *k = f,
            Some(_) => {}
            None => kept.push(f),
        }
    }
    let mut out: Vec<Meeting> = kept.into_iter().map(|k| k.meeting).collect();
    out.sort_by(|x, y| x.on_first.total_cmp(&y.on_first));
    out
}

/// A meeting of `first` and `second` near `p`, where both curves come within the distance a place holds by: the
/// parameters of their nearest points and the middle of the two.
fn near_both(pair: &Both<'_, Curve>, p: Point2) -> Option<Found> {
    let first = pair.first;
    let second = pair.second;
    let on_first = first.nearest(p);
    let on_second = second.nearest(p);
    if on_first.point.distance(p) > pair.holds || on_second.point.distance(p) > pair.holds {
        return None;
    }
    let at = on_first.point.lerp(on_second.point, 0.5);
    let meeting = Meeting { on_first: on_first.t, on_second: on_second.t, at };
    Some(Found::new(
        meeting,
        Apart { gap: on_first.point.distance(on_second.point), touch: pair.touch, merge: pair.merge },
    ))
}

/// The places where the whole lines and circles of two curves meet: where they touch, or where they cross.
#[derive(Debug)]
enum Candidates {
    /// The whole curves come within the touch distance of each other at one place.
    Touch {
        /// Where they touch.
        at: Point2,
        /// Where the whole curves cross, if they do: the two crossings either side of the touch, taken where the
        /// touch lies off either curve.
        crossings: Vec<Point2>,
    },
    /// The whole curves cross at these places (none where they stand apart).
    Cross(Vec<Point2>),
}

/// The candidate points of the whole lines and circles confirmed on the curves themselves (the piece of the line, the
/// sweep of an arc). A touch of the whole curves that lies off either curve is no touch of the two: where the whole
/// curves cross there, the crossings are confirmed instead. Reported behaviour: a circle of 48.5 m dipped 0.05 mm
/// under a side of a 20 mm square; the whole line of the side came within the circle's touch distance (48.5 mm) of
/// it 1.75 m away, the touch there lay off the side, and the two crossings with the square were never looked for:
/// the circle and the square bounded no region.
fn confirmed(pair: &Both<'_, Curve>, candidates: Candidates) -> Vec<Found> {
    let crossings = match candidates {
        Candidates::Touch { at, crossings } => match near_both(pair, at) {
            Some(found) => return vec![found],
            None => crossings,
        },
        Candidates::Cross(crossings) => crossings,
    };
    crossings.into_iter().filter_map(|p| near_both(pair, p)).collect()
}

/// The ends of either curve that lie on the other within the touch distance: where a line stops on a circle, where two
/// overlapping lines or two arcs of one circle begin to share their way.
fn ends_on(pair: &Both<'_, Curve>) -> Vec<Found> {
    let first = pair.first;
    let second = pair.second;
    let mut out = Vec::new();
    if let Some(ends) = first.ends() {
        let range = first.range();
        for end in [EndOf { t: range.from, at: ends.start }, EndOf { t: range.to, at: ends.end }] {
            let on = second.nearest(end.at);
            let gap = on.point.distance(end.at);
            if gap <= pair.touch {
                let meeting = Meeting { on_first: end.t, on_second: on.t, at: end.at.lerp(on.point, 0.5) };
                out.push(Found::new(meeting, Apart { gap, touch: pair.touch, merge: pair.merge }));
            }
        }
    }
    if let Some(ends) = second.ends() {
        let range = second.range();
        for end in [EndOf { t: range.from, at: ends.start }, EndOf { t: range.to, at: ends.end }] {
            let on = first.nearest(end.at);
            let gap = on.point.distance(end.at);
            if gap <= pair.touch {
                let meeting = Meeting { on_first: on.t, on_second: end.t, at: on.point.lerp(end.at, 0.5) };
                out.push(Found::new(meeting, Apart { gap, touch: pair.touch, merge: pair.merge }));
            }
        }
    }
    out
}

/// An end of a curve: its parameter and its point.
#[derive(Clone, Copy, Debug)]
struct EndOf {
    t: f64,
    at: Point2,
}
