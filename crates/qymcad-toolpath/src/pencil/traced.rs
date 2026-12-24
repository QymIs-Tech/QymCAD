//! The joints of a part followed: from a kink met by a row, step by step both ways along the joint it stands on, until
//! it ends, closes or comes to one followed already. The one job owned here: kinks -> lines, each joint once.
//!
//! A line begins only on a kink of the angle asked and goes on over kinks of half of it, so on a noisy mesh a joint is
//! one line and not the pieces its angle stands over the asked one in; and a lone sliver begins none longer than
//! itself.

use std::f64::consts::FRAC_PI_2;

use qymcad_curve2::Segment2;
use qymcad_curve2::arrange::BoxGrid;
use qymcad_math::{Box2, Length, Point2, Point3, Unit2, Vec2};
use qymcad_threads::Handed;
use qymcad_value::{CountRange, Stride, real, steps_of};

use super::kinks::{Kink, STEEP, Step};
use super::{Looking, PencilRefusal, Rows, wanted};

/// The share of the angle asked a line goes on over.
const GOES_ON: f64 = 0.5;

/// The share of the angle a row meets a joint of the angle asked at: a row at 45 deg to it, `cos 45`.
const ASLANT: f64 = 0.7;

/// How steep the way from the place `from` to `kink` is, either way, rad.
fn climb(from: Point3, kink: &Kink) -> f64 {
    Step { from, to: kink.at }.climb().abs()
}

/// How much a joint may turn up or down in a step with another arm to go on along, rad: 20 deg. Past it the arm that
/// keeps the climb is the joint: the floor goes on round the floor, and the drafted corner over it is met by itself.
const BENDS_UP: f64 = 0.35;

/// The share of its way the cutter may turn about its touch and still run on a face: on a sharp edge it turns by all of
/// it, on a plane by none, on a round of its own radius by half.
const ON_A_FACE: f64 = 0.5;

/// The most rows and the most places in a row: past any window the count of places read bounds first.
const MOST_ALONG: u32 = 100_000;

/// How many places the circle round a place is read at.
const ROUND: u32 = 24;

/// The most steps a joint is followed one way: 100 m by a cutter of 4 mm.
const MOST_STEPS: usize = 200_000;

/// How many steps ahead a joint is looked for where it is lost.
const MOST_GAP: u32 = 3;

/// A joint followed.
#[derive(Clone, Debug)]
pub(super) struct Joint {
    /// The kinks along it, their climbs told from its left to its right.
    pub(super) kinks: Vec<Kink>,
}

impl Joint {
    /// Run the other way.
    pub(super) fn turned(self) -> Joint {
        let other = |kink: Kink| Kink { before: -kink.after, after: -kink.before, ..kink };
        Joint { kinks: self.kinks.into_iter().rev().map(other).collect() }
    }

    /// Run the way its steeper face stands on the right.
    pub(super) fn steeper_on_the_right(self) -> Joint {
        // out from the joint the left face climbs by minus the climb before it
        let right: f64 = self.kinks.iter().map(|kink| kink.after + kink.before).sum();
        if right < 0.0 { self.turned() } else { self }
    }

    /// Whether it comes back to where it begins.
    fn closed(&self) -> bool {
        self.kinks.first().zip(self.kinks.last()).is_some_and(|(first, last)| first.at == last.at)
    }

    /// How long it is.
    fn length(&self) -> f64 {
        self.kinks
            .windows(2)
            .map(|pair| match pair {
                [from, to] => from.at.distance(to.at),
                _ => 0.0,
            })
            .sum()
    }
}

/// An end of a joint and the kink before it.
struct Ending {
    end: Kink,
    before: Kink,
}

/// The joints found so far.
struct Found {
    /// The places of them.
    taken: Near,
    joints: Vec<Joint>,
    /// The shortest kept.
    shortest: Length,
}

/// Places on a grid: whether one stands near another, asked of a hundred thousand.
pub(super) struct Near {
    within: Length,
    grid: BoxGrid<usize>,
    places: Vec<Point2>,
}

impl Near {
    /// Places asked about `within` of one another.
    pub(super) fn new(within: Length) -> Near {
        Near { within, grid: BoxGrid::new(within), places: Vec::new() }
    }

