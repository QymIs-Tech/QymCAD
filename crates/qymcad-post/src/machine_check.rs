//! THE PROGRAM HELD AGAINST THE MACHINE before it is written: the path no longer along an axis than the axis travels,
//! every speed of the spindle within its range, every feed no faster than the machine feeds, every tool number within
//! the pockets of its changer. What the profile does not know is not checked. The one job owned here: whether a
//! program fits the machine it is written for, and why not, in words.

use qymcad_math::{Box3, Length};
use qymcad_phrase::{Arg, Measure, Phrase, Precision, Said, Tone, key};
use qymcad_toolpath::{Feed, FeedTable, Program, Spindle, SpindleSpeed, Step};

use crate::emit::Axis;
use crate::machine::{AxisRates, Machine, RpmRange, SpindleRange, ToolChange, Travels};

/// What a program is held against the machine with.
#[derive(Clone, Copy, Debug)]
pub struct MachineCheck<'a> {
    /// The program.
    pub program: &'a Program,
    /// The box of every point of its path, cycles spelt out: measured by the caller from the points the view draws
    /// (`qymcad_cam::PathOf::drawn`), the one door of the points of a path.
    pub reach: Box3,
}

/// Why a program does not fit its machine.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum MachineRefusal {
    /// The path runs further along an axis than the axis travels.
    PathPastTravel {
        /// The axis.
        axis: Axis,
        /// How far the path runs along it.
        path: Length,
        /// How far it travels.
        travel: Length,
    },
    /// A speed of the spindle outside its range.
    SpeedPastSpindle {
        /// The speed asked.
        speed: SpindleSpeed,
        /// The range of the spindle.
        range: RpmRange,
    },
    /// A feed faster than the machine feeds along the way it runs: a cut along XY, a plunge and a drilling down Z.
    FeedPastMachine {
        /// The way it runs: Z for a plunge and a drilling, X for a cut along XY.
        axis: Axis,
        /// The feed asked.
        feed: Feed,
        /// The fastest the machine feeds along that way.
        most: Feed,
    },
    /// A tool number past the pockets of the changer.
    ToolPastPockets {
        /// The number.
        number: u32,
        /// The pockets.
        pockets: u16,
    },
}

impl Said for MachineRefusal {
    fn phrase(&self) -> Phrase {
        match self {
            MachineRefusal::PathPastTravel { axis, path, travel } => Phrase::new(key!("cam-path-past-travel"))
                .with("axis", Arg::Text(axis.letter().to_owned()))
                .with("path", Arg::length(path.mm))
                .with("travel", Arg::length(travel.mm)),
            MachineRefusal::SpeedPastSpindle { speed, range } => Phrase::new(key!("cam-speed-past-spindle"))
                .with("speed", whole(speed.rpm()))
                .with("min", whole(range.min().rpm()))
                .with("max", whole(range.max().rpm())),
            MachineRefusal::FeedPastMachine { axis, feed, most } => Phrase::new(key!("cam-feed-past-machine"))
                .with("way", Arg::Text(way(*axis).to_owned()))
                .with("feed", whole(feed.mm_per_min()))
                .with("most", whole(most.mm_per_min())),
            MachineRefusal::ToolPastPockets { number, pockets } => Phrase::new(key!("cam-tool-past-pockets"))
                .with("number", Arg::count(*number))
                .with("pockets", Arg::count(*pockets)),
        }
    }

    fn tone(&self) -> Tone {
        match self {
            MachineRefusal::PathPastTravel { .. }
            | MachineRefusal::SpeedPastSpindle { .. }
            | MachineRefusal::FeedPastMachine { .. }
            | MachineRefusal::ToolPastPockets { .. } => Tone::Refusal,
        }
    }
}

/// The way a feed runs, as its message names it: XY for a cut, Z for a plunge.
fn way(axis: Axis) -> &'static str {
    match axis {
        Axis::X | Axis::Y => "XY",
        Axis::Z => "Z",
    }
}

/// A rate or a speed as the whole number a person reads it by.
fn whole(value: f64) -> Arg {
    Arg::Number(Measure { value, precision: Precision::Whole })
}

