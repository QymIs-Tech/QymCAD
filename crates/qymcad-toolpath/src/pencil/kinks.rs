//! The kinks of a dropped cutter along a line over a part: where the tip stops coming down one face and goes up
//! another. The one job owned here: a run of places read, and the kinks between them found to the tolerance.
//!
//! A kink is told from a bend twice. Over the places read, the climb after it is steeper than the climb before by the
//! angle asked - that finds it. Then beside it, over a few hundredths of a millimetre, again - that tells a joint from
//! a fillet a little wider than the cutter, round which the tip turns smoothly, however tight. An upright wall is a
//! jump of the tip: found by halving, it stays as high however near the two places are.

use std::f64::consts::FRAC_PI_2;

use qymcad_math::{Bracket, Point2, Point3, Tried, Unit2, golden_least};

use super::Looking;

/// The climb of a wall, rad: 70 deg. Past it the way between two places read may be a jump, and an arm of a corner is
/// not taken from a joint that climbs less.
pub(super) const STEEP: f64 = 1.22;

/// Halvings of a way with a jump on it: the last is a thousandth of it.
const HALVINGS: usize = 10;

/// Golden sections of a kink: the last is 7e-5 of the way between two places read.
const SECTIONS: usize = 20;

/// How far beside a kink the climb is read from, and over how far, in tolerances.
const OFF: f64 = 2.0;
const OVER: f64 = 6.0;

/// A kink of the tip along a line.
#[derive(Clone, Copy, Debug)]
pub(super) struct Kink {
    /// Where the tip stands: in the kink of two slopes, a tolerance off the foot of an upright wall.
    pub(super) at: Point3,
    /// The climb before it along the line, rad: below zero where the tip comes down to it.
    pub(super) before: f64,
    /// The climb after it.
    pub(super) after: f64,
}

impl Kink {
    /// How much steeper it climbs after than before.
    pub(super) fn turn(&self) -> f64 {
        self.after - self.before
    }

    /// Whether an upright wall stands at it.
    pub(super) fn at_a_wall(&self) -> bool {
        self.before <= -FRAC_PI_2 || self.after >= FRAC_PI_2
    }
}

/// Two places of a line with the heights of the tip there.
#[derive(Clone, Copy)]
pub(super) struct Step {
    pub(super) from: Point3,
    pub(super) to: Point3,
}

impl Step {
    /// How steep the tip climbs from one to the other, rad; below zero where it comes down.
    pub(super) fn climb(self) -> f64 {
        (self.to.z - self.from.z).atan2(self.from.flat().distance(self.to.flat()))
    }
}

/// What stands between two neighbours of a run.
#[derive(Clone, Copy)]
enum Way {
    /// A climb, rad.
    Climbs(f64),
    /// A jump, with the foot of it.
    Jumps(Kink),
}

/// A run of places read: the steps between them and what stands on each.
struct Read {
    steps: Vec<Step>,
    ways: Vec<Way>,
}

impl Read {
    /// The climb of the step at `place`; `None` for a jump and off the run.
    fn climb(&self, place: Option<usize>) -> Option<f64> {
        match self.ways.get(place?)? {
            Way::Climbs(climb) => Some(*climb),
            Way::Jumps(_) => None,
        }
    }

    /// How much the climb turns over the step at `place`, from the step before it to the step after.
    fn turn(&self, place: Option<usize>) -> Option<f64> {
        let place = place?;
        self.climb(Some(place))?;
        Some(self.climb(Some(place + 1))? - self.climb(place.checked_sub(1))?)
    }

    /// The kink at the `foot` of the jump at `place`: the climb on the side of the foot is that of the step there,
    /// level where another jump stands.
    fn foot(&self, place: usize, foot: Kink) -> Kink {
        if foot.after > 0.0 {
            Kink { before: self.climb(place.checked_sub(1)).unwrap_or(0.0), ..foot }
        } else {
            Kink { after: self.climb(Some(place + 1)).unwrap_or(0.0), ..foot }
        }
    }

    /// The steps round the one at `place` where it turns by `least` or more: of neighbours that hold parts of one kink
    /// the one that holds most of it.
    fn around(&self, place: usize, least: f64) -> Option<Around> {
        let here = self.turn(Some(place)).filter(|here| *here >= least)?;
        let before = place.checked_sub(1);
        let most = self.turn(before).is_none_or(|before| here > before)
            && self.turn(Some(place + 1)).is_none_or(|after| here >= after);
        most.then_some(Around { before: *self.steps.get(before?)?, after: *self.steps.get(place + 1)? })
    }
}

