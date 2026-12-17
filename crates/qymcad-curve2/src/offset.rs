//! The offset of a curve and of a chain of curves: THE offset of the program. Sketch offset, fillet centres, cutter
//! compensation and preview all ask [`Curve::offset`] or [`Contour::offset`].
//!
//! A line and an arc offset exactly (one curve of the same kind). An ellipse and a spline, whose true offsets are
//! neither, are laid densely, their self-loops cut away where the offset crosses itself, and each remaining run is
//! fitted by a B-spline within `tol::OFFSET` ([`BSpline::approximate`]). Nothing here is remembered between calls:
//! a caller that asks the same offset every frame keeps the answer itself.
//!
//! Reported behaviour: a sketch offset of a circle inward past its radius came out on the outside, as if the other
//! side had been asked. An inward offset past the radius is [`OffsetRefusal::PastRadius`], never a copy elsewhere.

use qymcad_math::{Length, Point2, Vec2, tol};
use qymcad_phrase::{Arg, Phrase, Said, Tone, key};

use crate::{Approximation, Arc2, BSpline, Closure, Curve, EllipseArc2, Ends2, MeetReach, Segment2, Span, Sweep};

mod chain;
mod region;
pub(crate) use chain::Ray;

pub use region::{LoopsRefusal, regions_by_depth};

/// How far and to which side to lay a curve.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Offset {
    /// The distance. A negative distance lays the curve to the other side.
    pub distance: Length,
    /// The side, looking along the curve's running direction.
    pub side: OffsetSide,
}

/// A side of a curve, looking along its running direction. A whole circle or ellipse runs counter-clockwise, so its
/// left is its inside.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OffsetSide {
    /// To the left.
    Left,
    /// To the right.
    Right,
}

impl OffsetSide {
    /// The other side.
    #[must_use]
    pub fn other(self) -> OffsetSide {
        match self {
            OffsetSide::Left => OffsetSide::Right,
            OffsetSide::Right => OffsetSide::Left,
        }
    }
}

/// What the offset of a chain lays where two of its lines meet at a convex corner.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LineJoints {
    /// The offsets of the two lines run on to meet: the copy of a polyline is a polyline.
    Sharp,
    /// An arc about the corner, as at a joint of any other two curves.
    Rounded,
}

/// Why an offset was not laid.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum OffsetRefusal {
    /// An arc, a circle or a whole ellipse offset towards its centre by its radius (for an ellipse, its semi-minor axis)
    /// or more: nothing of it is left on that side.
    PastRadius {
        /// The radius the distance reached.
        radius: Length,
    },
    /// Nothing is left of the offset: a line of no length, or a closed curve whose inside the distance overruns.
    CollapsesToNothing,
    /// The curve or the distance is not a finite number.
    NotFinite,
}

impl Said for OffsetRefusal {
    fn phrase(&self) -> Phrase {
        match self {
            OffsetRefusal::PastRadius { radius } => {
                Phrase::new(key!("offset-past-radius")).with("radius", Arg::length(radius.mm))
            }
            OffsetRefusal::CollapsesToNothing => Phrase::new(key!("offset-collapses-to-nothing")),
            OffsetRefusal::NotFinite => Phrase::new(key!("offset-not-finite")),
        }
    }

    fn tone(&self) -> Tone {
        match self {
            OffsetRefusal::PastRadius { .. } | OffsetRefusal::CollapsesToNothing | OffsetRefusal::NotFinite => {
                Tone::Refusal
            }
        }
    }
}

impl Offset {
    /// The distance signed: positive to the left.
    fn signed(self) -> f64 {
        match self.side {
            OffsetSide::Left => self.distance.mm,
            OffsetSide::Right => -self.distance.mm,
        }
    }
}

/// How many even places an ellipse or a spline is laid at before its sharp turns are laid finer. 2000 places keep a
/// loop of the offset as small as a 3 mm offset of a 39-node spline in sight of the loop cutting.
const SAMPLES: u32 = 2000;

