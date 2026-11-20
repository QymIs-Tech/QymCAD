//! THE READING OF CURVES OF ANY KIND for the constraints on them: a point on a curve, two curves touching, the least
//! distance between a point or a curve and a curve, where a curve is a spline or an ellipse with no equation a pair of
//! points satisfies. Each is read off the curve as it stands at the unknowns of the solve - how far the point stands
//! off the curve, how far apart the curves stand where they run the same way - found by a search along the curves.
//! The rows and their slopes are made of these readings in [`super::curve_rows`].

use super::plain::PlainProducts;

use qymcad_curve2::{Arc2, BSpline, Closure, Curve, EllipseArc2, Ends2, Segment2, Span, SplineThrough, Sweep};
use qymcad_math::{Angle, Best, Point2, Vec2};

use super::layout::{Now, curve_points};
use super::{CurvePair, CurveVar, CurvesApart, DistanceEnds, PointKey, TouchPlaces};

/// How far a line is read past its ends where a curve touches it or a distance is measured to it, in lengths of the
/// line: a line is touched on the straight it lies on, as every sketcher reads it.
const LINE_REACH: f64 = 10.0;

/// How many places of a curve the search for where two curves come nearest starts from.
const LOOKS: u32 = 64;

/// How many places of each tangent run past the end of an open curve the search looks at: a straight turns nowhere,
/// so a few are enough.
const PAST_LOOKS: u32 = 8;

/// How far an open curve is read on past each of its ends along its tangent there, in lengths of the curve, where it
/// is read for a touching. Two splines whose nearest places are their ends run the same way nowhere on themselves;
/// read as drawn they met end to end and stood still with their ends 52 deg apart.
const GONE_ON: f64 = 3.0;

/// A share of a curve within this of 0 or 1 is at its end.
const AT_END: f64 = 1e-9;

/// A point closer than this to a curve stands on it: no way from the curve to it can be read.
const ON_CURVE: f64 = 1e-12;

/// A way shorter than this has no direction; the curve is read as running along X there.
const NO_WAY: f64 = 1e-15;

/// The shortest length a curve is read along.
const SHORTEST: f64 = 1e-9;

/// The golden section: 40 sections shrink a bracket by 0.618^40, below 1e-8 of the spacing of the looks.
const GOLDEN: f64 = 0.618_033_988_749_895;

/// How many golden sections narrow a turning place.
const GOLDEN_STEPS: u32 = 40;

/// How many halvings find where the sine between the two ways turns nought: 60 halve a bracket of two looks below
/// 1e-18 of it, past the resolution of a share.
const ROOT_STEPS: u32 = 60;

/// A turning of the distance where the place nearest on the other curve leaps from one branch to another is a corner
/// of the distance, not a place the two run the same way: past this sine between the way of one and the normal of
/// the other the place is passed over. Measured: the ways at such a corner stood 0.33 deg apart, and the gap read
/// there moved off its row by 0.5 per cent.
const CORNER: f64 = 1e-6;

/// How a curve is read.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Reading {
    /// As drawn, a line on its whole straight: a distance.
    Distance,
    /// Gone on past the ends of an open curve: a touching.
    Touching,
}

/// How far a line reaches.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Reach {
    /// Between its ends.
    Ends,
    /// Along the straight it lies on.
    Straight,
}

/// A curve laid where its points stand, its parameter read as a share from 0 at its start to 1 at its end.
struct Laid {
    curve: Curve,
    run: Span,
}

/// The place of a laid curve nearest a point.
#[derive(Clone, Copy)]
struct Near {
    share: f64,
    point: Point2,
    off: f64,
}

impl Laid {
    fn of(var: &CurveVar, now: &Now<'_>, reach: Reach) -> Option<Laid> {
        let curve = curve_of(var, now, reach)?;
        let run = curve.range();
        Some(Laid { curve, run })
    }

    fn parameter(&self, share: f64) -> f64 {
        self.run.from + share * (self.run.to - self.run.from)
    }

