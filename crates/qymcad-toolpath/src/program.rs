//! The program a post writes into one file: the toolpaths of the operations and the steps around them - notes, tool
//! changes, the spindle, the coolant, the feeds, dwells and drilling cycles - in the order the machine runs them.
//!
//! The program holds what the machine is to do, not how a controller is told: whether a drilling cycle is written as
//! `G81`/`G83` or spelled out in `G0` and `G1`, how a note is marked, what a tool change says, is the post's. The
//! writer holds the state of the machine as the steps run, so a program that cuts with no tool in the spindle or with
//! the spindle stopped is never made.

use std::time::Duration;

use qymcad_curve2::thread::Hand;
use qymcad_math::{Length, Point2};
use qymcad_phrase::DisplayName;

use crate::compensation::{CompSide, ToldStep};
use crate::input::{Cut, passes, positive};
use crate::{FeedRef, FeedTable, InputRefusal, Move, SpindleSpeed, ToolDiameter, ToolNumber, Toolpath};

/// A tool put into the spindle.
#[derive(Clone, Debug, PartialEq)]
pub struct ToolChange {
    /// The number the controller knows it by.
    pub number: ToolNumber,
    /// What the machinist reads about it: the person's name of the tool, or one the program made from its sizes.
    pub about: DisplayName,
    /// Its cutting diameter.
    pub diameter: ToolDiameter,
}

/// The way the spindle turns, seen from above the tool looking down its axis. Kept by an operation in the document.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
pub enum SpindleTurn {
    /// Clockwise (`M3`): the turn of a right-hand cutter.
    #[default]
    Clockwise,
    /// Counter-clockwise (`M4`).
    CounterClockwise,
}

/// The spindle.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Spindle {
    /// Turning at a speed, a way.
    On {
        /// The speed.
        speed: SpindleSpeed,
        /// The way it turns.
        turn: SpindleTurn,
    },
    /// Stopped.
    Off,
}

/// The coolant. Kept by an operation in the document.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
pub enum Coolant {
    /// No coolant.
    #[default]
    Off,
    /// A flood of liquid.
    Flood,
    /// A mist.
    Mist,
}

/// A pause of the machine with the spindle as it is. Made only by [`Dwell::new`]: never of no time.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Dwell {
    time: Duration,
}

impl Dwell {
    /// A pause of `time`.
    ///
    /// # Errors
    ///
    /// [`InputRefusal::DwellZero`] for no time.
    pub fn new(time: Duration) -> Result<Dwell, InputRefusal> {
        if time.is_zero() { Err(InputRefusal::DwellZero) } else { Ok(Dwell { time }) }
    }

    /// How long the machine pauses.
    #[must_use]
    pub fn time(self) -> Duration {
        self.time
    }
}

/// How a drilling cycle goes down a hole.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Peck {
    /// In one stroke to the bottom, out at a rapid (`G81`).
    Whole,
    /// In one stroke to the bottom, a pause there to clean the floor, out at a rapid (`G82`).
    WholeDwell {
        /// The pause at the bottom.
        dwell: Dwell,
    },
    /// In pecks of `step`, out to the retract plane after each to clear the chips (`G83`).
    Steps {
        /// How deep each peck goes below the one before.
        step: Length,
    },
    /// In pecks of `step`, backing off a little after each to break the chip, out only at the bottom (`G73`).
    ChipBreak {
        /// How deep each peck goes below the one before.
        step: Length,
    },
    /// A tap: down at one pitch a turn, the spindle turned back at the bottom, out at the same feed, the spindle turned
    /// on again (`G84` right-hand, `G74` left-hand).
    Tapped {
        /// The hand of the tap.
        hand: Hand,
    },
    /// A reamer, a boring bar: down at the feed, a pause at the bottom where asked, out at the feed (`G85`, `G89`).
    FedOut {
        /// The pause at the bottom, if any.
        dwell: Option<Dwell>,
    },
}

impl Peck {
    /// The step of a cycle in pecks; `None` for one stroke.
    #[must_use]
    pub fn step(self) -> Option<Length> {
        match self {
            Peck::Whole | Peck::WholeDwell { .. } | Peck::Tapped { .. } | Peck::FedOut { .. } => None,
            Peck::Steps { step } | Peck::ChipBreak { step } => Some(step),
        }
    }
}

/// Where the drill returns between holes and after the last.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum CycleReturn {
    /// To the start level of the cycle (`G98`): over clamps and steps between holes.
    Start,
    /// To the retract plane (`G99`): the shortest way where nothing stands between holes.
    Retract,
}

