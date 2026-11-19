//! The cut of a corner two curves of any kind make: where a fillet of a radius touches them and where a chamfer of its
//! legs cuts them. The one job owned here is "the corner of two curves"; the crossings come from [`Curve::meet`] by the
//! sketch's stitch ([`MeetReach::Stitch`]), the offsets from [`Curve::offset`], the feet from `Curve::nearest`: a
//! corner, a half and a touching circle of a sketch stand where the sketch finds its curves meet, and two lines on one
//! straight give no centre between them.
//!
//! A corner is two curves leaving one point, each from one of its ends ([`ArmPair`]). The centre of a fillet stands at
//! the radius from both curves: it is where their offsets by the radius meet, narrowed by Newton steps on the two
//! places it touches, because the offset of a spline is itself laid within `tol::OFFSET` and would leave the arc
//! 0.01 mm off the curve. A leg of a chamfer is measured straight from the corner, as on a line.

use qymcad_math::{Angle, Length, Point2, Vec2, tol};

use crate::{At, Curve, End, MeetReach, Offset, OffsetSide, Segment2, Span};

/// The two sides of a corner: each a curve and the end of it standing on the corner.
#[derive(Clone, Copy, Debug)]
pub struct ArmPair<'a> {
    /// The first curve.
    pub first: &'a Curve,
    /// The end of the first curve on the corner.
    pub first_end: End,
    /// The second curve.
    pub second: &'a Curve,
    /// The end of the second curve on the corner.
    pub second_end: End,
}

/// A fillet of a corner: the centre of its arc and where it touches each curve.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Rounding {
    /// The centre of the fillet arc.
    pub centre: Point2,
    /// Where the arc touches the first curve.
    pub first: At,
    /// Where the arc touches the second curve.
    pub second: At,
}

/// The legs of a chamfer.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum ChamferLegs {
    /// Both legs equal, the cut between their ends `cut` long.
    Equal {
        /// The length of the cut.
        cut: Length,
    },
    /// A leg on each curve, each measured straight from the corner.
    Two {
        /// The leg on the first curve.
        first: Length,
        /// The leg on the second curve.
        second: Length,
    },
    /// A leg on the first curve and the cut at an angle from the first curve's way back to the corner.
    LengthAngle {
        /// The leg on the first curve.
        length: Length,
        /// The angle between the cut and the first curve, strictly between zero and a half turn.
        angle: Angle,
    },
}

/// Where a chamfer cuts the two curves.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ChamferCut {
    /// The end of the cut on the first curve.
    pub first: At,
    /// The end of the cut on the second curve.
    pub second: At,
}

/// How far a line is drawn on past each end to stand for the whole straight line it lies on: past the largest sheet a
/// sketch is drawn on (10 m), so a circle touching a line anywhere along it is found.
const WHOLE_LINE: f64 = 1e4;

/// How many places a curve is looked at from its corner end for the place a leg reaches.
const LOOKS: u32 = 400;

/// The halvings that narrow a place or a length: 60 halve any span of the parameter to below `f64` resolution.
const HALVINGS: u32 = 60;

/// The Newton steps that settle a fillet centre on its two touch places; it converges in under 10 from the meeting of
/// the offsets, 50 bound the work on a curve where it does not.
const CENTRE_STEPS: u32 = 50;

/// A place of a curve within this share of its parameter range of an end counts as that end. Newton settles places to
/// about 1e-12 of the range; 1e-9 accepts a fillet that touches exactly at the far end of an arm.
const PLACE_SLACK: f64 = 1e-9;

impl ArmPair<'_> {
    /// The corner point: the end of the first curve.
    #[must_use]
    pub fn corner(&self) -> Point2 {
        self.first.at(place_of(self.first, self.first_end))
    }

    /// The angle a fillet arc turns through in this corner: a half turn less the angle between the ways the two
    /// curves leave it. A fillet given by its chord or its arc length gets its radius from it. `None` where a curve has
    /// no direction at the corner.
    #[must_use]
    pub fn turn(&self) -> Option<Angle> {
        let u = leaving(self.first, self.first_end)?;
        let v = leaving(self.second, self.second_end)?;
        Some(Angle::radians(core::f64::consts::PI - u.angle_to(v).to_radians()))
    }
}

/// The place of an end of a curve.
fn place_of(curve: &Curve, end: End) -> f64 {
    let range = curve.range();
    match end {
        End::Start => range.from,
        End::Finish => range.to,
    }
}

/// The far end's place of a curve, seen from `end`.
fn far_place(curve: &Curve, end: End) -> f64 {
    let range = curve.range();
    match end {
        End::Start => range.to,
        End::Finish => range.from,
    }
}