/// How sharply the laid offset turns between two pieces before the samples around it are laid finer: 20 deg.
const SHARP_TURN: f64 = core::f64::consts::PI / 9.0;

/// How many pieces a stretch between two samples is cut into where the laid offset turns sharply. A loop of the true
/// offset at a bend as tight as the distance may be smaller than the sample spacing: the outward offset 3 of a closed
/// spline of 39 nodes ran 0.165 mm into the curve at such a bend before the samples there were laid 16 times finer.
const FINER: u32 = 16;

/// How many places within one sample step either side are looked at for the place of the true offset nearest an end
/// of a run.
const END_LOOKS: u32 = 200;

/// A crossing of two pieces of the laid offset counts only strictly inside both: within this share of a piece of
/// its end, two pieces meet at their shared sample, not across a loop.
const CHORD_INTERIOR: f64 = 1e-12;

/// The half-width of the chord that stands for the tangent where it is missing (a cusp), as a share of the
/// parameter: 1e-6 of a curve under 10 m is under 0.01 mm, well inside `tol::OFFSET`.
const CUSP_STEP: f64 = 1e-6;

/// How many times the stretch between two samples is halved for the place a free end is cut at: 1/2000 of a curve of
/// 10 m halved 30 times is 5e-9 mm.
const HALVES: u32 = 30;

/// How many places an ellipse's bends are begun at for the fit: every eighth of a turn.
const OVAL_BENDS: u32 = 8;

impl Curve {
    /// The curve laid `by.distance` to `by.side` of itself, looking along it: a line and an arc exactly (one curve of
    /// the same kind, an arc about the same centre); an ellipse and a spline as B-splines within `tol::OFFSET` of the
    /// true offset. Where the curve bends tighter than the distance the true offset folds into a loop; the loop is cut
    /// away where the offset crosses itself and the answer is the pieces either side of that corner. Near a free end
    /// the part standing nearer the curve than the distance is cut away too. A distance of zero gives the curve
    /// itself.
    ///
    /// # Errors
    ///
    /// [`OffsetRefusal::PastRadius`] for an arc, circle or ellipse offset towards its centre by its radius or more,
    /// [`OffsetRefusal::CollapsesToNothing`] where nothing is left, [`OffsetRefusal::NotFinite`] for a curve or a
    /// distance that is not finite.
    pub fn offset(&self, by: Offset) -> Result<Vec<Curve>, OffsetRefusal> {
        let signed = by.signed();
        if !signed.is_finite() {
            return Err(OffsetRefusal::NotFinite);
        }
        if !self.is_finite() {
            // a line between two finite ends that stand together has no length to lay a copy along: nothing is left
            // of it, which is what it is told; any other curve that is not finite holds a number that is not
            return Err(match self {
                Curve::Line(line) if line.from.is_finite() && line.to.is_finite() => OffsetRefusal::CollapsesToNothing,
                Curve::Line(_) | Curve::Round(_) | Curve::Oval(_) | Curve::Spline(_) => OffsetRefusal::NotFinite,
            });
        }
        if signed.abs() <= tol::SAME_POINT.mm {
            return Ok(vec![self.clone()]);
        }
        match self {
            Curve::Line(line) => {
                let run = line.to - line.from;
                let length = run.length();
                if run.unit().is_none() {
                    return Err(OffsetRefusal::CollapsesToNothing);
                }
                // the way divided by the length, not multiplied by its inverse: two lines on one straight offset alike
                // to the last bit, and the crossing of their offsets - nearly parallel, 2e4 mm long - stays where a
                // sketch found it (the centres of a circle touching two such lines stood 58 mm apart otherwise)
                let shift = Vec2 { x: -(run.y / length) * signed, y: (run.x / length) * signed };
                Ok(vec![Curve::Line(Segment2 { from: line.from + shift, to: line.to + shift })])
            }
            Curve::Round(arc) => {
                // The left of a counter-clockwise way round is its centre.
                let counter_clockwise = match arc.sweep {
                    Sweep::Whole => true,
                    Sweep::Part(sweep) => sweep.to_radians() >= 0.0,
                };
                let radius = if counter_clockwise { arc.radius - signed } else { arc.radius + signed };
                if radius <= tol::SAME_POINT.mm {
                    return Err(OffsetRefusal::PastRadius { radius: Length::mm(arc.radius) });
                }
                Ok(vec![Curve::Round(Arc2 { radius, ..*arc })])
            }
            // a whole ellipse offset inwards by its semi-minor axis or more has nothing left; of an arc of one the
            // pieces about the ends of its major axis are left, and a sketch lays them: an arc of 16 x 4.8 held
            // offset by 5 was refused and the copy stood 2 mm off where it was held
            Curve::Oval(oval) => {
                if oval.sweep == Sweep::Whole {
                    past_minor(oval, signed)?;
                }
                laid_offset(self, signed)
            }
            Curve::Spline(_) => laid_offset(self, signed),
        }
    }
}