/// What a drilling cycle is asked with. Heights are absolute Z in the frame of the setup.
#[derive(Clone, Debug, PartialEq)]
pub struct DrillSpec {
    /// The holes, in the order drilled.
    pub holes: Vec<Point2>,
    /// The level the drill arrives at over the first hole, and returns to where [`CycleReturn::Start`] says.
    pub start: f64,
    /// The plane the drill feeds down from (`R`).
    pub retract: f64,
    /// The deepest the drill tip goes.
    pub bottom: f64,
    /// How the drill goes down.
    pub peck: Peck,
    /// Where it returns between holes.
    pub back: CycleReturn,
    /// The feed down the hole.
    pub feed: FeedRef,
}

/// A drilling cycle: one or more holes, `start >= retract > bottom`, a peck above zero. Made only by
/// [`DrillCycle::new`]. A post writes it as its controller's cycle or spells it out in rapids and feeds.
#[derive(Clone, Debug, PartialEq)]
pub struct DrillCycle {
    spec: DrillSpec,
    strokes: u32,
}

impl DrillCycle {
    /// The cycle of `spec`.
    ///
    /// # Errors
    ///
    /// [`InputRefusal::NoHoles`], [`InputRefusal::NotFinite`], [`InputRefusal::StartBelowRetract`],
    /// [`InputRefusal::RetractNotAboveBottom`] and [`InputRefusal::PeckNotPositive`] for the value that breaks its
    /// rule; [`InputRefusal::TooManyPasses`] for a peck that divides the depth into more pecks than a drill takes.
    pub fn new(spec: DrillSpec) -> Result<DrillCycle, InputRefusal> {
        if spec.holes.is_empty() {
            return Err(InputRefusal::NoHoles);
        }
        let finite = spec.start.is_finite()
            && spec.retract.is_finite()
            && spec.bottom.is_finite()
            && spec.holes.iter().all(|hole| hole.is_finite());
        if !finite {
            return Err(InputRefusal::NotFinite);
        }
        if spec.start < spec.retract {
            return Err(InputRefusal::StartBelowRetract { start: spec.start, retract: spec.retract });
        }
        if spec.retract <= spec.bottom {
            return Err(InputRefusal::RetractNotAboveBottom { retract: spec.retract, bottom: spec.bottom });
        }
        let strokes = strokes_of(&spec)?;
        Ok(DrillCycle { spec, strokes })
    }

    /// HOW MANY STROKES THE DRILL GOES DOWN EACH HOLE IN: one in one stroke, `ceil((retract - bottom) / peck)` in
    /// pecks, at most as many as the passes of a depth ([`Heights::levels`](crate::Heights::levels)). A post that
    /// spells the pecks out writes this many.
    #[must_use]
    pub fn strokes(&self) -> u32 {
        self.strokes
    }

    /// What the cycle was made of.
    #[must_use]
    pub fn spec(&self) -> &DrillSpec {
        &self.spec
    }
}

/// How many strokes the drill of `spec` goes down each hole in: one in one stroke, as many as its pecks take.
fn strokes_of(spec: &DrillSpec) -> Result<u32, InputRefusal> {
    let Some(step) = spec.peck.step() else { return Ok(1) };
    if !positive(step.mm) {
        return Err(InputRefusal::PeckNotPositive { peck: step });
    }
    passes(Cut { depth: Length::mm(spec.retract - spec.bottom), step })
}

/// One step of a program.
#[derive(Clone, Debug, PartialEq)]
pub enum Step {
    /// A note for the machinist: the name of an operation, of a setup.
    Note(DisplayName),
    /// A tool put into the spindle; the spindle stops and the place of the cutter is unknown after it.
    ToolChange(ToolChange),
    /// The spindle started or stopped.
    Spindle(Spindle),
    /// The coolant.
    Coolant(Coolant),
    /// The feeds the moves and cycles after it name, until the next.
    Feeds(FeedTable),
    /// A pause.
    Dwell(Dwell),
    /// A move of the cutter.
    Move(Move),
    /// A drilling cycle.
    Drill(DrillCycle),
    /// Cutter compensation going on or off along the next move.
    Compensation(CompWord),
}

/// Cutter compensation going on or off along the next move, a straight fed one.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CompWord {
    /// On, to `side` of the motion, by the radius the controller holds under `register` - the number of the tool in the
    /// spindle.
    On {
        /// The side.
        side: CompSide,
        /// The register of the radius.
        register: ToolNumber,
    },
    /// Off.
    Off,
}

/// The steps of one file, in the order the machine runs them. Made only by a [`ProgramWriter`].
#[derive(Clone, Debug, PartialEq)]
pub struct Program {
    steps: Vec<Step>,
}

impl Program {
    /// The steps in order.
    #[must_use]
    pub fn steps(&self) -> &[Step] {
        &self.steps
    }
}