/// The way the curve leaves its end `end`, a unit vector into the curve.
fn leaving(curve: &Curve, end: End) -> Option<Vec2> {
    let u = curve.tangent(place_of(curve, end))?.get();
    Some(match end {
        End::Start => u,
        End::Finish => -u,
    })
}

/// True when place `t` lies inside the curve and off its corner end.
fn holds(curve: &Curve, end: End, t: f64) -> bool {
    let range = curve.range();
    let slack = PLACE_SLACK * (range.to - range.from).abs().max(1.0);
    t >= range.from.min(range.to) - slack
        && t <= range.from.max(range.to) + slack
        && (t - place_of(curve, end)).abs() > slack
}

/// The first place looking along the curve from its corner end that stands `length` straight from the corner; `None`
/// where the curve does not reach so far.
fn reach(curve: &Curve, end: End, length: f64) -> Option<f64> {
    let from = place_of(curve, end);
    let to = far_place(curve, end);
    let corner = curve.at(from);
    let place = |k: u32| from + (to - from) * f64::from(k) / f64::from(LOOKS);
    let k = (1..=LOOKS).find(|k| curve.at(place(*k)).distance(corner) >= length)?;
    let (mut near, mut far) = (place(k - 1), place(k));
    for _ in 0..HALVINGS {
        let mid = f64::midpoint(near, far);
        if curve.at(mid).distance(corner) >= length {
            far = mid;
        } else {
            near = mid;
        }
    }
    Some(far)
}

/// The place on a curve and the point there.
fn at_place(curve: &Curve, t: f64) -> At {
    At { t, point: curve.at(t) }
}

/// The curve laid `distance` (signed, positive to the left) beside itself, every piece of it.
fn offset_pieces(curve: &Curve, distance: f64) -> Vec<Curve> {
    let side = if distance >= 0.0 { OffsetSide::Left } else { OffsetSide::Right };
    curve.offset(Offset { distance: Length::mm(distance.abs()), side }).unwrap_or_default()
}

/// A place on a curve and a signed distance to its left.
#[derive(Clone, Copy)]
struct Beside {
    t: f64,
    side: f64,
}

/// The point at the signed distance to the left of the curve at the place (clamped into the curve).
fn beside(curve: &Curve, at: Beside) -> Option<Point2> {
    let range = curve.range();
    let t = at.t.clamp(range.from.min(range.to), range.from.max(range.to));
    Some(curve.at(t) + curve.tangent(t)?.left().get() * at.side)
}

/// The fillet of `radius` in the corner the two arms make: of the centres at the radius from both curves, the one
/// touching both curves off the corner and nearest it. `None` where the radius does not fit.
#[must_use]
pub fn rounding(arms: ArmPair<'_>, radius: Length) -> Option<Rounding> {
    let r = radius.mm;
    if !r.is_finite() || r <= tol::SAME_POINT.mm {
        return None;
    }
    let corner = arms.corner();
    let mut best: Option<Rounding> = None;
    for first_side in [-r, r] {
        for second_side in [-r, r] {
            let sides = Sides { first: first_side, second: second_side };
            let starts: Vec<Point2> = offset_pieces(arms.first, first_side)
                .iter()
                .flat_map(|one| {
                    offset_pieces(arms.second, second_side)
                        .into_iter()
                        .flat_map(move |two| one.meet(&two, MeetReach::Stitch))
                })
                .map(|meeting| meeting.at)
                .collect();
            for start in starts {
                let Some(found) = settle_centre(arms, sides, start) else {
                    continue;
                };
                if !(holds(arms.first, arms.first_end, found.first.t)
                    && holds(arms.second, arms.second_end, found.second.t))
                {
                    continue;
                }
                let nearer = best.is_none_or(|kept| {
                    found.centre.distance(corner) < kept.centre.distance(corner) - tol::SAME_POINT.mm
                });
                if nearer {
                    best = Some(found);
                }
            }
        }
    }
    best
}

/// The halvings of the radius that find the largest fillet touching within a share of each curve: sixty bring it to the
/// rounding of `f64`.
const FIT_HALVINGS: u32 = 60;

