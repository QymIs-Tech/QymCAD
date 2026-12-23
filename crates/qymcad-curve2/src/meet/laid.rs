//! The meetings of any other pair, laid out as points and settled from their starts, the touches found by golden
//! sections, and the crossings of a curve with itself.

use qymcad_math::work::{WorkKind, did};
use qymcad_math::{Box2, Bracket, Length, Point2, Tried, Vec2, golden_least, tol};

use super::{Apart, Both, Found, Meeting, Part, STITCH, bend_radius, distinct};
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

/// How many times a piece that turns aside or back is halved: the way run about a turn goes by the square of the
/// share, so after eight the piece with the turn runs less than 2e-5 of the piece's length.
const TURN_DEPTH: u32 = 8;

/// The least cosine between a leg of the poles of a laid piece and its chord: 60 deg. A piece within its sag bends by a
/// few degrees; one that nearly stops and goes aside is a turn, and Newton's steps cross it no better than one back.
const TURN_COSINE: f64 = 0.5;

/// How many sags an end of a laid piece may stand from a piece of the other curve, once the two come near by their bows
/// ([`LaidPiece::reach`]), and still give a start: two curves nearly touching come within a sag of each other between
/// the points they are laid at, so four leave room for both layouts' sag and the pass.
const NEAR_SAGS: f64 = 4.0;

/// A point a curve is laid at, with its parameter.
#[derive(Clone, Copy, Debug)]
struct Place {
    t: f64,
    point: Point2,
}

/// A curve laid as points, for the search.
#[derive(Debug)]
pub(super) struct Laid {
    places: Vec<Place>,
    pieces: Vec<LaidPiece>,
    sag: f64,
}

/// A straight piece of a layout: its two places and how far the curve bends off it.
#[derive(Clone, Copy, Debug)]
struct LaidPiece {
    start: Place,
    end: Place,
    /// How far the curve may leave the piece, mm.
    bow: f64,
}

/// How many times its distance off the chord half way a piece of an arc or of an ellipse is taken to leave the chord by:
/// it bends one way and is farthest off near the middle.
const BOW_CLEAR: f64 = 2.0;

impl LaidPiece {
    /// The piece of `curve` between two places next to each other; `None` for any other run.
    fn of(curve: &Curve, run: &[Place]) -> Option<LaidPiece> {
        let [start, end] = run else { return None };
        let chord = crate::Segment2 { from: start.point, to: end.point };
        let off = |p: Point2| p.distance(chord.from.lerp(chord.to, chord.nearest_share(p)));
        let bow = match curve {
            Curve::Line(_) => 0.0,
            Curve::Round(_) | Curve::Oval(_) => BOW_CLEAR * off(curve.at(f64::midpoint(start.t, end.t))),
            // by the poles and not by places of it: a spline turning back runs past the end of its chord, and places
            // read between the ends may all stand on the chord
            Curve::Spline(spline) => {
                let held = spline.held_by(Span { from: start.t, to: end.t });
                off(held.start_pull).max(off(held.end_pull))
            }
        };
        Some(LaidPiece { start: *start, end: *end, bow })
    }

    /// How far past the piece a meeting of the curve on it is looked for: as far as the curve may leave it and `off`
    /// more. By their own bows two strokes of a drawing running side by side a few sags apart stand clear of each other,
    /// where a reach of sags has them searched for a meeting along their whole length, 40 steps a piece.
    fn reach(&self, off: Length) -> Length {
        Length::mm(self.bow + off.mm)
    }
}

