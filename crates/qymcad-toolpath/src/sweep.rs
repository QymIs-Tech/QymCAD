//! A cutter swept along a move, read over one point of the plane: the lowest its bottom passes there. The one job owned
//! here: the exact run of the move in which the cutter covers a point - of shares for a straight move, of angles for a
//! turn - and the lowest the bottom stands over the point in it. No ridge is left between places the cutter is tried
//! at, as stamping it point by point leaves.

use std::f64::consts::{FRAC_PI_2, TAU};

use qymcad_curve2::{Curve, Segment2, Span};
use qymcad_math::{Box2, Bracket, Length, Point2, Tried, Vec2, golden_least, tol};

use crate::course::{Course, Helix};
use crate::surface::form::{Climb, TouchForm};

/// Golden sections a least is closed by on a sloping move: the place is found to 6e-7 of the run, and the height there
/// to about a nanometre, the least standing where the flat of a tip meets its cone.
const LEAST_STEPS: usize = 30;

/// How many steps the round corner of a cutter is drawn in: 8 stand within 0.5 % of the radius of it.
const CORNER_STEPS: u32 = 8;

/// The bottom of a cutter: how it rises off the axis.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Bottom {
    /// Flat: an end mill.
    Flat,
    /// Flat with a round corner: a bull nose, a ball nose where the corner is the radius of the cutter.
    Rounded {
        /// The radius of the corner, at most that of the cutter.
        corner: Length,
    },
    /// A cone from a flat of its tip: a drill, a V-bit, a chamfer mill.
    Pointed {
        /// The radius of the flat; zero for a sharp point.
        tip: Length,
        /// How much higher it stands for every mm past the flat, mm.
        rise: f64,
    },
    /// A cone whose tip is round: a tapered ball nose, a tapered bull nose where the tip has a flat.
    Tapered {
        /// The radius of the flat of the tip; zero for a ball.
        flat: Length,
        /// The radius of the round between the flat and the flank.
        corner: Length,
        /// How much higher the flank stands for every mm out.
        rise: f64,
    },
}

/// A cutter seen from the stock.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CutterSwept {
    /// Its radius.
    pub radius: Length,
    /// Its bottom.
    pub bottom: Bottom,
}

/// A CUTTER SWEPT along a move, the whole of it or up to a share ([`Sweep3::upto`]).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Sweep3 {
    course: Course,
    cutter: CutterSwept,
    /// From 0 to 1.
    upto: f64,
    slant: Slant,
}

/// How the lowest of a sloping move is found.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Slant {
    /// By the touch of a line on the form of the cutter, worked out once for the move: a relief finished in rows is
    /// three million short slopes, each read over a hundred cells, and a bracket closed at every one of them took 78 %
    /// of the run.
    Straight {
        /// The form.
        form: TouchForm,
        /// How much the move climbs or falls for every mm of its way seen from above.
        slope: f64,
        /// How long that way is, mm.
        length: f64,
    },
    /// By a bracket closed on it: a turn, whose height does not go evenly with its way. A move with no slope to it is
    /// read at its places alone.
    Closed,
}

/// A run of one coordinate, mm.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Reach {
    /// The lower end.
    pub from: f64,
    /// The upper end.
    pub to: f64,
}

/// The shares of a move in which the cutter covers a point, and the share at which its axis passes nearest to it.
#[derive(Clone, Copy, Debug)]
struct Pass {
    run: Span,
    foot: f64,
}

impl CutterSwept {
    /// How much higher than its lowest the bottom stands `off` mm from the axis.
    #[must_use]
    pub fn over(self, off: f64) -> f64 {
        match self.bottom {
            Bottom::Flat => 0.0,
            Bottom::Rounded { corner } => {
                let past = (off - (self.radius.mm - corner.mm)).clamp(0.0, corner.mm);
                corner.mm - (corner.mm * corner.mm - past * past).sqrt()
            }
            Bottom::Pointed { tip, rise } => rise * (off - tip.mm).max(0.0),
            Bottom::Tapered { flat, corner, rise } => {
                // the round runs until it is as steep as the flank
                let long = rise.hypot(1.0);
                let end = corner.mm * rise / long;
                let past = (off - flat.mm).max(0.0);
                let round = past.min(end);
                corner.mm - (corner.mm * corner.mm - round * round).sqrt() + rise * (past - round)
            }
        }
    }

