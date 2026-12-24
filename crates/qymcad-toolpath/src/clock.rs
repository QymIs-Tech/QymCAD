//! A path against the clock: how long every move of it takes, and where the cutter stands at a time. The one job owned
//! here: the time of the work, one number wherever it is shown. It is the programmed time: a machine that slows down at
//! corners takes longer.

use qymcad_math::Point3;

use crate::course::Course;
use crate::spelt::CycleMove;
use crate::{AxisFeeds, DrillCycle, Feed, FeedTable, Motion, Toolpath};

/// HOW LONG A CHANGE OF THE CUTTER TAKES on a machine, seconds, finite and above zero: from the last cut of one tool to
/// the first of the next, as the maker of the machine or the person states it. Made only by [`ChangeSeconds::new`].
#[derive(Clone, Copy, Debug, PartialEq, PartialOrd)]
pub struct ChangeSeconds(f64);

impl ChangeSeconds {
    /// `seconds` of a change; `None` unless finite and above zero.
    #[must_use]
    pub fn new(seconds: f64) -> Option<ChangeSeconds> {
        (seconds.is_finite() && seconds > 0.0).then_some(ChangeSeconds(seconds))
    }

    /// The seconds.
    #[must_use]
    pub fn get(self) -> f64 {
        self.0
    }
}

/// What a stretch of time is spent on.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Spent {
    /// Through the air as fast as the machine goes.
    Air,
    /// At a feed.
    Feed,
    /// Standing: a pause at the bottom of a hole.
    Pause,
}

/// One stretch of the work: a move, or a pause where the cutter stands.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Stretch {
    /// The way the cutter goes; its two ends one place for a pause.
    pub course: Course,
    /// What the time is spent on.
    pub spent: Spent,
    /// When it starts, seconds from the start of the path, or of the work it is laid in ([`Clocked::starting`]).
    pub start: f64,
    /// How long it takes, seconds.
    pub takes: f64,
}

/// A PATH AGAINST THE CLOCK: its stretches in order, each from where and when the one before ended.
#[derive(Clone, Debug, PartialEq)]
pub struct Clocked {
    stretches: Vec<Stretch>,
}

/// A place in time on a path.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Moment {
    /// The index of the stretch it falls in.
    pub stretch: usize,
    /// How far along that stretch, from 0 to 1.
    pub share: f64,
}

/// Writes the stretches one after another.
struct Clock {
    rates: AxisFeeds,
    stretches: Vec<Stretch>,
    now: f64,
}

impl Clock {
    fn new(rates: AxisFeeds) -> Clock {
        Clock { rates, stretches: Vec::new(), now: 0.0 }
    }

    fn push(&mut self, course: Course, spent: Spent, takes: f64) {
        self.stretches.push(Stretch { course, spent, start: self.now, takes });
        self.now += takes;
    }

    fn fed(&mut self, course: Course, feed: Feed) {
        self.push(course, Spent::Feed, seconds(course.length(), feed));
    }

    /// Through the air: every axis goes at its own rate, so the one that takes longest ends the move.
    fn flown(&mut self, course: Course) {
        let way = course.to() - course.from();
        let across = seconds(way.x.abs().max(way.y.abs()), self.rates.xy);
        self.push(course, Spent::Air, across.max(seconds(way.z.abs(), self.rates.z)));
    }

    /// Through the air along `course`; nothing for one that stays at one place.
    fn flown_on(&mut self, course: Course) {
        if course.length() > 0.0 {
            self.flown(course);
        }
    }

    fn finish(self) -> Clocked {
        Clocked { stretches: self.stretches }
    }
}

/// How long `length` mm take at `feed`, seconds.
fn seconds(length: f64, feed: Feed) -> f64 {
    length / feed.mm_per_min() * 60.0
}

impl Toolpath {
    /// THE PATH AGAINST THE CLOCK of a machine that flies at `rates`. The first move, from where nobody knows, takes no
    /// time: the path is timed from where it first stands.
    #[must_use]
    pub fn clocked(&self, rates: AxisFeeds) -> Clocked {
        let mut clock = Clock::new(rates);
        for leg in self.legs() {
            let Some(course) = leg.course() else { continue };
            match leg.step.motion() {
                Motion::Rapid { .. } => clock.flown(course),
                Motion::Line { feed, .. } | Motion::Arc { feed, .. } => clock.fed(course, self.feeds().feed(*feed)),
            }
        }
        clock.finish()
    }
}