    fn share_of(&self, t: f64) -> f64 {
        let width = self.run.to - self.run.from;
        if width.abs() > SHORTEST { (t - self.run.from) / width } else { 0.0 }
    }

    fn at(&self, share: f64) -> Point2 {
        self.curve.at(self.parameter(share))
    }

    /// The way the curve runs at `share`, of unit length. A line shorter than the direction rule of the curve still
    /// runs from its start to its end; a curve with no way at all runs along X - read as running nowhere, a line of
    /// 1e-14 mm stood at nought from every other curve and a distance to it was found everywhere.
    fn tangent(&self, share: f64) -> Vec2 {
        if let Some(way) = self.curve.tangent(self.parameter(share)) {
            return way.get();
        }
        let run = match &self.curve {
            Curve::Line(segment) => segment.to - segment.from,
            Curve::Round(_) | Curve::Oval(_) | Curve::Spline(_) => Vec2::ZERO,
        };
        let length = run.length();
        if length < NO_WAY { Vec2 { x: 1.0, y: 0.0 } } else { run * (1.0 / length) }
    }

    fn nearest(&self, p: Point2) -> Near {
        let found = self.curve.nearest(p);
        Near { share: self.share_of(found.t), point: found.point, off: found.point.distance(p) }
    }

    fn closed(&self) -> bool {
        self.curve.is_closed()
    }
}

/// The curve of `var` where its points stand.
fn curve_of(var: &CurveVar, now: &Now<'_>, reach: Reach) -> Option<Curve> {
    match var {
        CurveVar::Point { .. } => None,
        CurveVar::Line(line) => {
            let (from, to) = (now.point(line.from)?, now.point(line.to)?);
            let segment = match reach {
                Reach::Ends => Segment2 { from, to },
                Reach::Straight => {
                    let run = to - from;
                    Segment2 { from: from - run * LINE_REACH, to: to + run * LINE_REACH }
                }
            };
            Some(Curve::Line(segment))
        }
        CurveVar::Circle { centre } => Some(Curve::Round(Arc2 {
            centre: now.point(*centre)?,
            radius: now.radius(*centre)?,
            start: Angle::ZERO,
            sweep: Sweep::Whole,
        })),
        CurveVar::Arc(arc) => {
            // An arc stands at the distance of its start from its centre, not at the unknown radius of its centre: its
            // ends are held on that radius by rows of their own, and a row on the arc reads the arc as its points draw
            // it, as the document reads it ([`Arc2::from_ends`]).
            let ends = Ends2 { start: now.point(arc.start)?, end: now.point(arc.end)? };
            Arc2::from_ends(now.point(arc.centre)?, ends, arc.winding).map(Curve::Round)
        }
        CurveVar::Ellipse { ellipse, span } => {
            let centre = now.point(ellipse.centre)?;
            let major = now.point(ellipse.major)? - centre;
            let minor = now.point(ellipse.minor)? - centre;
            let whole = EllipseArc2 { centre, major, minor, start: Angle::ZERO, sweep: Sweep::Whole };
            let Some(span) = span else {
                return Some(Curve::Oval(whole));
            };
            // An arc of an ellipse with an axis of no size has no eccentric angle to start or end at.
            let ends = Ends2 { start: now.point(span.from)?, end: now.point(span.to)? };
            whole.between_ends(ends, span.winding).map(Curve::Oval)
        }
        CurveVar::Spline(spline) => {
            let nodes = spline.nodes.iter().map(|key| now.point(*key)).collect::<Option<Vec<Point2>>>()?;
            let through = SplineThrough { nodes, handles: spline.handles.clone(), closure: spline.closure };
            BSpline::through(&through).ok().map(Curve::Spline)
        }
    }
}

/// How hard a curve is to read along: a point or a line 0, a circle or an arc 1, an ellipse 2, a spline 3. Of two
/// curves the simpler is the one read along.
fn order(var: &CurveVar) -> u8 {
    match var {
        CurveVar::Point { .. } | CurveVar::Line(_) => 0,
        CurveVar::Circle { .. } | CurveVar::Arc(_) => 1,
        CurveVar::Ellipse { .. } => 2,
        CurveVar::Spline(_) => 3,
    }
}

