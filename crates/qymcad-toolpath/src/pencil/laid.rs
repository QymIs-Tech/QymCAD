//! The passes of a joint laid: the line along it within the tolerance, and those beside it so far over the part on each
//! side. The one job owned here: places of a joint -> the points a cutter is fed by, never into the part.

use qymcad_curve2::OffsetSide;
use qymcad_math::{Length, Point3, Unit2, Vec2};

use super::kinks::{Kink, Step};
use super::traced::{Joint, Near};
use super::{Looking, SidePasses};
use crate::course::Course;
use crate::over::held_over;

/// How many times a way between two places is halved for the line to follow the part.
const MOST_HALVED: u32 = 8;

/// A climb past which a pass beside a joint goes up a wall by its height and not by its place, mm for a mm.
const UP_A_WALL: f64 = 3.0;

/// How many reads a distance over the part is walked by for each step of the rows.
const READS: f64 = 8.0;

/// A place of a joint and the way it runs there.
#[derive(Clone, Copy)]
struct On {
    at: Point3,
    way: Unit2,
}

/// The way between two places of a line, and how many times it may still be halved.
#[derive(Clone, Copy)]
struct Halved {
    from: Point3,
    to: Point3,
    left: u32,
}

impl Looking<'_> {
    /// THE PASSES OF `joint`: those beside it from the farthest in, on the left and on the right in turn, then the
    /// joint itself. A pass is broken where the part bars it.
    pub(super) fn passes(&self, joint: &Joint, beside: Option<SidePasses>) -> Vec<Vec<Point3>> {
        let mut out = Vec::new();
        if let Some(SidePasses { count, apart }) = beside {
            let on = places(&joint.kinks);
            let mut near = Near::new(Length::mm(apart.length().mm * f64::from(count.get())));
            for on in &on {
                near.put(on.at.flat());
            }
            for step in (1..=count.get()).rev() {
                let far = apart.length().mm * f64::from(step);
                for side in [OffsetSide::Left, OffsetSide::Right] {
                    let line = on.iter().filter_map(|on| self.beside(*on, side, far)).filter(|to| to.stands_off(&near));
                    let runs = self.over_part(&line.map(|to| to.at).collect::<Vec<_>>(), apart.length().mm);
                    out.extend(runs.iter().filter_map(|run| self.over_bottom(run)));
                }
            }
        }
        // a joint of a floor at the bottom is found to the tolerance: it is run no lower than the bottom
        out.extend(self.along(joint).iter().map(|run| held_over(run, self.heights.bottom())));
        out
    }

    /// The pass `run` no lower than the bottom; `None` for one under it all the way.
    fn over_bottom(&self, run: &[Point3]) -> Option<Vec<Point3>> {
        let bottom = self.heights.bottom();
        run.iter().any(|at| at.z > bottom).then(|| held_over(run, bottom))
    }

    /// The line along `joint`: its kinks, and more between them where it bends.
    fn along(&self, joint: &Joint) -> Vec<Vec<Point3>> {
        let mut runs = Runs::default();
        let mut from: Option<Point3> = None;
        for kink in &joint.kinks {
            match from {
                None => runs.at(kink.at),
                Some(from) => self.halved(Halved { from, to: kink.at, left: MOST_HALVED }, &mut runs),
            }
            from = Some(kink.at);
        }
        runs.done()
    }

    /// The way of `of` put into `runs`, its end with it: straight where it keeps off the part, lies on it and follows
    /// the joint, else through the joint at its middle; broken where halving does not get it off the part.
    fn halved(&self, of: Halved, runs: &mut Runs) {
        let Halved { from, to, left } = of;
        let tolerance = self.over.tolerance().mm;
        let middle = from.lerp(to, 0.5);
        let stays = self.over.stays(Course::Straight { from, to });
        let lies = self.over.height(middle.flat()).is_none_or(|low| middle.z - low <= tolerance);
        let bend = self.between(Step { from, to }).map(|kink| kink.at);
        // on a level floor the way across a corner lies on the part and still leaves the corner uncut
        let on_it = bend.is_none_or(|at| at.flat().distance(middle.flat()) <= tolerance);
        if stays && lies && on_it {
            return runs.at(to);
        }
        let through = bend
            .filter(|at| {
                at.flat().distance(middle.flat()) <= from.flat().distance(to.flat()) / 2.0 && *at != from && *at != to
            })
            // no kink read there, at the corner of a wall of facets: over what little bars the way
            .or_else(|| {
                let up = self.over.height(middle.flat())?;
                (up > middle.z && up - middle.z <= from.distance(to)).then(|| Point3::at(middle.flat(), up))
            });
        match (left.checked_sub(1), through, stays) {
            (Some(left), Some(at), _) => {
                self.halved(Halved { from, to: at, left }, runs);
                self.halved(Halved { from: at, to, left }, runs);
            }
            // over the joint and not in it: a hair is left there, nothing is cut into
            (_, _, true) => runs.at(to),
            (None, _, false) | (_, None, false) => runs.broken(to),
        }
    }

    /// THE PLACE `far` OVER THE PART from the place `on` of a joint, square to it on its `side`: along the slope of the
    /// face there, and up a wall by its height; `None` where the face ends before.
    fn beside(&self, on: On, side: OffsetSide, far: f64) -> Option<Beside> {
        let left = on.way.left().get();
        let out = match side {
            OffsetSide::Left => left,
            OffsetSide::Right => left * -1.0,
        };
        let step = self.step / READS;
        let mut gone = 0.0;
        let mut at = on.at;
        // a step goes at least its own length, so the walk ends
        while gone < far {
            let to = at.flat() + out * step;
            let next = Point3::at(to, self.over.height(to)?);
            let long = at.distance(next);
            if gone + long < far {
                gone += long;
                at = next;
                continue;
            }
            let share = (far - gone) / long;
            let part = at.lerp(next, share);
            at = if (next.z - at.z).abs() > UP_A_WALL * step {
                // beside a wall: at its foot side, as high as it was gone
                let lower = if next.z > at.z { at } else { next };
                Point3::at(lower.flat(), part.z)
            } else {
                Point3::at(part.flat(), self.over.height(part.flat())?)
            };
            gone = far;
        }
        Some(Beside { at, off: at.flat().distance(on.at.flat()) })
    }

    /// The line through `places` over the part: lifted where the straight way between two of them goes into it by less
    /// than `most`, broken where by more or where two stand farther apart than the joint was read.
    fn over_part(&self, places: &[Point3], most: f64) -> Vec<Vec<Point3>> {
        let mut runs = Runs::default();
        let mut from: Option<Point3> = None;
        for to in places {
            match from {
                Some(from) if from.distance(*to) <= 4.0 * self.step + most => {
                    self.lifted(Halved { from, to: *to, left: MOST_HALVED }, most, &mut runs);
                }
                Some(_) => runs.broken(*to),
                None => runs.at(*to),
            }
            from = Some(*to);
        }
        runs.done()
    }

    /// The way of `of` put into `runs`, its end with it, lifted onto the part where it goes into it.
    fn lifted(&self, of: Halved, most: f64, runs: &mut Runs) {
        let Halved { from, to, left } = of;
        if self.over.stays(Course::Straight { from, to }) {
            return runs.at(to);
        }
        let middle = from.lerp(to, 0.5);
        let up = self.over.height(middle.flat()).map_or(middle.z, |low| low.max(middle.z));
        match left.checked_sub(1) {
            Some(left) if up - middle.z <= most => {
                let at = Point3::at(middle.flat(), up);
                self.lifted(Halved { from, to: at, left }, most, runs);
                self.lifted(Halved { from: at, to, left }, most, runs);
            }
            Some(_) | None => runs.broken(to),
        }
    }
}

