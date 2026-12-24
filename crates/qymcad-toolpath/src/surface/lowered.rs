//! A line of the plane lowered onto the part: the runs of it a cutter stands over the part on, with points enough that
//! the straight ways between them follow the part. The one job owned here: where the points of such a run stand.

use qymcad_curve2::Segment2;
use qymcad_math::{Length, Point2, Point3};
use qymcad_mesh::HighestAsk;
use qymcad_value::{CountRange, Stride, steps_of};

use super::short::{Short, WayOver};
use super::{Dropped, HIGHEST, Sought};

/// The most tries a stretch of a line is cut into at first: a stretch of a kilometre at a hundredth of a millimetre.
const TRIES: CountRange = CountRange { min: 1, max: 100_000_000 };
/// How much of the tolerance the ways between points may stand off the part at the places tried between them; the
/// rest is kept for what stands between those.
const TRIED_WITHIN: f64 = 0.5;

/// How much of it the points left out stand off the way that takes their place: a floor crossed is one move, not one
/// every half a millimetre.
const THINNED_WITHIN: f64 = 0.25;

/// How long a stretch of a line is that the triangles under the cutter are picked out for once, as a share of its
/// reach: over a longer one more of them are picked than any one place of it is held by. The rows of a relief of 1.1
/// million triangles took 19.7 s at 0.03, 14.1 s at 0.06, 10.6 s at 0.125, 9.7 s at 0.25 and at 0.5.
const PICKED_FOR: f64 = 0.25;

/// The shortest way the triangles are picked out for, in rooms of the form: over a shorter one they cost more than
/// they save.
const PICKED_LEAST: f64 = 0.5;

/// HOW A LINE IS FOLLOWED by one cutter over one part: how close, and how far apart its places are tried for that.
#[derive(Clone, Copy, Debug)]
pub struct Followed {
    tolerance: f64,
    room: f64,
}

impl Followed {
    /// To `tolerance`, the places tried `room` apart, mm.
    pub(super) fn of(tolerance: Length, room: f64) -> Followed {
        Followed { tolerance: tolerance.mm, room }
    }
}

/// A place of the line tried.
#[derive(Clone, Copy, Debug)]
struct Tried {
    at: Point2,
    /// The height of the tip; `None` off the part.
    z: Option<f64>,
    /// The triangle that holds it there.
    by: Option<u32>,
}

/// The heights the tip is asked to rest between.
#[derive(Clone, Copy, Debug)]
struct Beside {
    low: f64,
    high: f64,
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
    /// How close the line is followed, and how far apart the places tried stand at most.
    followed: Followed,
    runs: Vec<Vec<Point3>>,
    run: Vec<Point3>,
    /// The triangles picked for the stretch being followed; `None` where a place of it may stand off the part.
    short: Option<Short>,
}

/// THE RUNS OF `line` LOWERED ONTO THE PART of `dropped`. The places tried stand no further apart than the room of the
/// form at the tolerance ([`super::form::TouchForm::room`]), so no rib or spike is stepped over; a stretch is halved
/// while its middle or a quarter of it stands off the straight way by more than the tolerance allows. Where the height
/// jumps - a flat cutter at a wall - the cutter goes straight up before the jump and straight down after it.
pub(super) fn lowered(dropped: &Dropped<'_>, line: &[Point2], followed: Followed) -> Vec<Vec<Point3>> {
    let mut lowering = Lowering { dropped, followed, runs: Vec::new(), run: Vec::new(), short: None };
    if let Some(first) = line.first() {
        lowering.put(lowering.tried(*first, None));
    }
    for ends in line.windows(2) {
        if let [from, to] = ends {
            lowering.stretch(Segment2 { from: *from, to: *to });
        }
    }
    lowering.end();
    lowering.runs
}