/// The two ends of an open curve.
#[derive(Clone, Copy)]
struct EndKeys {
    first: PointKey,
    last: PointKey,
}

fn open_ends(var: &CurveVar) -> Option<EndKeys> {
    match var {
        CurveVar::Line(line) => Some(EndKeys { first: line.from, last: line.to }),
        CurveVar::Arc(arc) => Some(EndKeys { first: arc.start, last: arc.end }),
        CurveVar::Ellipse { span: Some(span), .. } => Some(EndKeys { first: span.from, last: span.to }),
        CurveVar::Spline(spline) => match spline.closure {
            Closure::Open => Some(EndKeys { first: *spline.nodes.first()?, last: *spline.nodes.last()? }),
            Closure::Closed => None,
        },
        CurveVar::Point { .. } | CurveVar::Circle { .. } | CurveVar::Ellipse { span: None, .. } => None,
    }
}

fn as_point(var: &CurveVar) -> Option<PointKey> {
    match var {
        CurveVar::Point { point } => Some(*point),
        CurveVar::Line(_)
        | CurveVar::Circle { .. }
        | CurveVar::Arc(_)
        | CurveVar::Ellipse { .. }
        | CurveVar::Spline(_) => None,
    }
}

/// Where a point is measured to a curve: the share nearest it, and the way the distance is read there - the normal of
/// the curve, or, where the place is an end of an open curve, the way from that end to the point. Read along the normal
/// at an end, a point 11 mm off the end of a spline along its tangent stood nought off it.
#[derive(Clone, Copy)]
pub(super) struct Foot {
    share: f64,
    way: Vec2,
}

pub(super) fn foot(now: &Now<'_>, point: PointKey, on: &CurveVar) -> Option<Foot> {
    let laid = Laid::of(on, now, Reach::Straight)?;
    let q = now.point(point)?;
    let near = laid.nearest(q);
    let at_end = !laid.closed() && (near.share < AT_END || near.share > 1.0 - AT_END) && near.off > ON_CURVE;
    let way = if at_end { (q - near.point) * (1.0 / near.off) } else { laid.tangent(near.share).left() };
    Some(Foot { share: near.share, way })
}

/// How far `point` stands off `on` at a foot found before, to its left positive.
pub(super) fn point_off_at(now: &Now<'_>, point: PointKey, on: &CurveVar, foot: Foot) -> Option<f64> {
    let q = now.point(point)?;
    let laid = Laid::of(on, now, Reach::Straight)?;
    Some((q - laid.at(foot.share)).plain_dot(foot.way))
}

/// A curve read gone on past its ends along its tangents there; a closed curve is itself.
struct Gone {
    laid: Laid,
    length: f64,
    reading: Reading,
}

/// The run of shares a gone curve is read over.
#[derive(Clone, Copy)]
struct Bounds {
    low: f64,
    high: f64,
}

impl Gone {
    fn of(var: &CurveVar, now: &Now<'_>, reading: Reading) -> Option<Gone> {
        let reach = match reading {
            Reading::Distance => Reach::Straight,
            Reading::Touching => Reach::Ends,
        };
        let laid = Laid::of(var, now, reach)?;
        let length = laid.curve.length().max(SHORTEST);
        Some(Gone { laid, length, reading })
    }

    fn past(&self) -> f64 {
        match self.reading {
            Reading::Distance => 0.0,
            Reading::Touching => GONE_ON,
        }
    }

    fn closed(&self) -> bool {
        self.laid.closed()
    }

    fn bounds(&self) -> Bounds {
        if self.closed() {
            Bounds { low: 0.0, high: 1.0 }
        } else {
            Bounds { low: -self.past(), high: 1.0 + self.past() }
        }
    }