/// The tool in the spindle as the steps run.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Loaded {
    /// No tool change yet.
    Nothing,
    /// The tool of the last change.
    Tool(ToolNumber),
}

/// Writes a program step by step, holding the tool in the spindle and whether the spindle turns.
#[derive(Clone, Debug)]
pub struct ProgramWriter {
    steps: Vec<Step>,
    loaded: Loaded,
    spindle: Spindle,
}

impl Default for ProgramWriter {
    fn default() -> ProgramWriter {
        ProgramWriter::new()
    }
}

impl ProgramWriter {
    /// An empty program: no tool, the spindle stopped.
    #[must_use]
    pub fn new() -> ProgramWriter {
        ProgramWriter { steps: Vec::new(), loaded: Loaded::Nothing, spindle: Spindle::Off }
    }

    /// A note for the machinist.
    pub fn note(&mut self, note: DisplayName) {
        self.steps.push(Step::Note(note));
    }

    /// A tool put into the spindle. The spindle stops with the change, as `M6` stops it on the controllers that
    /// change tools; the next cut needs it started again.
    pub fn tool_change(&mut self, change: ToolChange) {
        self.loaded = Loaded::Tool(change.number);
        self.spindle = Spindle::Off;
        self.steps.push(Step::ToolChange(change));
    }

    /// The spindle started or stopped.
    ///
    /// # Errors
    ///
    /// [`ProgramRefusal::NoTool`] for a spindle started before any tool change.
    pub fn spindle(&mut self, spindle: Spindle) -> Result<(), ProgramRefusal> {
        if let (Spindle::On { .. }, Loaded::Nothing) = (spindle, self.loaded) {
            return Err(ProgramRefusal::NoTool);
        }
        self.spindle = spindle;
        self.steps.push(Step::Spindle(spindle));
        Ok(())
    }

    /// The coolant.
    pub fn coolant(&mut self, coolant: Coolant) {
        self.steps.push(Step::Coolant(coolant));
    }

    /// A pause.
    pub fn dwell(&mut self, dwell: Dwell) {
        self.steps.push(Step::Dwell(dwell));
    }

    /// The moves of `toolpath`, after its feeds: what it tells the controller ([`Toolpath::told`]), compensation going
    /// on by the register of the tool in the spindle.
    ///
    /// # Errors
    ///
    /// [`ProgramRefusal::NoTool`] for a toolpath with a fed move before any tool change, [`ProgramRefusal::SpindleOff`]
    /// for one while the spindle is stopped.
    pub fn toolpath(&mut self, toolpath: &Toolpath) -> Result<(), ProgramRefusal> {
        let cuts = toolpath.moves().iter().any(|step| step.motion().feed().is_some());
        if cuts {
            self.ready_to_cut()?;
        }
        self.steps.push(Step::Feeds(toolpath.feeds()));
        for told in toolpath.told() {
            let step = match told {
                ToldStep::Move(step) => Step::Move(*step),
                ToldStep::Off => Step::Compensation(CompWord::Off),
                ToldStep::On(side) => match self.loaded {
                    Loaded::Tool(register) => Step::Compensation(CompWord::On { side, register }),
                    Loaded::Nothing => return Err(ProgramRefusal::NoTool),
                },
            };
            self.steps.push(step);
        }
        Ok(())
    }

    /// A drilling cycle, after the feeds it names.
    ///
    /// # Errors
    ///
    /// [`ProgramRefusal::NoTool`] before any tool change, [`ProgramRefusal::SpindleOff`] while the spindle is stopped.
    pub fn drill(&mut self, cycle: DrillCycle, feeds: FeedTable) -> Result<(), ProgramRefusal> {
        self.ready_to_cut()?;
        self.steps.push(Step::Feeds(feeds));
        self.steps.push(Step::Drill(cycle));
        Ok(())
    }

    /// The program written.
    #[must_use]
    pub fn finish(self) -> Program {
        Program { steps: self.steps }
    }

    /// Whether a cut may be written now: a tool in the spindle, the spindle turning.
    fn ready_to_cut(&self) -> Result<(), ProgramRefusal> {
        match (self.loaded, self.spindle) {
            (Loaded::Nothing, Spindle::On { .. } | Spindle::Off) => Err(ProgramRefusal::NoTool),
            (Loaded::Tool(_), Spindle::Off) => Err(ProgramRefusal::SpindleOff),
            (Loaded::Tool(_), Spindle::On { .. }) => Ok(()),
        }
    }
}

/// Why a step was not taken into a program.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ProgramRefusal {
    /// A cut, a cycle or a spindle started before any tool was put into the spindle.
    NoTool,
    /// A cut or a cycle while the spindle is stopped.
    SpindleOff,
}
