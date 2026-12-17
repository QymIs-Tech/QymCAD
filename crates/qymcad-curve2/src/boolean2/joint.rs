//! The joints of an offset beside an ellipse or a spline. The backend offsets such a curve as straight spans, and the
//! first span stands at a slant to the curve itself: the joint arc it lays ends where that span's offset starts, not
//! where the exact offset of the curve does. The one job owned here is to lay the joint between the exact offsets.
//!
//! Reported behaviour: the first span of a spline corner stood 0.05 rad off the spline; the exact offset put in for the
//! spans began 2e-3 mm off the end of the joint arc at a distance of 0.5 mm and 5e-3 mm at 3 mm, the ends did not
//! weld, and a part 24 x 36 was refused its contour.

use qymcad_math::{Angle, Point2, tol};

use super::{Origin, PIECE_GAP, Run, Sources, TRACE, Trace};
use crate::{Arc2, Closure, Curve, Ends2, MeetReach, Sweep, Winding};

/// Where the piece put in for a run ends: the ends of the exact offset of its curve, `None` at an end where the run
/// was cut or leaves off by itself.
#[derive(Clone, Copy, Default)]
pub(super) struct OwnEnds {
    /// Where the piece starts.
    pub(super) start: Option<Point2>,
    /// Where it ends.
    pub(super) end: Option<Point2>,
}

/// What stands at a joint of the answer.
#[derive(Clone, Copy)]
pub(super) enum Joint {
    /// The span the backend laid.
    AsLaid,
    /// An arc between the exact offsets of the two edges.
    Between(Arc2),
    /// Nothing: the exact offsets meet, the curves run on from one to the other.
    Met,
}

/// The spans of an answer, its runs, and the exact offset of every run's curve (none for a line, an arc or a joint).
pub(super) struct Answer<'a> {
    pub(super) spans: &'a [Curve],
    pub(super) runs: &'a [Run],
    pub(super) targets: &'a [Vec<Curve>],
    pub(super) closure: Closure,
}

/// The ends and the joints settled, one of each for every run.
pub(super) struct Settled {
    pub(super) ends: Vec<OwnEnds>,
    pub(super) joints: Vec<Joint>,
}

/// A joint settled: what stands at it, and the ends the pieces beside it take.
#[derive(Clone, Copy)]
struct Laid {
    joint: Joint,
    /// The end of the piece before it, the start of the piece after it.
    ends: JointEnds,
}

/// The ends of the pieces either side of a joint, `None` where the piece ends by itself.
#[derive(Clone, Copy)]
struct JointEnds {
    before: Option<Point2>,
    after: Option<Point2>,
}

/// The runs either side of a joint, by their places, and the arc the backend laid between them.
#[derive(Clone, Copy)]
struct Between<'a> {
    before: Option<usize>,
    after: Option<usize>,
    arc: &'a Arc2,
}