    /// The radius of the round a touch of it on a slope is on: of its corner; zero for a sharp one.
    #[must_use]
    pub fn corner(self) -> Length {
        match self.bottom {
            Bottom::Rounded { corner } | Bottom::Tapered { corner, .. } => corner,
            Bottom::Flat | Bottom::Pointed { .. } => Length::mm(0.0),
        }
    }

    /// The radius of its tip, which how near its joints are looked for is told by: of a tapered ball that of the ball
    /// with its flat, of another cutter its own.
    #[must_use]
    pub fn tip_radius(self) -> Length {
        match self.bottom {
            Bottom::Tapered { flat, corner, .. } => Length::mm(flat.mm + corner.mm),
            Bottom::Flat | Bottom::Rounded { .. } | Bottom::Pointed { .. } => self.radius,
        }
    }

    /// THE OUTLINE IT IS DRAWN BY, turned about its axis: how far from the axis and how high over its lowest, from the
    /// bottom of the axis up to `height` and back to the axis.
    #[must_use]
    pub fn outline(self, height: Length) -> Vec<Point2> {
        let radius = self.radius.mm;
        let offs = match self.bottom {
            Bottom::Flat => vec![radius],
            Bottom::Rounded { corner } => (0..=CORNER_STEPS)
                .map(|step| f64::from(step) / f64::from(CORNER_STEPS) * FRAC_PI_2)
                .map(|angle| radius - corner.mm * (1.0 - angle.sin()))
                .collect(),
            Bottom::Pointed { tip, .. } => vec![tip.mm, radius],
            Bottom::Tapered { flat, corner, rise } => {
                let steepest = rise.atan();
                (0..=CORNER_STEPS)
                    .map(|step| f64::from(step) / f64::from(CORNER_STEPS) * steepest)
                    .map(|angle| flat.mm + corner.mm * angle.sin())
                    .chain([radius])
                    .collect()
            }
        };
        let axis = |height: f64| Point2 { x: 0.0, y: height };
        let top = height.mm.max(self.over(radius));
        let mut outline = vec![axis(0.0)];
        outline.extend(offs.into_iter().filter(|off| *off > 0.0).map(|off| Point2 { x: off, y: self.over(off) }));
        outline.extend([Point2 { x: radius, y: top }, axis(top)]);
        outline
    }
}

impl Sweep3 {
    /// The cutter carried the whole way of `course`.
    #[must_use]
    pub fn new(course: Course, cutter: CutterSwept) -> Sweep3 {
        let slant = match course {
            Course::Straight { from, to } => {
                let length = from.flat().distance(to.flat());
                let drop = (to.z - from.z).abs();
                let slants = cutter.bottom != Bottom::Flat && drop > tol::SAME_POINT.mm && length > tol::SAME_POINT.mm;
                if slants {
                    Slant::Straight { form: TouchForm::bare(cutter), slope: drop / length, length }
                } else {
                    Slant::Closed
                }
            }
            Course::Round(_) => Slant::Closed,
        };
        Sweep3 { course, cutter, upto: 1.0, slant }
    }

    /// The same sweep gone only `share` of the way, held from 0 to 1.
    #[must_use]
    pub fn upto(self, share: f64) -> Sweep3 {
        Sweep3 { upto: if share > 0.0 { share.min(1.0) } else { 0.0 }, ..self }
    }

    /// The lowest the tip of the cutter goes on the way, at one of its ends: no place under the sweep is cut deeper.
    #[must_use]
    pub(crate) fn lowest(&self) -> f64 {
        self.course.from().z.min(self.course.height(self.upto))
    }

    /// THE LOWEST THE BOTTOM OF THE CUTTER PASSES OVER `at`; `None` where the cutter never covers it.
    #[must_use]
    pub fn lowest_over(&self, at: Point2) -> Option<f64> {
        match self.course {
            Course::Straight { .. } => self.straight_pass(at).and_then(|pass| self.lowest_in(pass, at)),
            Course::Round(helix) => self.turned_lowest(helix, at),
        }
    }

