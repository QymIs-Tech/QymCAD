//! The meetings of any other pair, laid out as points and settled from their starts, the touches found by golden
//! sections, and the crossings of a curve with itself.

use qymcad_math::{Box2, Bracket, Length, Point2, Tried, Vec2, golden_least, tol};

use super::{Apart, Both, Found, Meeting, bend_radius, distinct};
use crate::arrange::{BoxPair, meeting_boxes};
use crate::contour::{Closure, default_sag};
use crate::{At, Curve, Span};

/// The most settling steps a start is given. A step about doubles the correct digits of a crossing (it is Newton's
/// step on the two parameters), so a start that has not settled in forty is no crossing; the loop ends sooner as soon
/// as a step brings the two points no closer.
const SETTLE_STEPS: usize = 40;

/// The steps of the golden-section search for a touch: each keeps 0.618 of the window, so forty narrow it to 4e-9 of
/// itself, below what the least of a smooth distance can be told by (the root of the rounding, 1.5e-8).
const GOLDEN_STEPS: usize = 40;

/// How many pieces the search lays per piece of the curve's own polyline: a start stands within half a piece of the
/// meeting it settles onto.
const LAID_DENSITY: u32 = 2;

/// How many sags two laid pieces may stand apart and still give a start: two curves nearly touching come within a
/// sag of each other between the points they are laid at, so four leave room for both layouts' sag and the pass.
const NEAR_SAGS: f64 = 4.0;

/// A point a curve is laid at, with its parameter.
#[derive(Clone, Copy, Debug)]
struct Place {
    t: f64,
    point: Point2,
}

/// A curve laid as points, for the search.
struct Laid {
    places: Vec<Place>,
    sag: f64,
}

/// A straight piece of a layout: its two places.
#[derive(Clone, Copy, Debug)]
struct LaidPiece {
    start: Place,
    end: Place,
}

impl Laid {
    /// The curve laid with `LAID_DENSITY` pieces per piece of its polyline at the sag of its size.
    fn of(curve: &Curve) -> Laid {
        let sag = default_sag(curve);
        let own = curve.places(sag);
        let first = own.first().copied().unwrap_or(curve.range().from);
        let within = own.windows(2).flat_map(|run| {
            let run = Span { from: run[0], to: run[1] };
            (1..=LAID_DENSITY).map(move |k| run.from + (run.to - run.from) * f64::from(k) / f64::from(LAID_DENSITY))
        });
        let places = core::iter::once(first).chain(within).map(|t| Place { t, point: curve.at(t) }).collect();
        Laid { places, sag: sag.mm }
    }

    /// The pieces between consecutive places.
    fn pieces(&self) -> Vec<LaidPiece> {
        self.places
            .windows(2)
            .filter_map(|pair| match pair {
                [start, end] => Some(LaidPiece { start: *start, end: *end }),
                _ => None,
            })
            .collect()
    }
}

/// The box of a laid piece grown by `margin` on every side.
fn piece_box(piece: &LaidPiece, margin: Length) -> Box2 {
    Box2::of_points([piece.start.point, piece.end.point]).grown(margin)
}