/// The refusal of a whole ellipse offset towards its centre by its semi-minor axis or more.
fn past_minor(oval: &EllipseArc2, signed: f64) -> Result<(), OffsetRefusal> {
    let turn = oval.major.cross(oval.minor).signum()
        * match oval.sweep {
            Sweep::Whole => 1.0,
            Sweep::Part(sweep) => sweep.to_radians().signum(),
        };
    let inward = turn * signed > 0.0;
    let minor = oval.major.length().min(oval.minor.length());
    if inward && signed.abs() >= minor - tol::SAME_POINT.mm {
        return Err(OffsetRefusal::PastRadius { radius: Length::mm(minor) });
    }
    Ok(())
}

/// A sample of the true offset: the share of the curve's parameter it stands at and the point. On a closed curve
/// the share runs on past 1 where the samples are read from a place other than the seam.
#[derive(Clone, Copy, Debug)]
struct Sample {
    share: f64,
    at: Point2,
}

/// The curve an offset is laid from and the signed distance.
struct Source<'a> {
    curve: &'a Curve,
    range: Span,
    closure: Closure,
    distance: f64,
}

impl Source<'_> {
    /// The curve's parameter at share `u`, wrapped round a closed curve.
    fn param(&self, u: f64) -> f64 {
        let u = match self.closure {
            Closure::Closed => u.rem_euclid(1.0),
            Closure::Open => u.clamp(0.0, 1.0),
        };
        self.range.from + u * (self.range.to - self.range.from)
    }

    /// The point of the true offset at share `u`. Where the tangent is missing (a cusp) the chord across it stands
    /// for it; where that is missing too, the point of the curve itself.
    fn true_at(&self, u: f64) -> Point2 {
        let t = self.param(u);
        let across = || (self.curve.at(self.param(u + CUSP_STEP)) - self.curve.at(self.param(u - CUSP_STEP))).unit();
        let normal = self.curve.tangent(t).or_else(across).map_or(Vec2::ZERO, |n| n.left().get());
        self.curve.at(t) + normal * self.distance
    }

    /// How far a point stands off the true offset laid from about share `u`: off the distance from the stretch of the
    /// curve there, its foot found from the curve's place at `u`. The nearest place of the whole curve is not asked:
    /// where another stretch of an open curve passes nearer than the distance, every point of the run there stood off
    /// by that much, the fit never held and was cut up to 512 poles for a spline of seven nodes. The foot is where the
    /// distance stops changing ([`Curve::foot`]), not the nearest place about `u`: past the centre of a bend tighter
    /// than the distance the nearest place slid to another stretch, and the run after a cut loop that begins there, of
    /// the offset 4.3 of an open spline turning on a bend of 0.011 mm, was cut up to 367 poles.
    fn miss(&self, q: Point2, u: f64) -> f64 {
        let foot = self.curve.foot(q, self.param(u));
        (self.curve.at(foot).distance(q) - self.distance.abs()).abs()
    }
}