/// The fillet of `radius` in the corner the two arms make with its places held within `share` of each curve from the
/// corner (by the parameter, the length along a line): where that radius would touch farther along or not fit, the
/// largest radius that touches within the share. The released re-seat of a rounding whose size changed held the places
/// within 98 % of each line. `None` where no radius fits.
#[must_use]
pub fn rounding_within(arms: ArmPair<'_>, radius: Length, share: f64) -> Option<Rounding> {
    let within = |found: &Rounding| {
        along_share(arms.first, arms.first_end, found.first.t) <= share
            && along_share(arms.second, arms.second_end, found.second.t) <= share
    };
    if let Some(found) = rounding(arms, radius).filter(within) {
        return Some(found);
    }
    let mut fits = 0.0;
    let mut misses = radius.mm;
    let mut best = None;
    for _ in 0..FIT_HALVINGS {
        let middle = f64::midpoint(fits, misses);
        match rounding(arms, Length::mm(middle)).filter(within) {
            Some(found) => {
                fits = middle;
                best = Some(found);
            }
            None => misses = middle,
        }
    }
    best
}

/// How far along a curve from its end `end` the place `t` stands, as a share of its parameter range.
fn along_share(curve: &Curve, end: End, t: f64) -> f64 {
    let range = curve.range();
    let width = (range.to - range.from).abs();
    if width > 0.0 { (t - place_of(curve, end)).abs() / width } else { f64::INFINITY }
}

/// The signed distances to the left of each curve a fillet centre stands at.
#[derive(Clone, Copy)]
struct Sides {
    first: f64,
    second: f64,
}

/// The centre at the signed distances `sides` to the left of both curves, by Newton steps on the two places it
/// touches, from the feet of `start`.
fn settle_centre(arms: ArmPair<'_>, sides: Sides, start: Point2) -> Option<Rounding> {
    let (first, second) = (arms.first, arms.second);
    let on_first = |t: f64| beside(first, Beside { t, side: sides.first });
    let on_second = |t: f64| beside(second, Beside { t, side: sides.second });
    let step_of = |c: &Curve| {
        let range = c.range();
        tol::DIFFERENCE_STEP * (range.to - range.from).abs().max(tol::DIRECTION)
    };
    let (h_first, h_second) = (step_of(first), step_of(second));
    let mut t_first = first.nearest(start).t;
    let mut t_second = second.nearest(start).t;
    for _ in 0..CENTRE_STEPS {
        let gap = on_first(t_first)? - on_second(t_second)?;
        if gap.length() <= tol::DIRECTION {
            break;
        }
        let d_first = (on_first(t_first + h_first)? - on_first(t_first - h_first)?) * (0.5 / h_first);
        let d_second = (on_second(t_second + h_second)? - on_second(t_second - h_second)?) * (-0.5 / h_second);
        let det = d_first.cross(d_second);
        if det.abs() <= tol::DIRECTION * d_first.length() * d_second.length() {
            return None;
        }
        t_first -= gap.cross(d_second) / det;
        t_second -= d_first.cross(gap) / det;
        if !(t_first.is_finite() && t_second.is_finite()) {
            return None;
        }
    }
    let centre = on_first(t_first)?;
    let gap = centre - on_second(t_second)?;
    let inside = |c: &Curve, t: f64| {
        let range = c.range();
        let slack = PLACE_SLACK * (range.to - range.from).abs().max(1.0);
        t >= range.from.min(range.to) - slack && t <= range.from.max(range.to) + slack
    };
    if gap.length() > tol::SAME_POINT.mm || !inside(first, t_first) || !inside(second, t_second) {
        return None;
    }
    let clamp = |c: &Curve, t: f64| {
        let range = c.range();
        t.clamp(range.from.min(range.to), range.from.max(range.to))
    };
    Some(Rounding {
        centre,
        first: at_place(first, clamp(first, t_first)),
        second: at_place(second, clamp(second, t_second)),
    })
}

/// Where a chamfer of `legs` cuts the two arms: an equal one as far from the corner on both with its cut as long as
/// asked; two legs each straight from the corner; a leg on the first and the cut at the angle from the first's way
/// back to the corner. `None` where a curve does not reach so far, a leg has no length, or the angle lies flat.
#[must_use]
pub fn chamfer(arms: ArmPair<'_>, legs: ChamferLegs) -> Option<ChamferCut> {
    let positive = |l: Length| l.mm.is_finite() && l.mm > tol::SAME_POINT.mm;
    let reach_on = |curve: &Curve, end: End, length: f64| reach(curve, end, length).map(|t| at_place(curve, t));
    match legs {
        ChamferLegs::Two { first, second } => {
            if !(positive(first) && positive(second)) {
                return None;
            }
            Some(ChamferCut {
                first: reach_on(arms.first, arms.first_end, first.mm)?,
                second: reach_on(arms.second, arms.second_end, second.mm)?,
            })
        }
        ChamferLegs::Equal { cut } => {
            if !positive(cut) {
                return None;
            }
            let leg = equal_leg(arms, cut.mm)?;
            Some(ChamferCut {
                first: reach_on(arms.first, arms.first_end, leg)?,
                second: reach_on(arms.second, arms.second_end, leg)?,
            })
        }
        ChamferLegs::LengthAngle { length, angle } => {
            let flat = !(angle.to_radians() > 0.0 && angle.to_radians() < core::f64::consts::PI);
            if !positive(length) || flat {
                return None;
            }
            let first = reach_on(arms.first, arms.first_end, length.mm)?;
            let second_leg = angled_leg(arms, first.point, angle)?;
            Some(ChamferCut { first, second: reach_on(arms.second, arms.second_end, second_leg)? })
        }
    }
}