/// The meetings of any two curves by their layouts: the pieces of the two that come within `NEAR_SAGS` sags of each
/// other (found by a sweep of their boxes, not every pair), the starts they give settled onto both curves.
pub(super) fn laid_meetings(pair: &Both<'_, Curve>) -> Vec<Found> {
    let first = pair.first;
    let second = pair.second;
    let laid_first = Laid::of(first);
    let laid_second = Laid::of(second);
    let near = NEAR_SAGS * laid_first.sag.max(laid_second.sag);
    let pieces_first = laid_first.pieces();
    let pieces_second = laid_second.pieces();
    let boxes: Vec<Box2> =
        pieces_first.iter().chain(&pieces_second).map(|piece| piece_box(piece, Length::mm(0.5 * near))).collect();
    let split = pieces_first.len();
    let (boxes_first, boxes_second) = boxes.split_at(split);
    let first_on_second = Ride::of(&laid_first, second, pair.holds)
        .map(|ride| ride.beside(boxes_first, &Beside { pieces: &pieces_second, boxes: boxes_second }));
    let second_on_first = Ride::of(&laid_second, first, pair.holds)
        .map(|ride| ride.beside(boxes_second, &Beside { pieces: &pieces_first, boxes: boxes_first }));
    let mut out = Vec::new();
    for BoxPair { first: k, second: j } in meeting_boxes(&boxes) {
        if k >= split || j < split {
            continue;
        }
        let (Some(first_piece), Some(second_piece)) = (pieces_first.get(k), pieces_second.get(j - split)) else {
            continue;
        };
        let along = |runs: &Option<Vec<Run>>, own: usize, other: usize| {
            runs.as_ref().and_then(|runs| runs.get(own)).is_some_and(|run| run.holds(other))
        };
        if along(&first_on_second, k, j - split) || along(&second_on_first, j - split, k) {
            continue;
        }
        let near_pieces = PiecePair { first: *first_piece, second: *second_piece };
        let begins = starts(&near_pieces, near);
        if begins.is_empty() {
            continue;
        }
        let settled: Vec<Found> = begins
            .into_iter()
            .filter_map(|start| {
                let begin = Params {
                    on_first: first_piece.start.t + (first_piece.end.t - first_piece.start.t) * start.on_first,
                    on_second: second_piece.start.t + (second_piece.end.t - second_piece.start.t) * start.on_second,
                };
                settle(pair, begin)
            })
            .collect();
        // pieces that come near and settle onto no crossing may touch: one search for the nearest place over the piece
        if settled.is_empty() {
            out.extend(touch(pair, &near_pieces));
        }
        out.extend(settled);
    }
    out
}

/// A CURVE LYING WHOLE ON ANOTHER: where on that other each of its laid places stands. Such a pair touches all along
/// and meets at the ends of the curve that lies on the other, as two lines or two arcs of one circle do. Reported
/// behaviour: a drawing holding every outline twice, the second run the other way, gave some 40 touches along each
/// pair, and one step of its 3236 curves had not ended in 80 s.
struct Ride {
    /// The parameters on the other curve, one for each laid place.
    on: Vec<f64>,
    /// Whether the other curve closes on itself.
    other: Closure,
}

impl Ride {
    /// The ride of the curve laid as `laid` on `other`, or `None` where a laid place stands farther than `holds` from
    /// it.
    fn of(laid: &Laid, other: &Curve, holds: f64) -> Option<Ride> {
        // a curve that only starts on the other ends off it: two curves following on, most pairs of a drawing
        let last = laid.places.last()?;
        let _ends_on_it = other.nearest_within(last.point, Length::mm(holds))?;
        let mut on: Vec<f64> = Vec::with_capacity(laid.places.len());
        for place in &laid.places {
            // the next place stands beside the last: the steps from there find it, and the whole curve is asked only
            // where they do not
            let beside = on.last().map(|last| near_from(other, place.point, *last));
            let near = beside
                .filter(|near| near.point.distance(place.point) <= holds)
                .or_else(|| other.nearest_within(place.point, Length::mm(holds)))?;
            on.push(near.t);
        }
        Some(Ride { on, other: if other.is_closed() { Closure::Closed } else { Closure::Open } })
    }

    /// For every laid piece, boxed as `own`, the run of pieces of the other curve it lies along: the piece under it
    /// and, both ways from there, the pieces whose boxes still meet its own. Another stretch of the other curve passing
    /// over the same place is in no such run.
    fn beside(&self, own: &[Box2], other: &Beside<'_>) -> Vec<Run> {
        let count = other.pieces.len();
        own.iter()
            .zip(&self.on)
            .map(|(own_box, on)| {
                let under = other.pieces.partition_point(|piece| piece.end.t < *on).min(count.saturating_sub(1));
                let meets = |at: &usize| other.boxes.get(at % count).is_some_and(|it| it.meets(*own_box));
                // a closed curve runs on through its seam, an open one ends at its last piece
                let most = match self.other {
                    Closure::Closed => Run { count, under, ahead: count, back: count },
                    Closure::Open => Run { count, under, ahead: count.saturating_sub(under + 1), back: under },
                };
                Run {
                    ahead: (1..=most.ahead).map(|k| under + k).take_while(meets).count(),
                    back: (1..=most.back).map(|k| under + count - k).take_while(meets).count(),
                    ..most
                }
            })
            .collect()
    }
}

/// The other curve of a [`Ride`] as it is laid: its pieces and their boxes.
struct Beside<'a> {
    pieces: &'a [LaidPiece],
    boxes: &'a [Box2],
}