    fn at(&self, t: f64) -> Point2 {
        if self.closed() {
            return self.laid.at(t.rem_euclid(1.0));
        }
        let past = |end: f64, by: f64| self.laid.at(end) + self.laid.tangent(end) * (by * self.length);
        if t < 0.0 {
            past(0.0, t)
        } else if t > 1.0 {
            past(1.0, t - 1.0)
        } else {
            self.laid.at(t)
        }
    }

    fn tangent(&self, t: f64) -> Vec2 {
        if self.closed() { self.laid.tangent(t.rem_euclid(1.0)) } else { self.laid.tangent(t.clamp(0.0, 1.0)) }
    }

    fn normal(&self, t: f64) -> Vec2 {
        self.tangent(t).left()
    }

    /// The share nearest `q`, on the curve or on its tangent past an end.
    fn nearest(&self, q: Point2) -> f64 {
        let near = self.laid.nearest(q).share;
        if self.closed() {
            return near;
        }
        let along = |end: f64| (q - self.laid.at(end)).plain_dot(self.laid.tangent(end)) / self.length;
        let past = self.past();
        if past > 0.0 && near < AT_END && along(0.0) < 0.0 {
            return along(0.0).max(-past);
        }
        if past > 0.0 && near > 1.0 - AT_END && along(1.0) > 0.0 {
            return 1.0 + along(1.0).min(past);
        }
        near
    }
}

/// The order a pair was read in.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Order {
    /// The first is read to, the second along.
    AsGiven,
    /// The second is read to, the first along.
    Swapped,
}

/// Places on the curve read to and on the curve read along.
#[derive(Clone, Copy)]
struct Places {
    on_to: f64,
    on_along: f64,
}

/// Where two curves are read as touching.
pub(super) struct Touching<'c> {
    to: &'c CurveVar,
    along: &'c CurveVar,
    places: Places,
    reading: Reading,
    order: Order,
}

/// Two curves of a constraint, in its order.
#[derive(Clone, Copy)]
pub(super) struct Pair<'c> {
    pub(super) first: &'c CurveVar,
    pub(super) second: &'c CurveVar,
}

pub(super) fn touching<'c>(
    now: &Now<'_>,
    pair: Pair<'c>,
    near: Option<TouchPlaces>,
    reading: Reading,
) -> Option<Touching<'c>> {
    let read = |order: Order| -> Option<Touching<'c>> {
        let (to, along, hint) = match order {
            Order::AsGiven => (pair.first, pair.second, near.map(|h| Places { on_to: h.first, on_along: h.second })),
            Order::Swapped => (pair.second, pair.first, near.map(|h| Places { on_to: h.second, on_along: h.first })),
        };
        let gone = GonePair { to: Gone::of(to, now, reading)?, along: Gone::of(along, now, reading)? };
        let places = turning_place(&gone, hint)?;
        Some(Touching { to, along, places, reading, order })
    };
    // a touching is read along the simpler curve to the other; a least distance along the curve whose nearest place
    // is searched (an ellipse, a spline) to the one whose nearest place is a formula (a line, a circle), the search
    // then run once a look and not once a look of each of its own looks. Measured on an ellipse and a line in the
    // test build: 30 ms a reading along the line, 0.08 ms along the ellipse
    let simpler_first = order(pair.first) < order(pair.second);
    let along_first = match reading {
        Reading::Touching => simpler_first,
        Reading::Distance => order(pair.second) < order(pair.first),
    };
    let (first, then) = if along_first { (Order::Swapped, Order::AsGiven) } else { (Order::AsGiven, Order::Swapped) };
    read(first).or_else(|| read(then))
}

/// The gap at the places of `touching`, along the normal of the curve read to.
pub(super) fn gap_at(now: &Now<'_>, touching: &Touching<'_>) -> Option<f64> {
    let to = Gone::of(touching.to, now, touching.reading)?;
    let along = Gone::of(touching.along, now, touching.reading)?;
    let qa = to.at(touching.places.on_to);
    let qb = along.at(touching.places.on_along);
    Some((qb - qa).plain_dot(to.normal(touching.places.on_to)))
}

/// Two gone curves: the one read to and the one read along.
struct GonePair {
    to: Gone,
    along: Gone,
}

