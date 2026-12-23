//! A line of the plane lowered onto the part: the runs of it a cutter stands over the part on, with points enough that
//! the straight ways between them follow the part. The one job owned here: where the points of such a run stand.

use qymcad_curve2::Segment2;
use qymcad_math::{Length, Point2, Point3};
use qymcad_value::{CountRange, Stride, steps_of};

use super::{Dropped, SurfaceRefusal, sound};

/// The most tries a stretch of a line is cut into at first: a stretch of a kilometre at a hundredth of a millimetre.
const TRIES: CountRange = CountRange { min: 1, max: 100_000_000 };
/// How much of the tolerance the ways between points may stand off the part at the places tried between them; the
/// rest is kept for what stands between those.
const TRIED_WITHIN: f64 = 0.5;

/// How much of it the points left out stand off the way that takes their place: a floor crossed is one move, not one
/// every half a millimetre.
const THINNED_WITHIN: f64 = 0.25;

/// A place of the line tried.
#[derive(Clone, Copy, Debug)]
struct Tried {
    at: Point2,
    /// The height of the tip; `None` off the part.
    z: Option<f64>,
}

/// The stretch between two places tried.
#[derive(Clone, Copy, Debug)]
struct Between {
    from: Tried,
    to: Tried,
}

/// The lowering of a line.
struct Lowering<'a> {
    dropped: &'a Dropped<'a>,
    /// How far apart the places tried stand at most.
    room: f64,
    tolerance: f64,
    runs: Vec<Vec<Point3>>,
    run: Vec<Point3>,
}

/// THE RUNS OF `line` LOWERED ONTO THE PART of `dropped`. The places tried stand no further apart than the room of the
/// form at the tolerance ([`super::form::TouchForm::room`]), so no rib or spike is stepped over; a stretch is halved
/// while its middle or a quarter of it stands off the straight way by more than the tolerance allows. Where the height
/// jumps - a flat cutter at a wall - the cutter goes straight up before the jump and straight down after it.
pub(super) fn lowered(
    dropped: &Dropped<'_>,
    line: &[Point2],
    tolerance: Length,
) -> Result<Vec<Vec<Point3>>, SurfaceRefusal> {
    let tolerance = sound(tolerance)?;
    let room = dropped.apart(Length::mm(tolerance));
    let mut lowering = Lowering { dropped, room, tolerance, runs: Vec::new(), run: Vec::new() };
    if let Some(first) = line.first() {
        lowering.put(lowering.tried(*first));
    }
    for ends in line.windows(2) {
        if let [from, to] = ends {
            lowering.stretch(Segment2 { from: *from, to: *to });
        }
    }
    lowering.end();
    Ok(lowering.runs)
}

impl Lowering<'_> {
    fn tried(&self, at: Point2) -> Tried {
        Tried { at, z: self.dropped.rest(at).map(|rest| rest.z) }
    }

    /// The point of `tried` put into the run; off the part the run ends.
    fn put(&mut self, tried: Tried) {
        match tried.z {
            Some(z) => self.run.push(Point3::at(tried.at, z)),
            None => self.end(),
        }
    }

    /// The run ended: one of a lone point is no way to go.
    fn end(&mut self) {
        let run = std::mem::take(&mut self.run);
        if run.len() > 1 {
            self.runs.push(thinned(&run, self.tolerance * THINNED_WITHIN));
        }
    }

    /// The stretch `along` of the line, its first place already put.
    fn stretch(&mut self, along: Segment2) {
        let Segment2 { from, to } = along;
        let stride = Stride { span: from.distance(to), step: self.room };
        let count = steps_of(stride, TRIES).unwrap_or(TRIES.max);
        let mut before = self.tried(from);
        for step in 1..=count {
            let after = self.tried(from.lerp(to, f64::from(step) / f64::from(count)));
            self.between(Between { from: before, to: after });
            before = after;
        }
    }

    /// The points between two places tried and the farther of them, put in order.
    fn between(&mut self, first: Between) {
        let mut waiting = vec![first];
        while let Some(Between { from, to }) = waiting.pop() {
            let near = from.at.distance(to.at) <= self.tolerance;
            let middle = |share: f64| from.at.lerp(to.at, share);
            match (from.z, to.z) {
                (None, None) if near || from.at.distance(to.at) <= self.room => self.put(to),
                (Some(low), Some(high)) if near => {
                    if (high - low).abs() > self.tolerance {
                        // up before the wall, down after it: the corner of the jump stands on its higher side
                        let at = if high > low { from.at } else { to.at };
                        self.run.push(Point3::at(at, low.max(high)));
                    }
                    self.put(to);
                }
                (None, Some(_)) | (Some(_), None) if near => self.put(to),
                (Some(low), Some(high)) => {
                    let half = self.tried(middle(0.5));
                    let off = |tried: Tried, share: f64| {
                        tried.z.is_none_or(|z| (z - low - (high - low) * share).abs() > self.tolerance * TRIED_WITHIN)
                    };
                    let straight =
                        !off(half, 0.5) && [0.25, 0.75].into_iter().all(|share| !off(self.tried(middle(share)), share));
                    if straight {
                        self.put(to);
                    } else {
                        waiting.extend([Between { from: half, to }, Between { from, to: half }]);
                    }
                }
                (None | Some(_), None) | (None, Some(_)) => {
                    let half = self.tried(middle(0.5));
                    waiting.extend([Between { from: half, to }, Between { from, to: half }]);
                }
            }
        }
    }
}

/// THE POINTS OF `run` with those left out that stand within `within` of the straight way that takes their place: a
/// flat floor crossed is one move. What a run is thinned by, it stands off the part more.
#[must_use]
pub(super) fn thinned(run: &[Point3], within: f64) -> Vec<Point3> {
    let mut kept: Vec<Point3> = Vec::new();
    let mut anchor = 0;
    kept.extend(run.first());
    for next in 2..run.len() {
        let (Some(from), Some(to), Some(passed)) = (run.get(anchor), run.get(next), run.get(anchor + 1..next)) else {
            break;
        };
        let way = *to - *from;
        let long = way.length();
        let off = |at: &Point3| {
            let along = if long > 0.0 { ((*at - *from).dot(way) / (long * long)).clamp(0.0, 1.0) } else { 0.0 };
            at.distance(from.lerp(*to, along))
        };
        if passed.len() > MOST_PASSED || passed.iter().any(|at| off(at) > within) {
            anchor = next - 1;
            kept.extend(run.get(anchor));
        }
    }
    if run.len() > 1 {
        kept.extend(run.last());
    }
    kept
}

/// The most points one straight way takes the place of: past it another begins, so a long run is thinned in time that
/// grows with its points and not with their square.
const MOST_PASSED: usize = 256;