/// The offset of an ellipse or a spline: laid densely, loops cut away, each run fitted.
fn laid_offset(curve: &Curve, signed: f64) -> Result<Vec<Curve>, OffsetRefusal> {
    let closure = if curve.is_closed() { Closure::Closed } else { Closure::Open };
    let source = Source { curve, range: curve.range(), closure, distance: signed };
    let distance = signed.abs();
    let mut dense = dense_samples(&source);
    if closure == Closure::Open {
        dense = trimmed(&source, dense);
        if dense.len() < 2 {
            return Err(OffsetRefusal::CollapsesToNothing);
        }
    }
    let laid_out = dense.len();
    let runs = cut_loops(dense, closure, Turned::No);
    // One run that lost no more than a couple of samples is the whole: a crossing found by the pieces next to the
    // seam of a loop, at a bend as tight as the distance, cut nothing away.
    let whole = matches!(runs.as_slice(), [only] if only.len() + 3 >= laid_out);
    let bends = bends_of(curve, &source.range);
    let fitted: Vec<Curve> = runs
        .iter()
        .filter_map(|run| {
            let span = if whole && closure == Closure::Closed {
                Span { from: 0.0, to: 1.0 }
            } else {
                run_span(&source, run)?
            };
            let run_closure = if whole { closure } else { Closure::Open };
            fit_run(&source, &FitRun { span, closure: run_closure, run, bends: &bends })
        })
        // A piece standing nearer the curve than the distance lies where the offset collapsed: a closed curve whose
        // inside the distance overruns leaves loops cut from nothing. An open curve has no inside to overrun, and the
        // middle of a piece of it may pass where it stops dead and runs back along itself: the offset of a spline
        // from (20, 0) to (10, 10) and back passes its turn 0.45 mm off it, and was taken for one that collapsed.
        .filter(|piece| {
            if closure == Closure::Open {
                return true;
            }
            let range = piece.range();
            let middle = piece.at(f64::midpoint(range.from, range.to));
            curve.nearest(middle).point.distance(middle) >= distance - tol::OFFSET.mm
        })
        .collect();
    if fitted.is_empty() { Err(OffsetRefusal::CollapsesToNothing) } else { Ok(fitted) }
}

/// The samples `dense` of the offset of an open curve, cut where its free ends turn back. Near a free end bending
/// tighter than the distance the offset turns back towards the curve without crossing itself: on an S offset by 3 it
/// began 2.981 mm from the curve. What stands nearer than the distance is cut, at the place between the last sample cut
/// and the first kept where the distance is reached: cut at a sample, the offset of a spline in the corner of a block
/// stopped 0.002 mm short of the arc about the end of its side.
fn trimmed(source: &Source<'_>, mut dense: Vec<Sample>) -> Vec<Sample> {
    let least = source.distance.abs() - tol::SAME_POINT.mm;
    let near = |sample: &Sample| source.curve.nearest(sample.at).point.distance(sample.at) < least;
    let head = dense.iter().take_while(|s| near(s)).count();
    let tail = dense.iter().skip(head).rev().take_while(|s| near(s)).count();
    let kept = dense.len() - tail;
    let begins = head
        .checked_sub(1)
        .and_then(|cut| reached(source, FreeEnd { cut: *dense.get(cut)?, kept: *dense.get(head)? }, &near));
    let stops = dense
        .get(kept)
        .and_then(|cut| reached(source, FreeEnd { cut: *cut, kept: *dense.get(kept.checked_sub(1)?)? }, &near));
    dense.truncate(kept);
    dense.extend(stops);
    dense.splice(..head, begins);
    dense
}

/// The stretch of the offset between a sample cut away by a free end and the kept one next to it.
#[derive(Clone, Copy)]
struct FreeEnd {
    cut: Sample,
    kept: Sample,
}

/// The place of `end` where the offset reaches its distance, by halves; `near` tells a place nearer than it. `None`
/// where that place is the kept sample itself.
fn reached(source: &Source<'_>, end: FreeEnd, near: &dyn Fn(&Sample) -> bool) -> Option<Sample> {
    let FreeEnd { mut cut, mut kept } = end;
    let whole = kept.at;
    for _ in 0..HALVES {
        let share = f64::midpoint(cut.share, kept.share);
        let middle = Sample { share, at: source.true_at(share) };
        if near(&middle) {
            cut = middle;
        } else {
            kept = middle;
        }
    }
    (kept.at.distance(whole) > tol::SAME_POINT.mm).then_some(kept)
}