    /// The box in the plane the cutter covers: the box of its way grown by its radius - of the whole turn for
    /// a turn gone a share.
    #[must_use]
    pub fn bounds(&self) -> Box2 {
        let way = match self.course {
            Course::Straight { from, .. } => Box2::of_points([from.flat(), self.course.at(self.upto).flat()]),
            Course::Round(helix) => Curve::Round(helix.round()).bounds(),
        };
        way.grown(self.cutter.radius)
    }

    /// THE RUNS OF X THE CUTTER MAY COVER ON THE LINE OF HEIGHT `y` of the plane: of a long slanted move only a band
    /// about it is tried and of a turn only its ring, not their whole boxes. None where it covers nothing.
    pub fn reaches_at(&self, y: f64) -> impl Iterator<Item = Reach> + use<> {
        let reaches = match self.course {
            Course::Straight { .. } => [self.band_at(y), None],
            Course::Round(helix) => self.ring_at(helix, y),
        };
        reaches.into_iter().flatten()
    }

    /// What a straight move covers on the line of height `y`: the outline of its band is two circles about its ends and
    /// the two sides between them, and the line leaves it on one of those either way. Read a hair wider than the
    /// cutter, so no rounding loses a cell; of a chord of 0.05 mm it is four fifths of
    /// its box.
    fn band_at(&self, y: f64) -> Option<Reach> {
        let radius = self.cutter.radius.mm + tol::SAME_POINT.mm;
        let axis = Segment2 { from: self.course.from().flat(), to: self.course.at(self.upto).flat() };
        let circle = |centre: Point2| {
            let off = y - centre.y;
            (off.abs() <= radius).then(|| {
                let half = (radius * radius - off * off).sqrt();
                Reach { from: centre.x - half, to: centre.x + half }
            })
        };
        let side = |out: Vec2| {
            let (low, high) = (axis.from + out * radius, axis.to + out * radius);
            let rise = high.y - low.y;
            let share = (y - low.y) / rise;
            // a side as good as level is met at its ends, within the circles
            let met = rise.abs() > tol::SAME_POINT.mm && (0.0..=1.0).contains(&share);
            let x = low.x + (high.x - low.x) * share;
            met.then_some(Reach { from: x, to: x })
        };
        let left = (axis.to - axis.from).unit().map(|way| way.get().left());
        let sides = left.into_iter().flat_map(|left| [side(left), side(left * -1.0)]);
        let met = [circle(axis.from), circle(axis.to)].into_iter().chain(sides).flatten();
        met.reduce(|all, one| Reach { from: all.from.min(one.from), to: all.to.max(one.to) })
    }

    /// The ring of a turn on the line of height `y`: its two sides where the line passes through the hole of the ring,
    /// one run elsewhere, each within the box of the turn.
    fn ring_at(&self, helix: Helix, y: f64) -> [Option<Reach>; 2] {
        let Box2::Spanned(span) = self.bounds() else { return [None; 2] };
        let round = helix.round();
        let radius = self.cutter.radius.mm;
        let off = y - round.centre.y;
        // half the chord of the circle of `about` about the centre on the line; `None` where the line passes it by
        let half = |about: f64| (about > off.abs()).then(|| (about * about - off * off).sqrt());
        let outer = round.radius + radius + tol::SAME_POINT.mm;
        let Some(outer) = half(outer).filter(|_| (span.min.y..=span.max.y).contains(&y)) else { return [None; 2] };
        let sides = match half(round.radius - radius - tol::SAME_POINT.mm) {
            Some(inner) => [Some(Reach { from: -outer, to: -inner }), Some(Reach { from: inner, to: outer })],
            None => [Some(Reach { from: -outer, to: outer }), None],
        };
        let held = |side: Reach| Reach {
            from: (round.centre.x + side.from).max(span.min.x),
            to: (round.centre.x + side.to).min(span.max.x),
        };
        sides.map(|side| side.map(held).filter(|side| side.from <= side.to))
    }