impl DrillCycle {
    /// DRILLING CYCLES AGAINST THE CLOCK, one after another as the program runs them, every one spelt out
    /// ([`DrillCycle::spelt_out`]) with its pauses, at `feeds`; from over the first hole.
    #[must_use]
    pub fn clocked<'a>(
        cycles: impl IntoIterator<Item = &'a DrillCycle>,
        feeds: FeedTable,
        rates: AxisFeeds,
    ) -> Clocked {
        let mut clock = Clock::new(rates);
        let mut stands: Option<Point3> = None;
        for cycle in cycles {
            let feed = feeds.feed(cycle.spec().feed);
            for step in cycle.spelt_out() {
                match step {
                    CycleMove::Across { to } | CycleMove::Rapid { to } => {
                        if let Some(from) = stands.replace(to) {
                            clock.flown(Course::Straight { from, to });
                        }
                    }
                    CycleMove::Feed { to } | CycleMove::FeedOut { to } => {
                        if let Some(from) = stands.replace(to) {
                            clock.fed(Course::Straight { from, to }, feed);
                        }
                    }
                    CycleMove::Spindle { .. } => {}
                    CycleMove::Dwell { dwell } => {
                        if let Some(at) = stands {
                            clock.push(Course::Straight { from: at, to: at }, Spent::Pause, dwell.time().as_secs_f64());
                        }
                    }
                }
            }
        }
        clock.finish()
    }
}

/// The way from a path to the next one.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PathLink {
    /// Where the path before it ends.
    pub from: Point3,
    /// How fast the machine flies.
    pub rates: AxisFeeds,
    /// How long the cutter is changed before the next path; `None` for the same cutter, or a time nobody told.
    pub change: Option<ChangeSeconds>,
}

impl Clocked {
    /// THE PATH WITH THE WAY TO IT PUT BEFORE IT: from where the path before it ends straight up to the higher of that
    /// place and of its own first one, the cutter changed there, then across at that height and down to its first
    /// place, all through the air. A path of no stretch has no place to go to and stays as it is.
    #[must_use]
    pub fn led_by(self, link: PathLink) -> Clocked {
        let PathLink { from, rates, change } = link;
        let Some(first) = self.stretches.first().map(|one| one.course.from()) else { return self };
        let height = from.z.max(first.z);
        let up = Point3 { z: height, ..from };
        let over = Point3 { z: height, ..first };
        let mut clock = Clock::new(rates);
        clock.flown_on(Course::Straight { from, to: up });
        if let Some(change) = change {
            clock.push(Course::Straight { from: up, to: up }, Spent::Pause, change.get());
        }
        clock.flown_on(Course::Straight { from: up, to: over });
        clock.flown_on(Course::Straight { from: over, to: first });
        let led = clock.now;
        let mut stretches = self.starting(led).stretches;
        stretches.splice(..0, clock.stretches);
        Clocked { stretches }
    }

    /// The stretches, in order.
    #[must_use]
    pub fn stretches(&self) -> &[Stretch] {
        &self.stretches
    }

    /// The same path laid in a longer work, `start` seconds from its start: every stretch later by as much.
    #[must_use]
    pub fn starting(self, start: f64) -> Clocked {
        let later = |one: Stretch| Stretch { start: one.start + start, ..one };
        Clocked { stretches: self.stretches.into_iter().map(later).collect() }
    }

    /// The same path `by` mm higher in as much time: a path laid from one zero, run in the axes of another.
    #[must_use]
    pub fn raised(self, by: f64) -> Clocked {
        let higher = |one: Stretch| Stretch { course: one.course.raised(by), ..one };
        Clocked { stretches: self.stretches.into_iter().map(higher).collect() }
    }

    /// HOW LONG THE PATH TAKES, seconds.
    #[must_use]
    pub fn total(&self) -> f64 {
        self.stretches.iter().map(|one| one.takes).sum()
    }

    /// WHERE THE WORK STANDS at `time`: on the last stretch started by then, the start of the path before it, its end
    /// past it. `None` for a path of no stretch.
    #[must_use]
    pub fn at(&self, time: f64) -> Option<Moment> {
        self.stretches.first()?;
        let stretch = self.stretches.partition_point(|one| one.start <= time).saturating_sub(1);
        let one = self.stretches.get(stretch)?;
        let share = if one.takes > 0.0 { ((time - one.start) / one.takes).clamp(0.0, 1.0) } else { 1.0 };
        Some(Moment { stretch, share })
    }
}