/// The true offset sampled evenly in the parameter, laid finer between samples where it turns sharply.
fn dense_samples(source: &Source<'_>) -> Vec<Sample> {
    let closed = source.closure == Closure::Closed;
    let last = if closed { SAMPLES - 1 } else { SAMPLES };
    let even: Vec<f64> = (0..=last).map(|step| f64::from(step) / f64::from(SAMPLES)).collect();
    let points: Vec<Point2> = even.iter().map(|share| source.true_at(*share)).collect();
    let count = points.len();
    let sharp = |k: usize| {
        if !closed && (k == 0 || k + 1 >= count) {
            return false;
        }
        let at = |index: usize| points.get(index % count).copied().unwrap_or(Point2::ORIGIN);
        let (into, out_of) = (at(k) - at(k + count - 1), at(k + 1) - at(k));
        let scale = into.length() * out_of.length();
        scale > tol::DIRECTION && into.dot(out_of) < SHARP_TURN.cos() * scale
    };
    let mut places: Vec<f64> = Vec::with_capacity(count);
    for (k, share) in even.iter().enumerate() {
        places.push(*share);
        let next = match even.get(k + 1) {
            Some(after) => *after,
            None if closed => 1.0,
            None => continue,
        };
        if sharp(k) || sharp((k + 1) % count) {
            places.extend((1..FINER).map(|step| share + (next - share) * f64::from(step) / f64::from(FINER)));
        }
    }
    places.into_iter().map(|share| Sample { share, at: source.true_at(share) }).collect()
}

/// Whether the samples have been read again from another place already.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Turned {
    No,
    Yes,
}

/// A crossing of the laid offset with itself: the earlier piece, the later one, and the crossing as a sample of each:
/// one point, two shares of the parameter. The run before the crossing ends at the share along the earlier piece,
/// the run after it starts at the share along the later one. Reported behaviour: the run after a cut loop started at
/// the share of the earlier piece, its span was found from there (the true offset stands on the crossing at both
/// shares), and the fit ran round the loop again: 850 poles for a spline of four nodes, and points 1.85 mm nearer
/// the curve than the distance.
#[derive(Clone, Copy)]
struct Cut {
    first: usize,
    last: usize,
    at: Sample,
    after: Sample,
}