/// The length of the cut between the places both arms reach at straight distance `leg` from the corner.
fn cut_at(arms: ArmPair<'_>, leg: f64) -> Option<f64> {
    let a = arms.first.at(reach(arms.first, arms.first_end, leg)?);
    let b = arms.second.at(reach(arms.second, arms.second_end, leg)?);
    Some(a.distance(b))
}

/// The equal leg whose cut is `cut` long, by halving: the cut grows with the legs near the corner. A leg as long as
/// the cut need not fit: the cut across a square corner of sides 12 is 16 at legs of 11.3, and refusing the leg of 16
/// refused the chamfer. The legs are doubled until the cut is reached; a doubled leg past what both arms reach is
/// brought back to the longest leg they reach, and the cut must fit within it. Reported behaviour: a corner of 5 deg
/// with an arm 0.01 long refused an equal chamfer whose legs of 0.0096 fit, because the doubling stepped from 0.0067
/// past the arm's end.
fn equal_leg(arms: ArmPair<'_>, cut: f64) -> Option<f64> {
    let mut near = 0.0;
    let mut far = cut;
    loop {
        match cut_at(arms, far) {
            Some(across) if across >= cut => break,
            Some(_) => {
                near = far;
                far *= 2.0;
            }
            None => {
                let (mut fits, mut not) = (near, far);
                for _ in 0..HALVINGS {
                    let mid = f64::midpoint(fits, not);
                    if cut_at(arms, mid).is_some() {
                        fits = mid;
                    } else {
                        not = mid;
                    }
                }
                if cut_at(arms, fits)? < cut {
                    return None;
                }
                far = fits;
                break;
            }
        }
    }
    for _ in 0..HALVINGS {
        let mid = f64::midpoint(near, far);
        if cut_at(arms, mid)? >= cut {
            far = mid;
        } else {
            near = mid;
        }
    }
    Some(far)
}

/// The leg on the second arm whose cut from `from` (the end of the first leg) makes `angle` with the first curve's
/// way back to the corner; the angle grows with the leg.
fn angled_leg(arms: ArmPair<'_>, from: Point2, angle: Angle) -> Option<f64> {
    let back = arms.corner() - from;
    let want = angle.to_radians();
    let angle_at = |leg: f64| -> Option<f64> {
        let across = arms.second.at(reach(arms.second, arms.second_end, leg)?) - from;
        let scale = back.length() * across.length();
        (scale > tol::DIRECTION).then(|| back.angle_to(across).to_radians())
    };
    let mut near = 0.0;
    let mut far = back.length().max(tol::SAME_POINT.mm);
    while angle_at(far)? < want {
        near = far;
        far *= 2.0;
    }
    for _ in 0..HALVINGS {
        let mid = f64::midpoint(near, far);
        if angle_at(mid)? >= want {
            far = mid;
        } else {
            near = mid;
        }
    }
    Some(far)
}

/// A piece of a curve leaving a crossing, as a cut there leaves it: the piece, run the way the curve runs, and its end
/// standing on the crossing.
#[derive(Clone, Debug, PartialEq)]
pub struct Half {
    /// The piece, run the way the curve runs.
    pub curve: Curve,
    /// The end of the piece standing on the crossing.
    pub end: End,
}

impl Curve {
    /// The pieces of this curve leaving `at`, where `other` crosses it, as a cut there leaves them, each run so it
    /// STARTS at `at`: an open curve gives two (one where `at` is its end); a closed one is cut at every place `other`
    /// meets it, so the two pieces run from `at` to the meetings either side (met at one place alone, it is cut there
    /// and half way round).
    #[must_use]
    pub fn halves_at(&self, other: &Curve, at: Point2) -> Vec<Curve> {
        self.halves_leaving(other, at)
            .into_iter()
            .map(|half| match half.end {
                End::Start => half.curve,
                End::Finish => half.curve.reversed(),
            })
            .collect()
    }