    /// `at` put in.
    pub(super) fn put(&mut self, at: Point2) {
        self.grid.put(self.places.len(), Box2::of_points([at]));
        self.places.push(at);
    }

    /// How far the nearest place stands from `at`, of those within the distance.
    pub(super) fn nearest(&self, at: Point2) -> Option<f64> {
        let near = self.grid.near(Box2::of_points([at]).grown(self.within));
        let far = near.into_iter().filter_map(|place| self.places.get(place)).map(|place| place.distance(at));
        far.filter(|far| *far <= self.within.mm).min_by(f64::total_cmp)
    }
}

/// A side of a kink, seen from above.
#[derive(Clone, Copy)]
struct Beside {
    at: Point2,
    /// Out from the kink, of length one.
    out: Vec2,
}

/// How far off a kink the cutter touches one face alone, in tolerances.
const OFF_THE_KINK: f64 = 2.0;

/// How a joint was followed one way.
struct Followed {
    kinks: Vec<Kink>,
    end: End,
}

/// Why it was followed no farther.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum End {
    /// It ends, or comes to another.
    Open,
    /// It came back to where it began.
    Closed,
}

/// Where a joint is followed from, and the way.
#[derive(Clone, Copy)]
pub(super) struct Heading {
    at: Point2,
    way: Unit2,
}