    /// The lowest the bottom stands over `at` within `pass`, as far as the move has gone. The bottom rises off the axis
    /// evenly or faster, so on a level move the lowest stands where the axis is nearest; on a sloping one between
    /// there and the lower end of the run, where the height over the point falls and then rises: on a straight move at
    /// the touch of its line on the form of the cutter ([`TouchForm::line_touch`]). On a turn it may fall again past
    /// that, as the axis goes away from the point ever slower: the ends of the run are read by themselves.
    fn lowest_in(&self, pass: Pass, at: Point2) -> Option<f64> {
        let run = met(pass.run, self.upto)?;
        let height =
            |share: f64| self.course.height(share) + self.cutter.over(self.course.at(share).flat().distance(at));
        let ends = height(run.from).min(height(run.to));
        if self.cutter.bottom == Bottom::Flat {
            return Some(ends);
        }
        let foot = pass.foot.clamp(run.from, run.to);
        let lowest = ends.min(height(foot));
        let drop = self.course.to().z - self.course.from().z;
        if drop.abs() <= tol::SAME_POINT.mm {
            return Some(lowest);
        }
        if let Slant::Straight { form, slope, length } = self.slant {
            let aside = self.course.at(pass.foot).flat().distance(at);
            let down = form.line_touch(Climb { aside, slope }) / length * -drop.signum();
            return Some(lowest.min(height((pass.foot + down).clamp(run.from, run.to))));
        }
        let side = if drop < 0.0 { Bracket { low: foot, high: run.to } } else { Bracket { low: run.from, high: foot } };
        let least = golden_least(side, LEAST_STEPS, |t| Tried { t, value: height(t), with: () });
        Some(lowest.min(least.value))
    }

    /// A straight move: the places of its line within the radius of `at` are one run about the foot of `at` on it. One
    /// straight down or up covers a point all the way or never.
    fn straight_pass(&self, at: Point2) -> Option<Pass> {
        let line = Segment2 { from: self.course.from().flat(), to: self.course.to().flat() };
        let length = line.from.distance(line.to);
        let radius = self.cutter.radius.mm;
        if length <= tol::SAME_POINT.mm {
            let covered = line.from.distance(at) <= radius;
            return covered.then_some(Pass { run: Span { from: 0.0, to: 1.0 }, foot: 0.0 });
        }
        let along = (at - line.from).dot(line.to - line.from) / length;
        let aside = line.line_distance(at);
        if aside > radius {
            return None;
        }
        let half = (radius * radius - aside * aside).sqrt();
        Some(Pass { run: Span { from: (along - half) / length, to: (along + half) / length }, foot: along / length })
    }

    /// A turn: the places of its circle within the radius of `at` are one run of angles about the direction of `at`
    /// from the centre - half a turn either way where the circle lies inside the cutter about `at`. The run may pass
    /// the start of the turn, so it is met with the move a whole turn either way too.
    fn turned_lowest(&self, helix: Helix, at: Point2) -> Option<f64> {
        let round = helix.round();
        let radius = self.cutter.radius.mm;
        let off = at.distance(round.centre);
        if (off - round.radius).abs() > radius {
            return None;
        }
        let turn = TAU / round.sweep.radians().abs();
        let half = if off + round.radius <= radius {
            turn / 2.0
        } else {
            let cosine = (round.radius * round.radius + off * off - radius * radius) / (2.0 * round.radius * off);
            cosine.clamp(-1.0, 1.0).acos() / TAU * turn
        };
        let middle = round.share_of(at);
        [middle - turn, middle, middle + turn]
            .into_iter()
            .filter_map(|foot| self.lowest_in(Pass { run: Span { from: foot - half, to: foot + half }, foot }, at))
            .reduce(f64::min)
    }
}

/// `run` met with the move from its start to the share `upto`; `None` where they share nothing.
fn met(run: Span, upto: f64) -> Option<Span> {
    let met = Span { from: run.from.max(0.0), to: run.to.min(upto) };
    (met.from <= met.to).then_some(met)
}