    /// The pieces of [`Curve::halves_at`] run the way this curve runs, each with its end on the crossing: the piece on
    /// from `at` first (its start there), the piece up to `at` second (its finish there).
    #[must_use]
    pub fn halves_leaving(&self, other: &Curve, at: Point2) -> Vec<Half> {
        let t = self.nearest(at).t;
        let range = self.range();
        let slack = PLACE_SLACK * (range.to - range.from).abs().max(1.0);
        let mut out = Vec::new();
        if !self.is_closed() {
            if t < range.to - slack {
                out.push(Half { curve: self.piece(Span { from: t, to: range.to }), end: End::Start });
            }
            if t > range.from + slack {
                out.push(Half { curve: self.piece(Span { from: range.from, to: t }), end: End::Finish });
            }
            return out;
        }
        let width = range.to - range.from;
        let mut places: Vec<f64> = self.meet(other, MeetReach::Stitch).iter().map(|m| m.on_first).collect();
        places.sort_by(f64::total_cmp);
        places.dedup_by(|a, b| (*a - *b).abs() <= slack);
        if let [only] = places[..] {
            places.push(range.from + (only - range.from + 0.5 * width).rem_euclid(width));
            places.sort_by(f64::total_cmp);
        }
        let (Some(&first), Some(&last)) = (places.first(), places.last()) else {
            return out;
        };
        let next = places.iter().copied().find(|p| *p > t + slack).unwrap_or(first);
        let previous = places.iter().copied().rev().find(|p| *p < t - slack).unwrap_or(last);
        // A span with `to < from` runs through the seam of a closed curve.
        out.push(Half { curve: self.piece(Span { from: t, to: next }), end: End::Start });
        out.push(Half { curve: self.piece(Span { from: previous, to: t }), end: End::Finish });
        out
    }

    /// The centres of the circles of `radius` touching both curves: where their offsets by the radius meet, on either
    /// side of each, settled on the true distances. A line counts as the whole straight line it lies on.
    #[must_use]
    pub fn centres_touching(&self, other: &Curve, radius: Length) -> Vec<Point2> {
        let r = radius.mm;
        if !r.is_finite() || r <= tol::SAME_POINT.mm {
            return Vec::new();
        }
        let whole = |c: &Curve| match c {
            Curve::Line(s) => match (s.to - s.from).unit() {
                Some(u) => {
                    let far = u.get() * WHOLE_LINE;
                    Curve::Line(Segment2 { from: s.from - far, to: s.to + far })
                }
                None => c.clone(),
            },
            Curve::Round(_) | Curve::Oval(_) | Curve::Spline(_) => c.clone(),
        };
        let (a, b) = (whole(self), whole(other));
        let mut out = Vec::new();
        for side_a in [-r, r] {
            for side_b in [-r, r] {
                for piece_a in offset_pieces(&a, side_a) {
                    for piece_b in offset_pieces(&b, side_b) {
                        out.extend(
                            piece_a
                                .meet(&piece_b, MeetReach::Stitch)
                                .into_iter()
                                .map(|m| standing_off(Touched { a: &a, b: &b }, r, m.at)),
                        );
                    }
                }
            }
        }
        out
    }
}

/// The Newton steps that settle a centre at the radius from two curves; 8 bring a centre found on offsets laid within
/// `tol::OFFSET` to the rounding of `f64` (a circle of 3 touching a spline and a line came out of radius 2.999998
/// without them).
const STANDING_STEPS: u32 = 8;

/// Two curves a circle touches.
#[derive(Clone, Copy)]
struct Touched<'a> {
    a: &'a Curve,
    b: &'a Curve,
}

/// The centre `r` off both curves, from `start` near it, by Newton steps on the two distances.
fn standing_off(pair: Touched<'_>, r: f64, start: Point2) -> Point2 {
    let Touched { a, b } = pair;
    let mut centre = start;
    for _ in 0..STANDING_STEPS {
        let (foot_a, foot_b) = (a.nearest(centre).point, b.nearest(centre).point);
        let (Some(away_a), Some(away_b)) = ((centre - foot_a).unit(), (centre - foot_b).unit()) else {
            break;
        };
        let (away_a, away_b) = (away_a.get(), away_b.get());
        let (miss_a, miss_b) = (centre.distance(foot_a) - r, centre.distance(foot_b) - r);
        let det = away_a.cross(away_b);
        if det.abs() <= tol::DIRECTION {
            break;
        }
        let step =
            Vec2 { x: (miss_a * away_b.y - miss_b * away_a.y) / det, y: (away_a.x * miss_b - away_b.x * miss_a) / det };
        centre = centre - step;
        if step.length() <= tol::DIRECTION {
            break;
        }
    }
    centre
}