impl Answer<'_> {
    /// The runs either side of run `k`, round the seam of a closed answer, where it is one arc put on a joint.
    fn joint_at(&self, k: usize) -> Option<Between<'_>> {
        let run = self.runs.get(k)?;
        let ([only], Origin::Joint) = (run.spans.as_slice(), run.origin) else { return None };
        let Some(Curve::Round(arc)) = self.spans.get(*only) else { return None };
        let count = self.runs.len();
        let (before, after) = match self.closure {
            Closure::Closed => (Some((k + count - 1) % count), Some((k + 1) % count)),
            Closure::Open => (k.checked_sub(1), (k + 1 < count).then_some(k + 1)),
        };
        Some(Between { before, after, arc })
    }

    /// The joint where the exact offset beside it is cut short of its own end: the arc runs to where that offset crosses
    /// the circle of the arc, not to where the laid spans cross it - 0.002 mm away by the corner of a block. `None` where
    /// neither side has an exact offset, or one does not cross the circle by the end of the arc.
    fn cut_on(&self, between: Between<'_>) -> Option<Laid> {
        let laid = Curve::Round(*between.arc).ends()?;
        let ring = Curve::Round(Arc2 { sweep: Sweep::Whole, ..*between.arc });
        let crossed = |run: Option<usize>, pick: fn(&[Curve]) -> Option<&Curve>, end: Point2| {
            let Some(exact) = run.and_then(|r| self.targets.get(r)).and_then(|t| pick(t)) else { return Some(None) };
            let met = exact.meet(&ring, MeetReach::Stitch).into_iter().map(|m| m.at);
            let nearest = met.min_by(|a, b| a.distance(end).total_cmp(&b.distance(end)))?;
            (nearest.distance(end) <= PIECE_GAP.mm).then_some(Some(nearest))
        };
        let before = crossed(between.before, <[Curve]>::last, laid.start)?;
        let after = crossed(between.after, <[Curve]>::first, laid.end)?;
        if before.is_none() && after.is_none() {
            return None;
        }
        let run = Ends2 { start: before.unwrap_or(laid.start), end: after.unwrap_or(laid.end) };
        between_exact(between.arc, run).map(|joint| Laid { joint, ends: JointEnds { before, after } })
    }

    /// The joint between two offsets that pass each other: they end where they cross; where they do not, each exact
    /// one ends where it crosses the arc the backend laid (a spline that turns in by a hair and at once out again
    /// crosses the offset of its side past the side's end); where neither crosses, an end of one that stands on the
    /// other within [`tol::PROFILE_WELD`] is the end of both.
    fn passed(&self, between: Between<'_>) -> Option<Laid> {
        let (before, after) = (between.before?, between.after?);
        let span_of = |run: usize, pick: fn(&[usize]) -> Option<&usize>| {
            self.runs.get(run).and_then(|r| pick(&r.spans)).and_then(|k| self.spans.get(*k))
        };
        let exact_into = self.targets.get(before).and_then(|t| t.last());
        let exact_out = self.targets.get(after).and_then(|t| t.first());
        let into = exact_into.or_else(|| span_of(before, <[usize]>::last))?;
        let out_of = exact_out.or_else(|| span_of(after, <[usize]>::first))?;
        let arc = Curve::Round(*between.arc);
        let laid = arc.ends()?;
        let met = |at: Point2| Laid { joint: Joint::Met, ends: JointEnds { before: Some(at), after: Some(at) } };
        if let Some(at) = (Two { one: into, other: out_of }).crossing(between.arc) {
            return Some(met(at));
        }
        let cut_into = exact_into.map(|curve| Two { one: curve, other: &arc }.crossing(between.arc));
        let cut_out = exact_out.map(|curve| Two { one: curve, other: &arc }.crossing(between.arc));
        if cut_into != Some(None) && cut_out != Some(None) {
            let ends = JointEnds { before: cut_into.flatten(), after: cut_out.flatten() };
            let run = Ends2 { start: ends.before.unwrap_or(laid.start), end: ends.after.unwrap_or(laid.end) };
            if let Some(joint) = between_exact(between.arc, run) {
                return Some(Laid { joint, ends });
            }
        }
        let on = |curve: &Curve, at: Point2| curve.nearest(at).point.distance(at) <= tol::PROFILE_WELD.mm;
        (out_of.ends().map(|e| e.start).filter(|at| on(into, *at)))
            .or_else(|| into.ends().map(|e| e.end).filter(|at| on(out_of, *at)))
            .map(met)
    }
}

/// Two curves, either the first.
#[derive(Clone, Copy)]
struct Two<'a> {
    one: &'a Curve,
    other: &'a Curve,
}

impl Two<'_> {
    /// Where they cross nearest the middle of `arc` and within its radius of it.
    fn crossing(self, arc: &Arc2) -> Option<Point2> {
        let middle = Curve::Round(*arc).at(0.5);
        let met = self.one.meet(self.other, MeetReach::Stitch).into_iter().map(|m| m.at);
        met.filter(|at| at.distance(middle) <= arc.radius)
            .min_by(|a, b| a.distance(middle).total_cmp(&b.distance(middle)))
    }
}

impl<T: Copy> Sources<T> {
    /// Every joint of an offset beside an ellipse or a spline laid between the exact offsets, with the ends the pieces
    /// beside it take. Where the exact offsets pass each other (the spans turn out at the corner, the curves turn in by
    /// a hair: a spline left its side 2e-3 rad inwards) the joint is laid as [`Answer::passed`] says.
    pub(super) fn settled(&self, answer: &Answer<'_>, trace: Trace) -> Settled {
        let count = answer.runs.len();
        let mut ends = vec![OwnEnds::default(); count];
        let mut joints = vec![Joint::AsLaid; count];
        for (k, slot) in joints.iter_mut().enumerate() {
            let Some(between) = answer.joint_at(k) else { continue };
            let Some(laid) = self.joint_between(answer, between, trace) else { continue };
            *slot = laid.joint;
            if let Some(own) = between.before.and_then(|b| ends.get_mut(b)) {
                own.end = laid.ends.before;
            }
            if let Some(own) = between.after.and_then(|a| ends.get_mut(a)) {
                own.start = laid.ends.after;
            }
        }
        Settled { ends, joints }
    }

    /// The joint laid between the exact offsets beside it; `None` where neither side has one that reaches it.
    fn joint_between(&self, answer: &Answer<'_>, between: Between<'_>, trace: Trace) -> Option<Laid> {
        let before = between.before.and_then(|b| self.own_ends(answer, b, trace).end);
        let after = between.after.and_then(|a| self.own_ends(answer, a, trace).start);
        let laid = Curve::Round(*between.arc).ends()?;
        if before.is_none() && after.is_none() {
            return answer.cut_on(between);
        }
        let run = Ends2 { start: before.unwrap_or(laid.start), end: after.unwrap_or(laid.end) };
        between_exact(between.arc, run)
            .map(|joint| Laid { joint, ends: JointEnds { before, after } })
            .or_else(|| answer.passed(between))
    }