impl Machine {
    /// THE FIRST WAY `check` DOES NOT FIT THE MACHINE, or `None`: its path along each axis, then every step of its
    /// program in order. What the profile does not know is taken to fit.
    #[must_use]
    pub fn refused(&self, check: &MachineCheck<'_>) -> Option<MachineRefusal> {
        if let Some(refusal) = self.past_travel(check.reach) {
            return Some(refusal);
        }
        // the feeds in force: a drilling names one of them
        let mut feeds = None;
        check.program.steps().iter().find_map(|step| {
            if let Step::Feeds(table) = step {
                feeds = Some(*table);
            }
            self.step_refused(step, feeds)
        })
    }

    /// The first axis the path runs further along than it travels.
    fn past_travel(&self, reach: Box3) -> Option<MachineRefusal> {
        let (Travels::Known(travels), Box3::Spanned(span)) = (self.travels(), reach) else { return None };
        let size = span.max - span.min;
        let along = |axis, path, travel| MachineRefusal::PathPastTravel { axis, path: Length::mm(path), travel };
        [along(Axis::X, size.x, travels.x()), along(Axis::Y, size.y, travels.y()), along(Axis::Z, size.z, travels.z())]
            .into_iter()
            .find(|refusal| match refusal {
                MachineRefusal::PathPastTravel { path, travel, .. } => {
                    path.mm > travel.mm + qymcad_math::tol::SAME_POINT.mm
                }
                MachineRefusal::SpeedPastSpindle { .. }
                | MachineRefusal::FeedPastMachine { .. }
                | MachineRefusal::ToolPastPockets { .. } => false,
            })
    }

    /// Why `step` does not fit the machine, if it does not; `feeds` the feeds in force.
    fn step_refused(&self, step: &Step, feeds: Option<FeedTable>) -> Option<MachineRefusal> {
        match step {
            Step::Spindle(Spindle::On { speed, .. }) => match self.spindle() {
                SpindleRange::Range(range) if speed.rpm() < range.min().rpm() || speed.rpm() > range.max().rpm() => {
                    Some(MachineRefusal::SpeedPastSpindle { speed: *speed, range })
                }
                SpindleRange::Range(_) | SpindleRange::Unknown => None,
            },
            Step::Feeds(table) => match self.feed_most() {
                AxisRates::Known(most) => {
                    faster(MachineRefusal::FeedPastMachine { axis: Axis::X, feed: table.cut, most: most.xy }).or_else(
                        || faster(MachineRefusal::FeedPastMachine { axis: Axis::Z, feed: table.plunge, most: most.z }),
                    )
                }
                AxisRates::Unknown => None,
            },
            // a drilling runs down Z at the feed it names, whichever of the table that is
            Step::Drill(cycle) => match (self.feed_most(), feeds) {
                (AxisRates::Known(most), Some(table)) => faster(MachineRefusal::FeedPastMachine {
                    axis: Axis::Z,
                    feed: table.feed(cycle.spec().feed),
                    most: most.z,
                }),
                (AxisRates::Known(_) | AxisRates::Unknown, _) => None,
            },
            Step::ToolChange(change) => match self.tool_change() {
                ToolChange::Changer { pockets } if change.number.get() > u32::from(pockets.get()) => {
                    Some(MachineRefusal::ToolPastPockets { number: change.number.get(), pockets: pockets.get() })
                }
                ToolChange::Changer { .. } | ToolChange::ByHand => None,
            },
            Step::Spindle(Spindle::Off) | Step::Note(_) | Step::Coolant(_) | Step::Dwell(_) | Step::Move(_) => None,
        }
    }
}

/// The feed `asked` refused when it is faster than the most the machine feeds that way.
fn faster(asked: MachineRefusal) -> Option<MachineRefusal> {
    match asked {
        MachineRefusal::FeedPastMachine { feed, most, .. } => (feed.mm_per_min() > most.mm_per_min()).then_some(asked),
        MachineRefusal::PathPastTravel { .. }
        | MachineRefusal::SpeedPastSpindle { .. }
        | MachineRefusal::ToolPastPockets { .. } => None,
    }
}