/// A run of neighbouring pieces of a layout of `count`: the piece `under`, `ahead` pieces after it and `back` before
/// it, round through the seam of a closed curve.
#[derive(Clone, Copy, Debug)]
struct Run {
    count: usize,
    under: usize,
    ahead: usize,
    back: usize,
}

impl Run {
    /// Whether the piece `at` is one of the run.
    fn holds(&self, at: usize) -> bool {
        (at + self.count - self.under) % self.count <= self.ahead
            || (self.under + self.count - at) % self.count <= self.back
    }
}

/// A piece of each of two layouts.
#[derive(Clone, Copy, Debug)]
struct PiecePair {
    first: LaidPiece,
    second: LaidPiece,
}

/// A parameter on each of two curves (or a share along each of two pieces).
#[derive(Clone, Copy, Debug)]
struct Params {
    on_first: f64,
    on_second: f64,
}

/// Where two laid pieces cross and come near, as shares along each: the crossing first where they cross, then the
/// ends of either within `near` of the other, nearest first. Two curves nearly touching cross twice within a piece of
/// their layouts, and the second crossing is found from an end.
fn starts(pair: &PiecePair, near: f64) -> Vec<Params> {
    let first = pair.first;
    let second = pair.second;
    let along_first = first.end.point - first.start.point;
    let along_second = second.end.point - second.start.point;
    let mut out = Vec::new();
    if let (Some(way_first), Some(way_second)) = (along_first.unit(), along_second.unit())
        && way_first.get().cross(way_second.get()).abs() > tol::PARALLEL.sin()
    {
        let between = second.start.point - first.start.point;
        let den = along_first.cross(along_second);
        let share_first = between.cross(along_second) / den;
        let share_second = between.cross(along_first) / den;
        let slack_first = near / along_first.length();
        let slack_second = near / along_second.length();
        if (-slack_first..=1.0 + slack_first).contains(&share_first)
            && (-slack_second..=1.0 + slack_second).contains(&share_second)
        {
            out.push(Params { on_first: share_first.clamp(0.0, 1.0), on_second: share_second.clamp(0.0, 1.0) });
        }
    }
    let mut closes: Vec<Close> = [
        close_end(first.start.point, &second, EndShare::First { own: 0.0 }),
        close_end(first.end.point, &second, EndShare::First { own: 1.0 }),
        close_end(second.start.point, &first, EndShare::Second { own: 0.0 }),
        close_end(second.end.point, &first, EndShare::Second { own: 1.0 }),
    ]
    .into_iter()
    .filter(|c| c.off <= near)
    .collect();
    closes.sort_by(|x, y| x.off.total_cmp(&y.off));
    out.extend(closes.into_iter().map(|c| c.at));
    out
}

/// Which piece an end belongs to, with its share along that piece.
#[derive(Clone, Copy, Debug)]
enum EndShare {
    /// An end of the first piece.
    First {
        /// Its share along the first piece: 0 at the start, 1 at the end.
        own: f64,
    },
    /// An end of the second piece.
    Second {
        /// Its share along the second piece.
        own: f64,
    },
}

/// An end of one piece near the other: how far it stands from it, and the shares along the two pieces there.
#[derive(Clone, Copy, Debug)]
struct Close {
    off: f64,
    at: Params,
}

/// The end `p` against the piece `other`: its distance to the piece and the shares of the two.
fn close_end(p: Point2, other: &LaidPiece, end: EndShare) -> Close {
    let along = other.end.point - other.start.point;
    let share = crate::Segment2 { from: other.start.point, to: other.end.point }.nearest_share(p);
    let foot = other.start.point + along * share;
    let at = match end {
        EndShare::First { own } => Params { on_first: own, on_second: share },
        EndShare::Second { own } => Params { on_first: share, on_second: own },
    };
    Close { off: foot.distance(p), at }
}

/// The point where the tangent lines of the two curves at their points cross, or the middle of the two points where
/// the tangents run parallel (a touch) or a tangent is undefined.
fn tangent_crossing(pair: &Both<'_, Curve>, at: Params) -> Point2 {
    let first = pair.first;
    let second = pair.second;
    let on_first = first.at(at.on_first);
    let on_second = second.at(at.on_second);
    let middle = on_first.lerp(on_second, 0.5);
    let (Some(way_first), Some(way_second)) = (first.tangent(at.on_first), second.tangent(at.on_second)) else {
        return middle;
    };
    let sine = way_first.get().cross(way_second.get());
    if sine.abs() <= tol::PARALLEL.sin() {
        return middle;
    }
    on_first + way_first.get() * ((on_second - on_first).cross(way_second.get()) / sine)
}