/// The distance from the curve read along at `t` to the curve read to, to its left positive, and the share on it.
struct Across {
    off: f64,
    on_to: f64,
}

fn across(pair: &GonePair, t: f64) -> Across {
    let q = pair.along.at(t);
    let on_to = pair.to.nearest(q);
    let at = pair.to.at(on_to);
    let off = (q - at).plain_dot(pair.to.normal(on_to));
    // past an end of an open curve read as drawn, the whole distance to the end, on the side it stands: its part
    // across the normal there put a spline 10.2 from a circle it stood 4 from
    let drawn_end =
        !pair.to.closed() && pair.to.reading == Reading::Distance && (on_to < AT_END || on_to > 1.0 - AT_END);
    if drawn_end { Across { off: q.distance(at).copysign(off), on_to } } else { Across { off, on_to } }
}

/// The shares to look at along the curve read along.
fn looks(along: &Gone) -> Vec<f64> {
    let closed = along.closed();
    let bounds = along.bounds();
    let mut places = Vec::new();
    if !closed {
        places.extend((0..PAST_LOOKS).map(|k| bounds.low - bounds.low * f64::from(k) / f64::from(PAST_LOOKS)));
    }
    let inner = if closed { LOOKS } else { LOOKS - 1 };
    places.extend((0..LOOKS).map(|k| f64::from(k) / f64::from(inner)));
    if !closed {
        places.extend((1..=PAST_LOOKS).map(|k| 1.0 + (bounds.high - 1.0) * f64::from(k) / f64::from(PAST_LOOKS)));
    }
    places
}

/// The places where the signed distance from the curve read along to the curve read to stops growing or shrinking
/// along it: those nearest `near` where it is given, else those standing nearest nought; `None` where there are none.
fn turning_place(pair: &GonePair, near: Option<Places>) -> Option<Places> {
    let closed = pair.along.closed();
    let places = looks(&pair.along);
    let count = places.len();
    if count < 3 {
        return None;
    }
    let off: Vec<f64> = places.iter().map(|t| across(pair, *t).off).collect();
    let range = if closed { 0..count } else { 1..count - 1 };
    let mut best = Best::least();
    for k in range {
        let (before, after) = ((k + count - 1) % count, (k + 1) % count);
        let (l, m, r) = (off[before], off[k], off[after]);
        let sign = if m <= l && m <= r {
            1.0
        } else if m >= l && m >= r {
            -1.0
        } else {
            continue;
        };
        let low = places[before];
        let mut high = places[after];
        if closed && high < low {
            high += 1.0;
        }
        let t_along = turning_share(pair, Bracket { low, high }, sign);
        let t_along = if closed { t_along.rem_euclid(1.0) } else { t_along };
        let found = across(pair, t_along);
        if pair.along.tangent(t_along).plain_dot(pair.to.normal(found.on_to)).abs() > CORNER {
            continue;
        }
        let on_to = if pair.to.closed() { found.on_to.rem_euclid(1.0) } else { found.on_to };
        let score = near.map_or(found.off.abs(), |hint| {
            apart(&pair.to, Shares { share: on_to, hint: hint.on_to })
                + apart(&pair.along, Shares { share: t_along, hint: hint.on_along })
        });
        best.offer(score, Places { on_to, on_along: t_along });
    }
    best.found()
}

/// The share of the turning place within `bracket`: the least of `sign x off` by golden sections, or, where the sine
/// there stands over [`CORNER`], the root of the sine. The least of the gap is known only to the flat of the gap: 1e5
/// off the origin the gap of a circle touching a spline is flat to its last bit over 8e-6 mm, and the sine at the
/// least found stood 1.2e-6 to 3.6e-6; the sine, the slope of the gap, crosses nought there and is found by halving.
fn turning_share(pair: &GonePair, bracket: Bracket, sign: f64) -> f64 {
    let least = golden(pair, bracket, sign);
    if sine_at(pair, least).abs() > CORNER { sine_root(pair, bracket).unwrap_or(least) } else { least }
}