impl Lowering<'_> {
    /// The place `at` tried, the triangle `near` first: the one that held the tip a step before.
    fn tried(&self, at: Point2, near: Option<u32>) -> Tried {
        let Dropped { surface, form, .. } = self.dropped;
        let found = surface.highest(Sought { form, at, ask: HIGHEST, near, short: self.short.as_ref() });
        Tried { at, z: found.map(|found| found.touch.height + form.lift()), by: found.map(|found| found.by) }
    }

    /// WHETHER THE TIP RESTS AT `at` WITHIN THE HEIGHTS `beside`, the triangle `near` tried first: no highest touch is
    /// looked for, only one over the lower of them and none over the higher.
    fn rests(&self, at: Point2, beside: Beside, near: Option<u32>) -> bool {
        let Dropped { surface, form, .. } = self.dropped;
        let ask = HighestAsk { over: beside.low - form.lift(), enough: beside.high - form.lift() };
        surface.held_within(Sought { form, at, ask, near, short: self.short.as_ref() })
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
            self.runs.push(thinned(&run, self.followed.tolerance * THINNED_WITHIN));
        }
    }

    /// The stretch `along` of the line, its first place already put.
    fn stretch(&mut self, along: Segment2) {
        let Segment2 { from, to } = along;
        let stride = Stride { span: from.distance(to), step: self.followed.room };
        let count = steps_of(stride, TRIES).unwrap_or(TRIES.max);
        let at = |step: u32| from.lerp(to, f64::from(step) / f64::from(count));
        let together = Stride { span: self.dropped.form.reach() * PICKED_FOR, step: self.followed.room };
        let together = steps_of(together, TRIES).unwrap_or(1);
        let mut before = self.tried(from, None);
        for step in 1..=count {
            if (step - 1) % together == 0 {
                self.short = None;
                self.short = self.picked(before, at(count.min(step - 1 + together)));
            }
            let after = self.tried(at(step), before.by);
            self.between(Between { from: before, to: after });
            before = after;
        }
        self.short = None;
    }

    /// The triangles that may hold the tip anywhere from `before` to `to`; `None` where none is known to hold it all
    /// the way, or the way is so short that few places of it are tried.
    fn picked(&self, before: Tried, to: Point2) -> Option<Short> {
        let Dropped { surface, form, .. } = self.dropped;
        let way = Segment2 { from: before.at, to };
        if before.at.distance(to) < self.followed.room * PICKED_LEAST {
            return None;
        }
        let middle = before.at.lerp(to, 0.5);
        let middle = self.tried(middle, before.by);
        let holding = [before.by?, middle.by?, self.tried(to, middle.by).by?];
        let halves = [Segment2 { to: middle.at, ..way }, Segment2 { from: middle.at, ..way }];
        let [first, second] = halves.map(|half| surface.held_along(form, half, &holding));
        Some(surface.short(form, WayOver { way, over: first?.min(second?) }))
    }

    /// The points between two places tried and the farther of them, put in order.
    fn between(&mut self, first: Between) {
        let Followed { tolerance, room } = self.followed;
        let mut waiting = vec![first];
        while let Some(way) = waiting.pop() {
            let Between { from, to } = way;
            let long = from.at.distance(to.at);
            match (from.z, to.z) {
                (None, None) if long <= room => self.put(to),
                (Some(low), Some(high)) if long <= tolerance => {
                    if (high - low).abs() > tolerance {
                        // up before the wall, down after it: the corner of the jump stands on its higher side
                        let at = if high > low { from.at } else { to.at };
                        self.run.push(Point3::at(at, low.max(high)));
                    }
                    self.put(to);
                }
                _ if long <= tolerance || self.straight(way) => self.put(to),
                _ => {
                    let half = self.tried(from.at.lerp(to.at, 0.5), from.by.or(to.by));
                    waiting.extend([Between { from: half, to }, Between { from, to: half }]);
                }
            }
        }
    }

    /// Whether the tip rests on the straight way `way` where it is tried between its ends; not where an end is off the
    /// part.
    fn straight(&self, way: Between) -> bool {
        let Between { from, to } = way;
        let (Some(low), Some(high)) = (from.z, to.z) else { return false };
        let within = self.followed.tolerance * TRIED_WITHIN;
        [0.5, 0.25, 0.75].into_iter().all(|share| {
            let on = low + (high - low) * share;
            self.rests(from.at.lerp(to.at, share), Beside { low: on - within, high: on + within }, from.by)
        })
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