impl Laid {
    /// The curve laid with `LAID_DENSITY` pieces per piece of its polyline at the sag of its size.
    pub(super) fn of(curve: &Curve) -> Laid {
        did(WorkKind::CurveLaid, 1);
        let sag = default_sag(curve);
        let own = curve.places(sag);
        let first = own.first().copied().unwrap_or(curve.range().from);
        let within = own.windows(2).flat_map(|run| {
            let run = Span { from: run[0], to: run[1] };
            (1..=LAID_DENSITY).map(move |k| run.from + (run.to - run.from) * f64::from(k) / f64::from(LAID_DENSITY))
        });
        let mut places = vec![Place { t: first, point: curve.at(first) }];
        for t in within {
            lay_to(curve, Place { t, point: curve.at(t) }, TURN_DEPTH, &mut places);
        }
        let pieces = places.windows(2).filter_map(|run| LaidPiece::of(curve, run)).collect();
        Laid { places, pieces, sag: sag.mm }
    }

    /// The box of the pieces reaching into `window`, each grown by how far the curve may leave it.
    pub(super) fn box_about(&self, window: Box2) -> Box2 {
        let margin = Length::mm(NEAR_SAGS * self.sag + STITCH);
        let boxes = self.pieces.iter().map(|piece| piece_box(piece, piece.reach(margin)));
        boxes.filter(|piece| piece.meets(window)).fold(Box2::Empty, Box2::union)
    }
}

/// The curve laid on from its last place to `end`: a piece of a spline that turns aside or back is halved, `depth`
/// times at the most, so the place it turns at lies in a piece short enough to hold no crossing apart from the turn. A
/// crossing beside the turn, in one piece with it, settles from a start before the turn onto the turn and is lost.
fn lay_to(curve: &Curve, end: Place, depth: u32, places: &mut Vec<Place>) {
    if let Some(start) = places.last().copied()
        && depth > 0
        && turns(curve, Span { from: start.t, to: end.t })
    {
        let t = f64::midpoint(start.t, end.t);
        lay_to(curve, Place { t, point: curve.at(t) }, depth - 1, places);
        lay_to(curve, end, depth - 1, places);
    } else {
        places.push(end);
    }
}

/// Whether the curve may run aside of the chord of its piece over `run` or against it: one of the three legs of its
/// poles does, by more than [`TURN_COSINE`] allows. A piece running forward, back and forward again has the outer two
/// along the chord. A spline alone may.
fn turns(curve: &Curve, run: Span) -> bool {
    let Curve::Spline(spline) = curve else { return false };
    let held = spline.held_by(run);
    let chord = held.end - held.start;
    [held.start_pull - held.start, held.end_pull - held.start_pull, held.end - held.end_pull]
        .into_iter()
        .any(|leg| leg.dot(chord) < TURN_COSINE * leg.length() * chord.length())
}

/// The box of a laid piece grown by `margin` on every side.
fn piece_box(piece: &LaidPiece, margin: Length) -> Box2 {
    Box2::of_points([piece.start.point, piece.end.point]).grown(margin)
}

/// The meetings of any two curves by their layouts: the pieces of the two that come near by how far each curve may leave
/// its own (found by a sweep of their boxes, not every pair), the starts they give settled onto both curves. Of the
/// pieces, those of the `part` asked alone are tried.
pub(super) fn laid_meetings(pair: &Both<'_, Curve>, laid: &Both<'_, Laid>, part: Part) -> Vec<Found> {
    let first = pair.first;
    let second = pair.second;
    let Both { first: laid_first, second: laid_second, .. } = *laid;
    let near = NEAR_SAGS * laid_first.sag.max(laid_second.sag);
    let pieces_first = &laid_first.pieces;
    let pieces_second = &laid_second.pieces;
    let off = Length::mm(pair.touch.max(pair.holds));
    let reach = |piece: &LaidPiece| piece.reach(off);
    let boxes: Vec<Box2> =
        pieces_first.iter().chain(pieces_second).map(|piece| piece_box(piece, reach(piece))).collect();
    let split = pieces_first.len();
    let (boxes_first, boxes_second) = boxes.split_at(split);
    let first_on_second = Ride::of(laid_first, second, pair.holds)
        .map(|ride| ride.beside(boxes_first, &Beside { pieces: pieces_second, boxes: boxes_second }));
    let second_on_first = Ride::of(laid_second, first, pair.holds)
        .map(|ride| ride.beside(boxes_second, &Beside { pieces: pieces_first, boxes: boxes_first }));
    let tried = match part {
        Part::Whole => meeting_boxes(&boxes),
        Part::About(window) => {
            let about = |own: &Box2| if own.meets(window) { *own } else { Box2::Empty };
            meeting_boxes(&boxes.iter().map(about).collect::<Vec<_>>())
        }
    };
    let mut out = Vec::new();
    for BoxPair { first: k, second: j } in tried {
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
        out.extend(met_over(
            pair,
            &near_pieces,
            Reaches { bows: reach(first_piece).mm + reach(second_piece).mm, sags: near },
        ));
    }
    out
}