    /// The ends of the exact offset of the curve of run `index`, each where the run reaches the end of the spans the
    /// backend offset: a run cut short by a neighbour ends at the cut.
    fn own_ends(&self, answer: &Answer<'_>, index: usize, trace: Trace) -> OwnEnds {
        let found = || {
            let run = answer.runs.get(index)?;
            let targets = answer.targets.get(index)?;
            let Origin::Edge(edge) = run.origin else { return None };
            let mut laid = self.spans.iter().filter(|s| s.edge == edge).map(|s| s.span);
            let first = laid.next()?;
            let last = laid.next_back().unwrap_or(first);
            let aside = |from: Point2, to: Point2| (to - from).unit().map(|way| way.left().get() * trace.distance);
            let reaches = |at: Point2, whole: Point2| at.distance(whole) <= TRACE.mm;
            let held = |at: &Point2, corner: Point2| (at.distance(corner) - trace.distance.abs()).abs() <= TRACE.mm;
            let starts = answer.spans.get(*run.spans.first()?)?.at(0.0);
            let stops = answer.spans.get(*run.spans.last()?)?.at(1.0);
            let start = reaches(starts, first.from + aside(first.from, first.to)?)
                .then(|| targets.first().and_then(Curve::ends).map(|e| e.start))
                .flatten()
                .filter(|at| held(at, first.from));
            let end = reaches(stops, last.to + aside(last.from, last.to)?)
                .then(|| targets.last().and_then(Curve::ends).map(|e| e.end))
                .flatten()
                .filter(|at| held(at, last.to));
            Some(OwnEnds { start, end })
        };
        found().unwrap_or_default()
    }
}

/// The joint about the centre of `arc`, the corner of the input, between `ends`, turning as `arc` does; `None` where
/// that way round is not the short one, the two offsets having passed each other.
fn between_exact(arc: &Arc2, ends: Ends2) -> Option<Joint> {
    if ends.start.distance(ends.end) <= tol::SAME_POINT.mm {
        return Some(Joint::Met);
    }
    rerun(arc, ends).map(Joint::Between)
}

/// `arc` run between `ends` about its centre, turning as it does; `None` where that way round is not the short one.
pub(super) fn rerun(arc: &Arc2, ends: Ends2) -> Option<Arc2> {
    let Sweep::Part(was) = arc.sweep else { return None };
    let laid = Arc2::from_ends(arc.centre, ends, Winding::of_signed(was.to_radians()))?;
    let Sweep::Part(now) = laid.sweep else { return None };
    ((now.to_radians() - was.to_radians()).abs() < core::f64::consts::FRAC_PI_2).then_some(laid)
}

/// A curve of a chain and its exact offset.
#[derive(Clone, Copy)]
pub(super) struct Aside<'a> {
    pub(super) source: &'a Curve,
    pub(super) offset: &'a Curve,
}

/// THE ARCS THAT CLOSE THE LOOP RUN ON ONE OFFSET CURVE ALONE, from its end round to its start: the side that closed the
/// chain is swallowed, and where the exact offset of the curve `source` stops short of itself the loop runs on about the
/// last corner of the chain and back about the first to where the two meet, as the cutter would. Nothing where the ends
/// meet by themselves or the arcs do not. The offset of a bulb 10 x 18 with a neck of 1 by 1.4 stopped 0.025 short, and
/// its loop was left in the 122 spans it was laid by.
pub(super) fn closing_arcs(aside: Aside<'_>) -> Vec<Curve> {
    let Aside { source, offset } = aside;
    let arcs = || {
        let (corners, ends) = (source.ends()?, offset.ends()?);
        if ends.start.distance(ends.end) <= tol::WELD.mm {
            return None;
        }
        let ring = |centre: Point2, through: Point2| {
            let radius = centre.distance(through);
            Curve::Round(Arc2 { centre, radius, start: Angle::ZERO, sweep: Sweep::Whole })
        };
        let (last, first) = (ring(corners.end, ends.end), ring(corners.start, ends.start));
        let middle = ends.start.lerp(ends.end, 0.5);
        let met = last.meet(&first, MeetReach::Stitch).into_iter().map(|m| m.at);
        let met = met.min_by(|a, b| a.distance(middle).total_cmp(&b.distance(middle)))?;
        let short = |centre: Point2, run: Ends2| {
            let winding = Winding::of_signed((run.start - centre).cross(run.end - centre));
            Arc2::from_ends(centre, run, winding).map(Curve::Round)
        };
        Some(vec![
            short(corners.end, Ends2 { start: ends.end, end: met })?,
            short(corners.start, Ends2 { start: met, end: ends.start })?,
        ])
    };
    arcs().unwrap_or_default()
}