/// The runs of the samples left when the loops are cut away: where a piece crosses a later one the samples between
/// go and the crossing becomes a corner, ending one run and starting the next; a loop inside a loop goes with the
/// outer one. A closed layout that crosses itself is opened at its first corner.
fn cut_loops(mut samples: Vec<Sample>, closure: Closure, turned: Turned) -> Vec<Vec<Sample>> {
    let closed = closure == Closure::Closed;
    if closed && let Some(first) = samples.first().copied() {
        samples.push(Sample { share: first.share + 1.0, at: first.at });
    }
    let count = samples.len();
    let mut cuts = crossings(&samples, closure);
    // A loop is the shorter way round between its crossing: a crossing reaching past half the way is a loop standing
    // across the seam, and the layout is read again from a sample outside every loop. Read from the seam, the loop at
    // the tip of a closed spline offset 0.3 inwards was the whole of it but 35 samples.
    let pieces = count.saturating_sub(1);
    if closed && turned == Turned::No && cuts.iter().any(|c| c.last - c.first > pieces / 2) {
        let in_a_loop = |index: usize| {
            cuts.iter().any(|cut| {
                if cut.last - cut.first <= pieces / 2 {
                    index > cut.first && index <= cut.last
                } else {
                    index > cut.last || index <= cut.first
                }
            })
        };
        if let Some(start) = (0..pieces).find(|index| !in_a_loop(*index)) {
            samples.pop();
            samples.rotate_left(start);
            let moved = samples.len() - start;
            for sample in samples.iter_mut().skip(moved) {
                sample.share += 1.0;
            }
            return cut_loops(samples, closure, Turned::Yes);
        }
    }
    cuts.sort_by(|one, two| one.first.cmp(&two.first).then(two.last.cmp(&one.last)));
    let mut outer: Vec<Cut> = Vec::new();
    for cut in cuts {
        if outer.last().is_none_or(|kept| cut.first > kept.last) {
            outer.push(cut);
        }
    }
    if outer.is_empty() {
        if closed {
            samples.pop();
        }
        return vec![samples];
    }
    let mut runs: Vec<Vec<Sample>> = Vec::new();
    let mut run: Vec<Sample> = samples.first().copied().into_iter().collect();
    let mut resume = 0;
    for cut in &outer {
        run.extend(samples.get(resume + 1..=cut.first).unwrap_or_default());
        run.push(cut.at);
        runs.push(core::mem::replace(&mut run, vec![cut.after]));
        resume = cut.last;
    }
    run.extend(samples.get(resume + 1..).unwrap_or_default());
    runs.push(run);
    if closed && runs.len() > 1 {
        // The run past the last corner goes on round into the run before the first.
        let tail = runs.pop().unwrap_or_default();
        let head = runs.remove(0);
        let mut joined = tail;
        joined.extend(head.iter().skip(1).map(|sample| Sample { share: sample.share + 1.0, at: sample.at }));
        runs.insert(0, joined);
    }
    runs.retain(|kept| kept.len() >= 2);
    runs
}

/// The extent of a piece of the layout along the first axis, by its index.
#[derive(Clone, Copy)]
struct PieceBox {
    low: f64,
    high: f64,
    index: usize,
}

/// Every crossing of a piece of the layout with a later piece not next to it, found among pieces whose boxes
/// overlap (a sweep along the first axis): 2000 pieces are four million pairs, and a preview lays an offset every
/// frame. The crossing point comes from [`Curve::meet`] on the two pieces.
fn crossings(samples: &[Sample], closure: Closure) -> Vec<Cut> {
    let count = samples.len();
    let piece = |index: usize| -> Option<Curve> {
        let (start, end) = (samples.get(index)?, samples.get(index + 1)?);
        Some(Curve::Line(Segment2 { from: start.at, to: end.at }))
    };
    let mut boxes: Vec<PieceBox> = (0..count.saturating_sub(1))
        .filter_map(|index| {
            let (start, end) = (samples.get(index)?, samples.get(index + 1)?);
            Some(PieceBox { low: start.at.x.min(end.at.x), high: start.at.x.max(end.at.x), index })
        })
        .collect();
    boxes.sort_by(|one, two| one.low.total_cmp(&two.low));
    // the two ends of an open layout cut where the arms of the curve come within the distance of each other stand at one
    // place: they meet there, and do not cross
    let ends = samples.first().zip(samples.last());
    let seam = closure == Closure::Closed || ends.is_some_and(|(a, b)| a.at.distance(b.at) <= tol::WELD.mm);
    let inside = |share: f64| share > CHORD_INTERIOR && share < 1.0 - CHORD_INTERIOR;
    let mut cuts = Vec::new();
    for (place, this) in boxes.iter().enumerate() {
        for other in boxes.iter().skip(place + 1).take_while(|other| other.low <= this.high) {
            let (first, last) = (this.index.min(other.index), this.index.max(other.index));
            let seam_neighbours = seam && first == 0 && last + 2 == count;
            if last <= first + 1 || seam_neighbours {
                continue;
            }
            let (Some(early), Some(late)) = (piece(first), piece(last)) else { continue };
            let found =
                early.meet(&late, MeetReach::Touch).into_iter().find(|m| inside(m.on_first) && inside(m.on_second));
            let (Some(meeting), Some(start), Some(end), Some(late_start), Some(late_end)) =
                (found, samples.get(first), samples.get(first + 1), samples.get(last), samples.get(last + 1))
            else {
                continue;
            };
            let share = start.share + (end.share - start.share) * meeting.on_first;
            let late = late_start.share + (late_end.share - late_start.share) * meeting.on_second;
            cuts.push(Cut {
                first,
                last,
                at: Sample { share, at: meeting.at },
                after: Sample { share: late, at: meeting.at },
            });
        }
    }
    cuts
}