/// The sine between the way of the curve read along at `t` and the normal of the other at the place nearest it: nought
/// where the two run the same way.
fn sine_at(pair: &GonePair, t: f64) -> f64 {
    pair.along.tangent(t).plain_dot(pair.to.normal(across(pair, t).on_to))
}

/// Where in `bracket` the sine of [`sine_at`] turns nought, by halving; `None` where it keeps its sign at both ends.
/// A leap of the nearest place from one branch to another turns the sign too, but the sine stays far from nought
/// there (5.8e-3 at the corner measured for [`CORNER`]), so the corner is still passed over. A bracket holding both a
/// corner and a true root turns the sign twice: no root is found, and the golden least stands as found. The halving
/// stops where the middle is one of the ends: the bracket holds no share between them.
fn sine_root(pair: &GonePair, bracket: Bracket) -> Option<f64> {
    let mut run = bracket;
    let low_below = sine_at(pair, run.low) < 0.0;
    if low_below == (sine_at(pair, run.high) < 0.0) {
        return None;
    }
    for _ in 0..ROOT_STEPS {
        let middle = f64::midpoint(run.low, run.high);
        if middle <= run.low || middle >= run.high {
            break;
        }
        if (sine_at(pair, middle) < 0.0) == low_below {
            run.low = middle;
        } else {
            run.high = middle;
        }
    }
    Some(f64::midpoint(run.low, run.high))
}

/// A run of shares a turning place lies in.
#[derive(Clone, Copy)]
struct Bracket {
    low: f64,
    high: f64,
}

/// The least of `sign x off` within the bracket by golden sections: the distance is flat there, so the sections leave
/// it exact.
fn golden(pair: &GonePair, bracket: Bracket, sign: f64) -> f64 {
    let value = |t: f64| sign * across(pair, t).off;
    let (mut low, mut high) = (bracket.low, bracket.high);
    let mut x1 = high - GOLDEN * (high - low);
    let mut x2 = low + GOLDEN * (high - low);
    let mut f1 = value(x1);
    let mut f2 = value(x2);
    for _ in 0..GOLDEN_STEPS {
        if f1 < f2 {
            high = x2;
            x2 = x1;
            f2 = f1;
            x1 = high - GOLDEN * (high - low);
            f1 = value(x1);
        } else {
            low = x1;
            x1 = x2;
            f1 = f2;
            x2 = low + GOLDEN * (high - low);
            f2 = value(x2);
        }
    }
    if f1 < f2 { x1 } else { x2 }
}

/// A share found and the share it is compared with.
#[derive(Clone, Copy)]
struct Shares {
    share: f64,
    hint: f64,
}

/// How far a share of `curve` stands from another, round a closed curve the shorter way.
fn apart(curve: &Gone, shares: Shares) -> f64 {
    let Shares { share, hint } = shares;
    if curve.closed() {
        (share - hint).rem_euclid(1.0).min((hint - share).rem_euclid(1.0))
    } else {
        (share - hint).abs()
    }
}

/// The sine of the turn between the way of the curve of the pair that ends at `end`, there, and the way of the other
/// at the place nearest `end`. Read by the gap there instead, the end lying on the other curve leaves the gap growing
/// with the square of the turn, and a solve stopped with the ways 3.5 deg apart.
pub(super) fn end_turn(now: &Now<'_>, pair: Pair<'_>, end: PointKey) -> Option<f64> {
    let ends_at = |var: &CurveVar| open_ends(var).is_some_and(|e| e.first == end || e.last == end);
    let (owner, other) = if ends_at(pair.first) { (pair.first, pair.second) } else { (pair.second, pair.first) };
    let owner = Laid::of(owner, now, Reach::Ends)?;
    let other = Laid::of(other, now, Reach::Straight)?;
    let q = now.point(end)?;
    let share = if owner.at(0.0).distance(q) <= owner.at(1.0).distance(q) { 0.0 } else { 1.0 };
    let way = owner.tangent(share);
    let other_way = other.tangent(other.nearest(q).share);
    Some(way.x * other_way.y - way.y * other_way.x)
}