/// A place beside a joint, and how far from the place of the joint it is told from it stands seen from above.
#[derive(Clone, Copy)]
struct Beside {
    at: Point3,
    off: f64,
}

impl Beside {
    /// Whether no other place of the joint stands nearer: inside a bend tighter than the way beside it the places of
    /// one arm come under the other.
    fn stands_off(&self, joint: &Near) -> bool {
        joint.nearest(self.at.flat()).is_none_or(|near| near >= self.off * 0.95 - f64::EPSILON)
    }
}

/// The places of `kinks` with the way the joint runs at each: from the one before to the one after.
fn places(kinks: &[Kink]) -> Vec<On> {
    let at = |place: usize| kinks.get(place).map(|kink| kink.at);
    let on = |place: usize| {
        let here = at(place)?;
        let before = place.checked_sub(1).and_then(at).unwrap_or(here);
        let after = at(place + 1).unwrap_or(here);
        let way: Vec2 = after.flat() - before.flat();
        Some(On { at: here, way: way.unit()? })
    };
    (0..kinks.len()).filter_map(on).collect()
}

/// Lines being laid, one after another.
#[derive(Default)]
struct Runs {
    whole: Vec<Vec<Point3>>,
    now: Vec<Point3>,
}

impl Runs {
    /// On to `to`.
    fn at(&mut self, to: Point3) {
        self.now.push(to);
    }

    /// The line ends where it stands, and another begins at `to`.
    fn broken(&mut self, to: Point3) {
        self.whole.push(std::mem::replace(&mut self.now, vec![to]));
    }

    /// The lines of two points and more.
    fn done(mut self) -> Vec<Vec<Point3>> {
        self.whole.push(self.now);
        self.whole.retain(|line| line.len() > 1);
        self.whole
    }
}