/// The share of the parameter, within one sample step either side of `guess`, whose true offset stands nearest
/// `end`.
fn nearest_share(source: &Source<'_>, guess: f64, end: Point2) -> f64 {
    let step = 1.0 / f64::from(SAMPLES);
    (0..=2 * END_LOOKS)
        .map(|look| guess + step * (f64::from(look) / f64::from(END_LOOKS) - 1.0))
        .min_by(|one, two| source.true_at(*one).distance(end).total_cmp(&source.true_at(*two).distance(end)))
        .unwrap_or(guess)
}

/// The stretch of the curve's parameter shares a run of the layout covers, its ends refined to the places whose true
/// offset stands nearest the run's ends (a corner where the offset crosses itself, or a free end).
fn run_span(source: &Source<'_>, run: &[Sample]) -> Option<Span> {
    let first = run.first()?;
    let last = run.last()?;
    let from = nearest_share(source, first.share, first.at);
    let mut to = nearest_share(source, last.share, last.at);
    match source.closure {
        Closure::Closed => {
            if to <= from {
                to += 1.0;
            }
            Some(Span { from, to })
        }
        Closure::Open => Some(Span { from: from.clamp(0.0, 1.0), to: to.clamp(0.0, 1.0) }),
    }
}

/// The places of the curve's parameter shares where its bends change, twice round: the knots of a spline, every
/// eighth of an ellipse. The fit begins its knots there.
fn bends_of(curve: &Curve, range: &Span) -> Vec<f64> {
    let width = range.to - range.from;
    let once: Vec<f64> = match curve {
        Curve::Spline(spline) => core::iter::once(0.0)
            .chain(spline.inner_knots().into_iter().map(|knot| (knot - range.from) / width))
            .chain(core::iter::once(1.0))
            .collect(),
        Curve::Line(_) | Curve::Round(_) | Curve::Oval(_) => {
            (0..=OVAL_BENDS).map(|step| f64::from(step) / f64::from(OVAL_BENDS)).collect()
        }
    };
    once.iter().copied().chain(once.iter().skip(1).map(|bend| bend + 1.0)).collect()
}

/// A run to fit: its shares of the parameter, whether it closes, its samples and the curve's bends.
struct FitRun<'a> {
    span: Span,
    closure: Closure,
    run: &'a [Sample],
    bends: &'a [f64],
}

/// The run of the offset as one B-spline within `tol::OFFSET`, its knots begun at the curve's bends and every place
/// of it held to the distance from the curve; an open run through its two ends. `None` where the fit has no answer.
///
/// Laid as a spline through nodes of the true offset, each span cut in two until it held, a piece whose end met the
/// true offset at a cusp never held and was cut up to 4 096 nodes; held to the distance from the curve instead of to
/// the laid samples (whose chords stand off a tight bend by more than the tolerance), a 39-node spline fits in a few
/// dozen poles.
fn fit_run(source: &Source<'_>, run: &FitRun<'_>) -> Option<Curve> {
    let Span { from, to } = run.span;
    let width = (to - from).max(tol::DIRECTION);
    let at = |share: f64| source.true_at(from + share * width);
    let knots: Vec<f64> = run.bends.iter().map(|bend| (bend - from) / width).collect();
    let off = |point: Point2, share: f64| source.miss(point, from + share * width);
    let through = match run.closure {
        Closure::Open => Some(Ends2 { start: run.run.first()?.at, end: run.run.last()?.at }),
        Closure::Closed => None,
    };
    let fitted = BSpline::approximate(&Approximation {
        at: &at,
        bends: &knots,
        closure: run.closure,
        off: &off,
        tolerance: tol::OFFSET,
        through,
    })
    .ok()?;
    Some(Curve::Spline(fitted))
}