/// The place of `curve` nearest `target` by the steps from its place at `from`: exact for a segment and an arc. Two
/// laid pieces that come near are a start within half a piece of what they meet at, so the whole curve is not asked
/// again. Reported behaviour: two outlines of over a thousand spans each, running side by side, asked it 430 thousand
/// times, and a drawing of them held the window for 9 s a step.
fn near_from(curve: &Curve, target: Point2, from: f64) -> At {
    match curve {
        Curve::Line(_) | Curve::Round(_) => curve.nearest(target),
        Curve::Oval(_) | Curve::Spline(_) => {
            let t = curve.polish(target, from);
            At { t, point: curve.at(t) }
        }
    }
}

/// The start settled onto both curves: the crossing of their tangent lines brought back onto each by its nearest
/// point, while the two points come closer. A crossing when they end within `tol::SAME_POINT`; `None` otherwise.
fn settle(pair: &Both<'_, Curve>, start: Params) -> Option<Found> {
    let first = pair.first;
    let second = pair.second;
    let mut at = start;
    let mut on_first = first.at(at.on_first);
    let mut on_second = second.at(at.on_second);
    let mut gap = on_first.distance(on_second);
    for _ in 0..SETTLE_STEPS {
        if gap <= 0.0 {
            break;
        }
        let target = tangent_crossing(pair, at);
        let near_first = near_from(first, target, at.on_first);
        let near_second = near_from(second, target, at.on_second);
        let next_gap = near_first.point.distance(near_second.point);
        if next_gap >= gap || next_gap.is_nan() {
            break;
        }
        at = Params { on_first: near_first.t, on_second: near_second.t };
        on_first = near_first.point;
        on_second = near_second.point;
        gap = next_gap;
    }
    let meeting = Meeting { on_first: at.on_first, on_second: at.on_second, at: on_first.lerp(on_second, 0.5) };
    (gap <= tol::SAME_POINT.mm).then_some(Found::new(meeting, Apart { gap, touch: pair.touch, merge: pair.merge }))
}

/// A touch of the two curves within two near pieces of their layouts: the place of the first piece nearest the second
/// curve about the second piece, by golden section of that distance over the first piece; a meeting where the two come
/// within the touch distance there. Two pieces whose nearest place lies in a neighbour of either are left to that
/// neighbour ([`touch_is_elsewhere`]).
fn touch(pair: &Both<'_, Curve>, near: &PiecePair) -> Option<Found> {
    let first = pair.first;
    let second = pair.second;
    let window = Span { from: near.first.start.t, to: near.first.end.t };
    let beside = near.second;
    let chord = crate::Segment2 { from: beside.start.point, to: beside.end.point };
    let read = |t: f64| {
        let p = first.at(t);
        let seed = beside.start.t + (beside.end.t - beside.start.t) * chord.nearest_share(p);
        let on = near_from(second, p, seed);
        Tried { t, value: p.distance(on.point), with: Probe { on_second: on.t, off: p - on.point } }
    };
    if touch_is_elsewhere(first, &beside, &Ends { from: read(window.from), to: read(window.to) }) {
        return None;
    }
    let bracket = Bracket { low: window.from.min(window.to), high: window.from.max(window.to) };
    let best = golden_least(bracket, GOLDEN_STEPS, read);
    let at = first.at(best.t) - best.with.off * 0.5;
    let meeting = Meeting { on_first: best.t, on_second: best.with.on_second, at };
    (best.value <= pair.touch).then_some(Found { meeting, gap: best.value, reach: pair.touch })
}

/// The distance from the first curve to the second read at the two ends of a piece of the first.
struct Ends {
    from: Tried<Probe>,
    to: Tried<Probe>,
}