/// The meetings two pieces that come near give: their starts within `reaches` settled onto both curves; pieces that
/// settle onto no crossing may touch, and are searched once for the nearest place over the first.
fn met_over(pair: &Both<'_, Curve>, pieces: &PiecePair, reaches: Reaches) -> Vec<Found> {
    let begins = begins(pieces, reaches);
    if begins.is_empty() {
        return Vec::new();
    }
    let settled: Vec<Found> = begins.into_iter().filter_map(|start| settle(pair, pieces.at(start))).collect();
    if settled.is_empty() { touch(pair, pieces).into_iter().collect() } else { settled }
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

impl PiecePair {
    /// The parameters on the two curves at the shares `along` the two pieces.
    fn at(&self, along: Params) -> Params {
        let on = |piece: &LaidPiece, share: f64| piece.start.t + (piece.end.t - piece.start.t) * share;
        Params { on_first: on(&self.first, along.on_first), on_second: on(&self.second, along.on_second) }
    }
}

/// A parameter on each of two curves (or a share along each of two pieces).
#[derive(Clone, Copy, Debug)]
struct Params {
    on_first: f64,
    on_second: f64,
}

/// How near two laid pieces come for a meeting to be sought, mm.
#[derive(Clone, Copy)]
struct Reaches {
    /// The most two pieces stand apart whose curves meet: how far each curve may leave its own, together.
    bows: f64,
    /// How far an end of either still gives a start once they come so near.
    sags: f64,
}

/// The starts two pieces give: none where they stand farther apart than their curves leave them, and every end near
/// the other where they do not. Two crossings of one piece may both lie at one end of it, and the end that leads to the
/// second then stands farther off than the bows.
fn begins(pair: &PiecePair, reaches: Reaches) -> Vec<Params> {
    if starts(pair, reaches.bows).is_empty() { Vec::new() } else { starts(pair, reaches.sags.max(reaches.bows)) }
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
    did(WorkKind::StartSettled, 1);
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

/// The crossings of a curve, laid as `laid`, with itself: every two laid pieces that are not neighbours and come near
/// give starts, each settled by Newton's steps on the two parameters with the exact speeds of the curve
/// ([`Curve::velocity`]). [`Curve::nearest`] cannot settle them: the nearest point of the curve to a place is one point,
/// and both parameters would fall onto it. A settled pair whose parameters stand within the mean laid piece of each
/// other is that trivial answer and is dropped.
pub(super) fn self_crossings(curve: &Curve, laid: &Laid) -> Vec<Meeting> {
    let near = NEAR_SAGS * laid.sag;
    let pieces = &laid.pieces;
    let count = pieces.len();
    let reach = |piece: &LaidPiece| piece.reach(tol::SAME_POINT);
    let boxes: Vec<Box2> = pieces.iter().map(|piece| piece_box(piece, reach(piece))).collect();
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
        let reaches = Reaches { bows: reach(first_piece).mm + reach(second_piece).mm, sags: near };
        let pieces = PiecePair { first: *first_piece, second: *second_piece };
        for start in begins(&pieces, reaches) {
            let Some(settled) = settle_on_itself(curve, pieces.at(start)) else { continue };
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