impl Looking<'_> {
    /// The kinks the rows of the grid `of` meet, along X and along Y, the sharpest first.
    ///
    /// # Errors
    ///
    /// [`PencilRefusal::Stopped`] once `stopped`, asked at every row, says so.
    pub(super) fn seeds(&self, of: Rows, stopped: &dyn Fn() -> bool) -> Result<Vec<Kink>, PencilRefusal> {
        let Rows { window, apart } = of;
        let range = CountRange { min: 1, max: MOST_ALONG };
        let count = |span: f64| steps_of(Stride { span, step: apart }, range).unwrap_or(1);
        // off the round numbers parts are drawn at, so few faces stand along a row
        let shift = apart * 0.381_966;
        let along = |count: u32| (0..=count).map(move |place| f64::from(place) * apart - shift);
        let size = window.max - window.min;
        let (columns, rows) = (count(size.x) + 1, count(size.y) + 1);
        let across = along(rows).map(|y| along(columns).map(|x| window.min + Vec2 { x, y }).collect());
        let up = along(columns).map(|x| along(rows).map(|y| window.min + Vec2 { x, y }).collect());
        let lines: Vec<Vec<Point2>> = across.chain(up).collect();
        let met = self
            .over
            .surface()
            .abreast(&lines, Handed::OneByOne, stopped, |line| self.kinks(line, self.joint * ASLANT));
        let mut out: Vec<Kink> = met.ok_or(PencilRefusal::Stopped)?.into_iter().flatten().collect();
        out.sort_by(|one, other| other.turn().total_cmp(&one.turn()));
        Ok(out)
    }

    /// THE JOINTS THE KINKS `seeds` STAND ON, each once, those of `shortest` and longer; the sharpest first.
    ///
    /// # Errors
    ///
    /// [`PencilRefusal::Stopped`] once `stopped`, asked at every kink a joint may begin on, says so.
    pub(super) fn traced(
        &self,
        seeds: Vec<Kink>,
        shortest: Length,
        stopped: &dyn Fn() -> bool,
    ) -> Result<Vec<Joint>, PencilRefusal> {
        let mut found = Found { taken: Near::new(Length::mm(self.step)), joints: Vec::new(), shortest };
        // the lines of floors first: one of a corner over a floor ends on it, and would cut the floor in two
        let mut steep = Vec::new();
        for seed in seeds {
            if found.taken.nearest(seed.at.flat()).is_none() {
                wanted(stopped)?;
                match self.least_climb(seed) {
                    Some(climb) if climb < BENDS_UP => self.joint_put(seed, &mut found),
                    Some(_) => steep.push(seed),
                    None => {}
                }
            }
        }
        for seed in steep {
            if found.taken.nearest(seed.at.flat()).is_none() {
                wanted(stopped)?;
                self.joint_put(seed, &mut found);
            }
        }
        Ok(self.met(&found.joints))
    }

    /// The least climb of the arms that go from `seed`; `None` for none.
    fn least_climb(&self, seed: Kink) -> Option<f64> {
        self.round(seed.at.flat()).iter().map(|kink| climb(seed.at, kink)).min_by(f64::total_cmp)
    }

    /// The joint of `seed` put among `found`.
    fn joint_put(&self, seed: Kink, found: &mut Found) {
        let Some(joint) = self.joint_of(seed, &found.taken) else { return };
        // a gap gone over is of the joint too: a kink met in it begins no other
        let along = joint.kinks.windows(2).filter_map(|pair| match pair {
            [from, to] => Some(Segment2 { from: from.at.flat(), to: to.at.flat() }),
            _ => None,
        });
        for Segment2 { from, to } in along {
            for place in 0..=MOST_GAP {
                found.taken.put(from.lerp(to, f64::from(place) / f64::from(MOST_GAP)));
            }
        }
        if joint.kinks.len() > 1 && joint.length() >= found.shortest.mm {
            found.joints.push(joint);
        }
    }

    /// `joints` with every end that stands within two steps of another run on to the nearest place of it, so nothing is
    /// left between the two.
    fn met(&self, joints: &[Joint]) -> Vec<Joint> {
        let near = |place: usize, ends: Option<Ending>| {
            let Ending { end, before } = ends?;
            let on = (end.at.flat() - before.at.flat()).unit()?.get();
            let others = joints.iter().enumerate().filter(|(other, _)| *other != place);
            let ahead = |kink: &&Kink| (kink.at.flat() - end.at.flat()).unit().is_some_and(|to| to.get().dot(on) > 0.3);
            let kinks = others.flat_map(|(_, joint)| &joint.kinks).filter(ahead);
            let far = |kink: &Kink| kink.at.flat().distance(end.at.flat());
            let nearest = kinks.min_by(|one, other| far(one).total_cmp(&far(other)))?;
            (far(nearest) <= 2.0 * self.step && far(nearest) > self.over.tolerance().mm).then_some(*nearest)
        };
        let run_on = |place: usize, joint: &Joint| {
            if joint.closed() {
                return joint.clone();
            }
            let ending = |end: Option<&Kink>, before: Option<&Kink>| Some(Ending { end: *end?, before: *before? });
            let count = joint.kinks.len();
            let before = near(place, ending(joint.kinks.first(), joint.kinks.get(1)));
            let after = near(place, ending(joint.kinks.last(), joint.kinks.get(count.saturating_sub(2))));
            Joint { kinks: before.into_iter().chain(joint.kinks.iter().copied()).chain(after).collect() }
        };
        joints.iter().enumerate().map(|(place, joint)| run_on(place, joint)).collect()
    }

    /// The joint `seed` stands on, off those `taken`; `None` where across it the angle is not the one asked: the seed
    /// was a noise, or a joint met aslant.
    fn joint_of(&self, seed: Kink, taken: &Near) -> Option<Joint> {
        let at = seed.at.flat();
        // the corner of a pocket is a line of its own, not the way on from its floor
        let every = self.round(at);
        let least = every.iter().map(|kink| climb(seed.at, kink)).fold(FRAC_PI_2, f64::min);
        let round: Vec<Kink> = every.into_iter().filter(|kink| climb(seed.at, kink) <= least + BENDS_UP).collect();
        let sharpest = round.iter().max_by(|one, other| one.turn().total_cmp(&other.turn()))?;
        let way = (sharpest.at.flat() - at).unit()?;
        let first = self.across(Heading { at, way })?;
        if first.turn() < self.joint || self.faces_meet(&first, way.left().get()) < self.joint {
            return None;
        }
        let forth = self.follow(Heading { at: first.at.flat(), way }, climb(seed.at, sharpest), taken);
        let mut kinks = vec![first];
        kinks.extend(forth.kinks);
        if forth.end == End::Closed {
            kinks.push(first);
            return Some(Joint { kinks });
        }
        // the other way: of the kinks round the seed the one most opposite, if the joint does not end there
        let away = |kink: &Kink| (kink.at.flat() - at).unit().map_or(1.0, |to| to.get().dot(way.get()));
        let back = round.iter().min_by(|one, other| away(one).total_cmp(&away(other))).filter(|kink| away(kink) < 0.5);
        if let Some(kink) = back
            && let Some(way) = (kink.at.flat() - at).unit()
        {
            let back = self.follow(Heading { at: first.at.flat(), way }, climb(seed.at, kink), taken);
            let mut whole = Joint { kinks: back.kinks }.turned().kinks;
            whole.extend(kinks);
            kinks = whole;
        }
        Some(Joint { kinks })
    }

    /// The kinks on the circle of a step round `at`, none twice.
    fn round(&self, at: Point2) -> Vec<Kink> {
        let count = usize::try_from(ROUND).unwrap_or(1);
        // three places over the start, so a kink at it has its two neighbours
        let places: Vec<Point2> = (0..ROUND + 3)
            .map(|place| core::f64::consts::TAU * f64::from(place) / real(count))
            .map(|turn| at + Vec2 { x: turn.cos(), y: turn.sin() } * self.step)
            .collect();
        self.kinks(&places, self.joint * GOES_ON)
    }

    /// The kink on the line square to `heading` through its place, the nearest to it, a step to each side; its climbs
    /// from the left of the heading to the right.
    pub(super) fn across(&self, heading: Heading) -> Option<Kink> {
        let left = heading.way.left().get();
        let places: Vec<Point2> =
            (-6..=6).map(|place| heading.at - left * (self.step * f64::from(place) / 5.0)).collect();
        let kinks = self.kinks(&places, self.joint * GOES_ON);
        let far = |kink: &Kink| kink.at.flat().distance(heading.at);
        let nearest = kinks.into_iter().min_by(|one, other| far(one).total_cmp(&far(other)))?;
        // past the edge of the part the cutter still rolls over its rim, and the line would go on down it
        if !self.under.holds(nearest.at.flat()) {
            return None;
        }
        let side = |out: Vec2| self.on_a_face(Beside { at: nearest.at.flat(), out });
        (self.faces_meet(&nearest, left) >= self.joint * GOES_ON && (side(left) || side(left * -1.0)))
            .then_some(nearest)
    }

    /// The angle between the ways the two faces touched beside `kink` face, rad, `left` the way across its joint. The
    /// climbs do not tell it: over a steep wall the facets of a round face turn the way the tip climbs across them by
    /// many times the angle they meet at.
    fn faces_meet(&self, kink: &Kink, left: Vec2) -> f64 {
        if kink.at_a_wall() {
            return FRAC_PI_2;
        }
        let off = left * (OFF_THE_KINK * self.over.tolerance().mm);
        let faces = |at: Point2| self.over.rest(at).map(|rest| rest.normal.get());
        let met = faces(kink.at.flat() + off).zip(faces(kink.at.flat() - off));
        met.map_or(0.0, |(one, other)| one.cross(other).length().atan2(one.dot(other)))
    }

    /// Whether the cutter gone aside from a kink runs along a face of the part, and not over an edge of it: over two
    /// edges at once - a slot narrower than the cutter, the corner of the rim of a pocket - there is no joint.
    fn on_a_face(&self, beside: Beside) -> bool {
        let off = OFF_THE_KINK * self.over.tolerance().mm;
        let rest = |far: f64| self.over.rest(beside.at + beside.out * far);
        let (Some(near), Some(far)) = (rest(off), rest(off + self.step)) else { return false };
        let turned = (far.normal.get() - near.normal.get()).length();
        turned * self.radius < self.step * ON_A_FACE
    }

    /// THE JOINT FOLLOWED from `heading`, where it climbs by `climbs` rad: a step ahead, and across there for the kink;
    /// where there is none, round for the one a joint turns to, then a step or two more over a gap. Until none is
    /// found, a joint of `taken` is come to, or this one comes back to where it began.
    fn follow(&self, heading: Heading, climbs: f64, taken: &Near) -> Followed {
        let start = heading.at;
        let mut own = Near::new(Length::mm(self.step * 0.5));
        let mut kinks: Vec<Kink> = Vec::new();
        let mut from = heading;
        let mut climbs = climbs;
        let Some(mut last) = self.over.height(start).map(|z| Point3::at(start, z)) else {
            return Followed { kinks, end: End::Open };
        };
        while kinks.len() < MOST_STEPS {
            // from a place that climbs less no arm up a wall; the climb of the line so far is that of its last step
            // the foot of a wall goes on along the foot round the corner of a pocket; the corner is a line of its own
            let arm = |next: &Kink| climbs >= STEEP || climb(last, next) < STEEP;
            let keeps = |next: &Kink| (climb(last, next) - climbs).abs() < BENDS_UP;
            let ahead = self.ahead(from).filter(arm);
            let ahead = match ahead {
                Some(bent) if !keeps(&bent) => {
                    let kept = self.turned_to(from, &keeps);
                    if kept.is_none() && self.forks(from) {
                        // down a corner onto a floor: the line of the floor goes both ways from there, and is its own
                        return Followed { kinks, end: End::Open };
                    }
                    kept.or(Some(bent))
                }
                ahead => ahead,
            };
            let Some(next) = ahead.or_else(|| self.turned_to(from, &arm)).or_else(|| self.past_gap(from).filter(arm))
            else {
                return Followed { kinks, end: End::Open };
            };
            let at = next.at.flat();
            let Some(way) = (at - from.at).unit() else { return Followed { kinks, end: End::Open } };
            if kinks.len() > 2 && at.distance(start) < self.step {
                return Followed { kinks, end: End::Closed };
            }
            if own.nearest(at).is_some() {
                return Followed { kinks, end: End::Open };
            }
            kinks.push(next);
            if taken.nearest(at).is_some() {
                // it runs up to the other joint, so no corner stays between the two
                return Followed { kinks, end: End::Open };
            }
            own.put(at);
            climbs = climb(last, &next);
            last = next.at;
            from = Heading { at, way };
        }
        Followed { kinks, end: End::Open }
    }

    /// Whether two arms or more go on from `from`, not back.
    fn forks(&self, from: Heading) -> bool {
        let on = |kink: &Kink| (kink.at.flat() - from.at).unit().is_some_and(|to| to.get().dot(from.way.get()) > -0.5);
        self.round(from.at).iter().filter(|kink| on(kink)).count() > 1
    }

    /// The kink a step ahead of `from`; nothing that turns back.
    fn ahead(&self, from: Heading) -> Option<Kink> {
        let guess = Heading { at: from.at + from.way.get() * self.step, ..from };
        self.across(guess).filter(|next| next.at.flat().distance(from.at) > self.step * 0.3)
    }

    /// The kink a joint turns to at `from`, sharper than ahead: on the circle round it, not back.
    fn turned_to(&self, from: Heading, arm: &dyn Fn(&Kink) -> bool) -> Option<Kink> {
        let along = |kink: &Kink| (kink.at.flat() - from.at).unit().map_or(-1.0, |to| to.get().dot(from.way.get()));
        let round = self.round(from.at).into_iter().filter(|kink| along(kink) > -0.3 && arm(kink));
        let nearest = round.max_by(|one, other| along(one).total_cmp(&along(other)))?;
        // its climbs are told round the circle; told again across the way to it
        let way = (nearest.at.flat() - from.at).unit()?;
        self.across(Heading { at: nearest.at.flat(), way })
    }

    /// The kink past a gap in the joint ahead of `from`.
    fn past_gap(&self, from: Heading) -> Option<Kink> {
        (2..=MOST_GAP).find_map(|steps| {
            let at = from.at + from.way.get() * (self.step * f64::from(steps));
            self.across(Heading { at, ..from }).filter(|next| {
                let to = next.at.flat() - from.at;
                to.unit().is_some_and(|to| to.get().dot(from.way.get()) > 0.9)
            })
        })
    }

    /// The kink across the straight way `step` between two places of a joint, at its middle: where a joint that bends
    /// runs.
    pub(super) fn between(&self, step: Step) -> Option<Kink> {
        let Step { from, to } = step;
        let way = (to.flat() - from.flat()).unit()?;
        self.across(Heading { at: from.flat().lerp(to.flat(), 0.5), way })
    }
}