impl Looking<'_> {
    /// THE KINKS ALONG `line`, its places evenly spaced, that turn by `least` rad or more, in their order; nothing off
    /// the part.
    pub(super) fn kinks(&self, line: &[Point2], least: f64) -> Vec<Kink> {
        let read: Vec<Option<Point3>> =
            line.iter().map(|at| self.over.height(*at).map(|z| Point3::at(*at, z))).collect();
        read.split(Option::is_none)
            .flat_map(|on| self.kinks_on(&on.iter().flatten().copied().collect::<Vec<_>>(), least))
            .collect()
    }

    /// The kinks along the places `on`, all over the part, between the heights run.
    fn kinks_on(&self, on: &[Point3], least: f64) -> Vec<Kink> {
        let steps: Vec<Step> = on
            .windows(2)
            .filter_map(|pair| match pair {
                [from, to] => Some(Step { from: *from, to: *to }),
                _ => None,
            })
            .collect();
        let read = Read { ways: steps.iter().map(|step| self.way(*step)).collect(), steps };
        let low = self.heights.bottom() - self.over.tolerance().mm;
        let kinks = (0..read.ways.len()).filter_map(|place| match read.ways.get(place)? {
            Way::Jumps(foot) => Some(read.foot(place, *foot)),
            Way::Climbs(_) => read.around(place, least).and_then(|around| self.kink(around)),
        });
        kinks
            .filter(|kink| kink.turn() >= least)
            .filter(|kink| (low..=self.heights.top()).contains(&kink.at.z))
            .collect()
    }

    /// What stands between the two places of `step`: a jump where, halved again and again, it stays more than half as
    /// high.
    fn way(&self, step: Step) -> Way {
        let climb = step.climb();
        if climb.abs() < STEEP {
            return Way::Climbs(climb);
        }
        let rise = (step.to.z - step.from.z).abs();
        let mut held = step;
        for _ in 0..HALVINGS {
            let middle = held.from.flat().lerp(held.to.flat(), 0.5);
            let Some(z) = self.over.height(middle) else { return Way::Climbs(climb) };
            let middle = Point3::at(middle, z);
            let halves = Step { to: middle, ..held };
            held =
                if (halves.to.z - halves.from.z).abs() >= rise / 2.0 { halves } else { Step { from: middle, ..held } };
            if (held.to.z - held.from.z).abs() < rise / 2.0 {
                return Way::Climbs(climb);
            }
        }
        let along = (step.to.flat() - step.from.flat()).unit().map_or(qymcad_math::Vec2::ZERO, Unit2::get);
        let off = along * self.over.tolerance().mm;
        let up = step.to.z > step.from.z;
        let (foot, before, after) =
            if up { (held.from.flat() - off, 0.0, FRAC_PI_2) } else { (held.to.flat() + off, -FRAC_PI_2, 0.0) };
        // on a wall over a slope the tip a tolerance off stands a hair lower or higher: read there
        self.over
            .height(foot)
            .map_or(Way::Climbs(climb), |z| Way::Jumps(Kink { at: Point3::at(foot, z), before, after }))
    }

    /// THE KINK of the steps `around`, within the middle one and half of each beside it: the place the tip stands
    /// farthest under the straight way between their ends, which a turn upwards has one of whatever the two slopes are;
    /// `None` where beside it the tip turns smoothly.
    fn kink(&self, around: Around) -> Option<Kink> {
        let from = around.before.from.flat().lerp(around.before.to.flat(), 0.5);
        let to = around.after.from.flat().lerp(around.after.to.flat(), 0.5);
        let ends = Step { from: Point3::at(from, self.over.height(from)?), to: Point3::at(to, self.over.height(to)?) };
        let read = |share: f64| {
            let way = ends.from.lerp(ends.to, share);
            let low = self.over.height(way.flat()).unwrap_or(way.z);
            Tried { t: share, value: low - way.z, with: Point3::at(way.flat(), low) }
        };
        let least = golden_least(Bracket { low: 0.0, high: 1.0 }, SECTIONS, read).with;
        let along = (to - from).unit()?.get();
        let tolerance = self.over.tolerance().mm;
        let beside = |near: f64, far: f64| {
            let place = |off: f64| {
                let at = least.flat() + along * off;
                self.over.height(at).map(|z| Point3::at(at, z))
            };
            Some(Step { from: place(near)?, to: place(far)? }.climb())
        };
        let before = beside(-(OFF + OVER) * tolerance, -OFF * tolerance)?;
        let after = beside(OFF * tolerance, (OFF + OVER) * tolerance)?;
        Some(Kink { at: least, before, after })
    }
}

/// The steps of a run before and after the one a kink stands in.
#[derive(Clone, Copy)]
struct Around {
    before: Step,
    after: Step,
}