/// Where the least distance between two things stands.
pub(super) enum Nearest<'c> {
    /// Between a place of each where they run the same way.
    Pair(Touching<'c>),
    /// From a point, or an end of an open curve, to the place of the other nearest it.
    End { point: PointKey, on: &'c CurveVar, foot: Foot },
}

/// The least distance, signed by the side, and where it stands.
pub(super) struct Least<'c> {
    pub(super) value: f64,
    pub(super) at: Nearest<'c>,
}

/// The least distance between a point or a curve and a curve, as drawn: of the places two curves run the same way and
/// of the ends of an open one, the nearest. Read past its end, the distance from a circle to a spline was taken to the
/// straight the spline goes on along, 10.2 where the spline stood 4 off.
pub(super) fn least<'c>(now: &Now<'_>, pair: Pair<'c>) -> Option<Least<'c>> {
    let end = |point: PointKey, on: &'c CurveVar| -> Option<Least<'c>> {
        let foot = foot(now, point, on)?;
        Some(Least { value: point_off_at(now, point, on, foot)?, at: Nearest::End { point, on, foot } })
    };
    let mut found: Vec<Least<'c>> = Vec::new();
    let turned = Pair { first: pair.second, second: pair.first };
    if let Some(point) = as_point(pair.first) {
        found.extend(end(point, pair.second));
    } else if let Some(point) = as_point(pair.second) {
        found.extend(end(point, pair.first));
    } else {
        if let Some(t) = touching(now, pair, None, Reading::Distance) {
            found.extend(gap_at(now, &t).map(|value| Least { value, at: Nearest::Pair(t) }));
        }
        for side in [pair, turned] {
            if matches!(side.first, CurveVar::Line(_)) {
                continue;
            }
            for point in open_ends(side.first).into_iter().flat_map(|e| [e.first, e.last]) {
                found.extend(end(point, side.second));
            }
        }
    }
    found.into_iter().min_by(|a, b| a.value.abs().total_cmp(&b.value.abs()))
}

/// The least distance read where `at` stands, its places held.
pub(super) fn least_at(now: &Now<'_>, at: &Nearest<'_>) -> Option<f64> {
    match at {
        Nearest::Pair(t) => gap_at(now, t),
        Nearest::End { point, on, foot } => point_off_at(now, *point, on, *foot),
    }
}

/// Where two curves touch or would, at `now`; places in the order of the pair.
pub(crate) fn touch_places(now: &Now<'_>, pair: &CurvePair) -> Option<TouchPlaces> {
    let t = touching(now, Pair { first: &pair.first, second: &pair.second }, pair.near, Reading::Touching)?;
    Some(match t.order {
        Order::AsGiven => TouchPlaces { first: t.places.on_to, second: t.places.on_along },
        Order::Swapped => TouchPlaces { first: t.places.on_along, second: t.places.on_to },
    })
}

/// The two ends of the least distance between `from` and `to`, the first on `from`.
pub(crate) fn least_ends(now: &Now<'_>, curves: &CurvesApart) -> Option<DistanceEnds> {
    let (from, to) = (&curves.from, &curves.to);
    let found = least(now, Pair { first: from, second: to })?;
    match found.at {
        Nearest::End { point, on, foot } => {
            let q = now.point(point)?;
            let f = Laid::of(on, now, Reach::Straight)?.at(foot.share);
            let of_from = curve_points(from).contains(&point) && !core::ptr::eq(on, from);
            Some(if of_from { DistanceEnds { from: q, to: f } } else { DistanceEnds { from: f, to: q } })
        }
        Nearest::Pair(t) => {
            let a = Gone::of(t.to, now, t.reading)?.at(t.places.on_to);
            let b = Gone::of(t.along, now, t.reading)?.at(t.places.on_along);
            Some(match t.order {
                Order::AsGiven => DistanceEnds { from: a, to: b },
                Order::Swapped => DistanceEnds { from: b, to: a },
            })
        }
    }
}
