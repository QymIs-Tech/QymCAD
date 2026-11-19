//! The meetings of any other pair, laid out as points and settled from their starts, the touches found by golden
//! sections, and the crossings of a curve with itself.

use qymcad_math::{Box2, Length, Point2, Span2, Vec2, tol};

use super::{Apart, Both, Found, Meeting, bend_radius, distinct};
use crate::arrange::{BoxPair, meeting_boxes};
use crate::contour::default_sag;
use crate::{Curve, Span};

/// The most settling steps a start is given. A step about doubles the correct digits of a crossing (it is Newton's
/// step on the two parameters), so a start that has not settled in forty is no crossing; the loop ends sooner as soon
/// as a step brings the two points no closer.
const SETTLE_STEPS: usize = 40;

/// The steps of the golden-section search for a touch: each keeps 0.618 of the window, so eighty narrow a piece of
/// any length below the rounding of its parameter.
const GOLDEN_STEPS: usize = 80;

/// The share of the window the golden section keeps at each step, `(sqrt 5 - 1) / 2`.
const GOLDEN_SHARE: f64 = 0.618_033_988_749_894_9;

/// How many laid pieces a curve is sampled into per piece of its own polyline: the polyline places its points by the
/// curvature, the search places them evenly in the parameter, so twice as many keep the pieces within the sag where
/// the speed of a spline varies.
const LAID_DENSITY: usize = 2;

/// The most pieces a curve is sampled into for the search, so the work stays bounded for any curve within
/// `tol::MAX_COORD`: a circle ten kilometres round laid in 65536 pieces stands within 0.002 mm of its chords.
const LAID_MOST: usize = 1 << 16;

/// How many sags two laid pieces may stand apart and still give a start: two curves nearly touching come within a
/// sag of each other between the points they are laid at, so four leave room for both layouts' sag and the pass.
const NEAR_SAGS: f64 = 4.0;

/// A point a curve is laid at, with its parameter.
#[derive(Clone, Copy, Debug)]
struct Place {
    t: f64,
    point: Point2,
}

/// A curve laid as points evenly in its parameter, for the search.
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
        let pieces = curve.polyline(sag).len().saturating_sub(1).max(1).saturating_mul(LAID_DENSITY).min(LAID_MOST);
        let range = curve.range();
        let count = qymcad_value::real(pieces);
        let places = (0..=pieces)
            .map(|k| {
                let share = qymcad_value::real(k) / count;
                let t = range.from + (range.to - range.from) * share;
                Place { t, point: curve.at(t) }
            })
            .collect();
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
fn piece_box(piece: &LaidPiece, margin: f64) -> Box2 {
    let grow = Vec2 { x: margin, y: margin };
    match Box2::of_points([piece.start.point, piece.end.point]) {
        Box2::Spanned(span) => Box2::Spanned(Span2 { min: span.min - grow, max: span.max + grow }),
        Box2::Empty => Box2::Empty,
    }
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
        pieces_first.iter().chain(&pieces_second).map(|piece| piece_box(piece, 0.5 * near)).collect();
    let split = pieces_first.len();
    let mut out = Vec::new();
    for BoxPair { first: k, second: j } in meeting_boxes(&boxes) {
        if k >= split || j < split {
            continue;
        }
        let (Some(first_piece), Some(second_piece)) = (pieces_first.get(k), pieces_second.get(j - split)) else {
            continue;
        };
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
            out.extend(touch(pair, Span { from: first_piece.start.t, to: first_piece.end.t }));
        }
        out.extend(settled);
    }
    out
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
        let near_first = first.nearest(target);
        let near_second = second.nearest(target);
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

/// A touch of the two curves within `window` of the first: the place of the first nearest the second, by golden
/// section of the distance from the first to the second over the window; a meeting where the two come within the
/// touch distance there.
fn touch(pair: &Both<'_, Curve>, window: Span) -> Option<Found> {
    let first = pair.first;
    let second = pair.second;
    let best = golden_least(window, GOLDEN_STEPS, |t| {
        let p = first.at(t);
        let on = second.nearest(p);
        Reading { t, value: p.distance(on.point), with: Probe { on_second: on.t, at: p.lerp(on.point, 0.5) } }
    });
    let meeting = Meeting { on_first: best.t, on_second: best.with.on_second, at: best.with.at };
    (best.value <= pair.touch).then_some(Found { meeting, gap: best.value, reach: pair.touch })
}

/// What a reading of the distance from the first curve to the second reads besides it: the parameter of the second
/// curve's nearest point and the middle of the two points.
#[derive(Clone, Copy, Debug)]
struct Probe {
    on_second: f64,
    at: Point2,
}

/// One reading of a function minimised by golden sections: the parameter, the value there and what else was read
/// with it.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Reading<P> {
    /// The parameter.
    pub(crate) t: f64,
    /// The value of the function there.
    pub(crate) value: f64,
    /// What else was read there.
    pub(crate) with: P,
}

/// THE LEAST OF A FUNCTION OVER `window` by `steps` golden sections, each keeping 0.618 of the window and reading the
/// function once: the better of the last two readings (the left one on a tie).
pub(crate) fn golden_least<P: Copy>(window: Span, steps: usize, read: impl Fn(f64) -> Reading<P>) -> Reading<P> {
    let mut low = window.from.min(window.to);
    let mut high = window.from.max(window.to);
    let mut left = read(high - GOLDEN_SHARE * (high - low));
    let mut right = read(low + GOLDEN_SHARE * (high - low));
    for _ in 0..steps {
        if left.value <= right.value {
            high = right.t;
            right = left;
            left = read(high - GOLDEN_SHARE * (high - low));
        } else {
            low = left.t;
            left = right;
            right = read(low + GOLDEN_SHARE * (high - low));
        }
    }
    if left.value <= right.value { left } else { right }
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
    let boxes: Vec<Box2> = pieces.iter().map(|piece| piece_box(piece, 0.5 * near)).collect();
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