/// Whether the nearest place of a piece of `first` lies in a neighbour: the distance grows from its very start or falls
/// to its very end, or both its ends stand nearest to the other curve past one end of the piece `beside` by more than
/// the piece. An end of a whole curve is asked of every pair by [`super::ends_on`]. Two readings in place of the
/// `GOLDEN_STEPS`: all the pieces of two splines 0.003 mm long meeting at an end are near each other, one such pair
/// took 26 ms, a drawing of 3236 curves 16 s.
fn touch_is_elsewhere(first: &Curve, beside: &LaidPiece, ends: &Ends) -> bool {
    let grows = |end: &Tried<Probe>| end.with.off.dot(first.velocity(end.t));
    if grows(&ends.from) > 0.0 || grows(&ends.to) < 0.0 {
        return true;
    }
    let share = |end: &Tried<Probe>| (end.with.on_second - beside.start.t) / (beside.end.t - beside.start.t);
    let from = share(&ends.from);
    let to = share(&ends.to);
    from.max(to) < -1.0 || from.min(to) > 2.0
}

/// What a reading of the distance from the first curve to the second reads besides it: the parameter of the second
/// curve's nearest point and the way from there to the point of the first.
#[derive(Clone, Copy, Debug)]
struct Probe {
    on_second: f64,
    off: Vec2,
}

/// The crossings of a curve with itself: every two laid pieces that are not neighbours and come near give starts, each
/// settled by Newton's steps on the two parameters with the exact speeds of the curve ([`Curve::velocity`]). [`Curve::nearest`] cannot settle
/// them: the nearest point of the curve to a place is one point, and both parameters would fall onto it. A settled
/// pair whose parameters stand within one laid piece of each other is that trivial answer and is dropped.
pub(super) fn self_crossings(curve: &Curve) -> Vec<Meeting> {
    let laid = Laid::of(curve);
    let near = NEAR_SAGS * laid.sag;
    let pieces = laid.pieces();
    let count = pieces.len();
    let boxes: Vec<Box2> = pieces.iter().map(|piece| piece_box(piece, Length::mm(0.5 * near))).collect();
    let closed = curve.is_closed();
    let range = curve.range();
    let width = range.to - range.from;
    let step = width / qymcad_value::real(count.max(1));
    let touch = tol::touch_for_radius(Length::mm(bend_radius(curve))).mm;
    let mut found = Vec::new();
    for BoxPair { first: k, second: j } in meeting_boxes(&boxes) {
        // neighbouring pieces share a laid point and meet nowhere else; on a closed curve the last and the first are
        // neighbours across the seam
        let apart = j.saturating_sub(k);
        if apart < 2 || (closed && apart + 1 >= count) {
            continue;
        }
        let (Some(first_piece), Some(second_piece)) = (pieces.get(k), pieces.get(j)) else { continue };
        for start in starts(&PiecePair { first: *first_piece, second: *second_piece }, near) {
            let begin = Params {
                on_first: first_piece.start.t + (first_piece.end.t - first_piece.start.t) * start.on_first,
                on_second: second_piece.start.t + (second_piece.end.t - second_piece.start.t) * start.on_second,
            };
            let Some(settled) = settle_on_itself(curve, begin) else { continue };
            let between = (settled.on_second - settled.on_first).abs();
            let between = if closed { between.min(width - between) } else { between };
            if between > step {
                found.push(Found::new(settled, Apart { gap: 0.0, touch, merge: tol::SAME_POINT.mm }));
            }
        }
    }
    distinct(found)
        .into_iter()
        .map(|m| {
            if m.on_first <= m.on_second {
                m
            } else {
                Meeting { on_first: m.on_second, on_second: m.on_first, at: m.at }
            }
        })
        .collect()
}

/// Newton's steps on two parameters of one curve until its points there are one, within `tol::SAME_POINT`; `None`
/// where they do not settle or the two run along one tangent.
fn settle_on_itself(curve: &Curve, start: Params) -> Option<Meeting> {
    let mut at = start;
    for _ in 0..SETTLE_STEPS {
        let here = curve.at(at.on_first);
        let there = curve.at(at.on_second);
        let off = here - there;
        if off.length() <= tol::SAME_POINT.mm {
            return Some(Meeting { on_first: at.on_first, on_second: at.on_second, at: here.lerp(there, 0.5) });
        }
        let speed_first = curve.velocity(at.on_first);
        let speed_second = curve.velocity(at.on_second);
        // [speed_first, -speed_second] (d_first, d_second) = -off
        let den = -speed_first.cross(speed_second);
        if den.abs() <= tol::PARALLEL.sin() * speed_first.length() * speed_second.length() {
            return None;
        }
        let d_first = off.cross(speed_second) / den;
        let d_second = off.cross(speed_first) / den;
        at = Params { on_first: curve.held(at.on_first + d_first), on_second: curve.held(at.on_second + d_second) };
    }
    None
}
