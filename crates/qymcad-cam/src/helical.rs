//! The boring and the thread milling of holes of a part as the document keeps them, and their paths. The one job owned
//! here: the records of the two cuts that go round a hole on a helix - the holes taken off a copy, the heights, the
//! pitch, the way round and the rates - checked by their own law, and their holes carried into the setup and cut by
//! the boring and the thread milling of `qymcad-toolpath`.

use qymcad_curve2::thread::{Hand, Pitch, ThreadSide, ThreadSpec, metric_coarse_pitch, metric_for_hole};
use qymcad_math::{Length, Point2};
use qymcad_toolpath::{
    BoreClear, BoreJob, Direction, Feed, FeedTable, HoleLevels, InputRefusal, RoundAt, RoundEnd, SpindleSpeed,
    SpindleTurn, ThreadAt, ThreadMill, ThreadMillJob, ToolNumber,
};
use serde::{Deserialize, Serialize};

use crate::drill::{HoleLaid, hole_laid};
use crate::path::PathOf;
use crate::values::CutAsk;
use crate::{CamRefusal, CamTool, HoleEndKept, HolesTaken, ImportedPart, JobValues, OpRates, SetupLaid};

/// The heights of a boring and of a thread milling.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct HelicalHeights {
    /// The clearance over the top of the stock: where the cutter travels between holes.
    pub clearance: Length,
    /// How far over the top of the stock, or over the mouth of a hole that stands above it, the cutter comes down to at
    /// a rapid.
    pub feed_above: Length,
    /// How far past the bottom of a hole that comes out the end of the cutter goes.
    pub past: Length,
}

impl HelicalHeights {
    /// The heights of a fresh boring and thread milling: clearance 10 over the stock, a rapid down to 2 over it, 1 mm
    /// past the bottom of a hole that comes out, into the spoil board.
    pub const DEFAULT: HelicalHeights =
        HelicalHeights { clearance: Length::mm(10.0), feed_above: Length::mm(2.0), past: Length::mm(1.0) };
}

/// THE BORING as the document keeps it: holes bored with an end mill down a helix.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct BoreRecord {
    /// The holes, as taken from the copy.
    pub holes: HolesTaken,
    /// Its heights.
    pub heights: HelicalHeights,
    /// What is taken out of each hole.
    pub clear: BoreClear,
    /// How far down one turn of the helix goes.
    pub pitch: Length,
    /// Climb or conventional.
    pub direction: Direction,
    /// The stock the roughing leaves on the wall for a finishing helix at the size; `None` for no finishing.
    pub finish: Option<Length>,
    /// The feeds and the speed.
    pub rates: OpRates,
}

/// The share of the diameter of its end mill a fresh boring goes down a turn: a tenth, the ramp a router's end mill
/// takes in wood without loading its end.
const PITCH_SHARE: f64 = 0.1;
/// The most a fresh boring goes down a turn: 1 mm.
const MOST_FRESH_PITCH: f64 = 1.0;

impl BoreRecord {
    /// A fresh boring of `holes` with `tool`: the whole hole cleared, climb, a tenth of the diameter a turn and no more
    /// than 1 mm, no finishing, the fresh heights and rates. `None` for no hole: a boring bores one.
    #[must_use]
    pub fn of(holes: HolesTaken, tool: &CamTool) -> Option<BoreRecord> {
        holes.holes.first()?;
        Some(BoreRecord {
            holes,
            heights: HelicalHeights::DEFAULT,
            clear: BoreClear::Whole,
            pitch: Length::mm(CamTool::share_of(tool.diameter(), PITCH_SHARE).mm.min(MOST_FRESH_PITCH)),
            direction: Direction::Climb,
            finish: None,
            rates: OpRates::DEFAULT,
        })
    }

    /// The values every cut of the boring takes with `tool` ([`JobValues`]): the pitch as its step down.
    ///
    /// # Errors
    ///
    /// The refusal of the first maker that refuses.
    pub fn job_values(&self, tool: &CamTool) -> Result<JobValues, InputRefusal> {
        JobValues::of(CutAsk { tool, cutter: tool.mill()?, step_down: self.pitch, rates: self.rates })
    }
}

/// THE THREAD MILLING as the document keeps it: threads milled in holes or on rods with a thread mill.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ThreadRecord {
    /// The holes, as taken from the copy; the rods, for a thread on them, in the words of holes: the top of each its
    /// mouth, its length its depth.
    pub holes: HolesTaken,
    /// Its heights.
    pub heights: HelicalHeights,
    /// The thread.
    pub thread: ThreadKept,
    /// How far down from the mouth the thread runs; `None` for the whole hole.
    pub length: Option<Length>,
    /// Climb or conventional.
    pub direction: Direction,
    /// In how many passes the teeth go into the wall.
    pub passes: u32,
    /// The feeds and the speed.
    pub rates: OpRates,
}

/// A thread as the document keeps it.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct ThreadKept {
    /// Its major diameter.
    pub nominal: Length,
    /// Its pitch.
    pub pitch: Length,
    /// Its hand.
    pub hand: Hand,
    /// Whether it is cut in a hole or on a rod; a file says a rod alone.
    #[serde(default = "in_a_hole", skip_serializing_if = "is_in_a_hole")]
    pub side: ThreadSide,
}

/// The side of a thread a file says nothing of.
fn in_a_hole() -> ThreadSide {
    ThreadSide::Internal
}

/// Whether `side` is the one a file does not say.
#[expect(clippy::trivially_copy_pass_by_ref, reason = "the shape `skip_serializing_if` calls")]
fn is_in_a_hole(side: &ThreadSide) -> bool {
    *side == in_a_hole()
}

impl ThreadKept {
    /// The metric thread cut on a rod of `rod`: as wide as it, of the coarse pitch of that size (ISO 261), right hand.
    #[must_use]
    pub fn for_rod(rod: Length) -> ThreadKept {
        ThreadKept { nominal: rod, pitch: metric_coarse_pitch(rod), hand: Hand::Right, side: ThreadSide::External }
    }

    /// The diameter the tips of the teeth go to: the nominal in a hole, the minor of the metric profile on a rod.
    #[must_use]
    pub fn tips(self) -> Length {
        match self.side {
            ThreadSide::Internal => self.nominal,
            ThreadSide::External => {
                let pitch = Pitch::Given(self.pitch);
                ThreadSpec { nominal: self.nominal, pitch, side: self.side, ..ThreadSpec::default() }.geometry().minor
            }
        }
    }

    /// The metric coarse thread a hole of `hole` is drilled for (ISO 261), right hand; `None` for a hole drilled for
    /// none.
    #[must_use]
    pub fn for_hole(hole: Length) -> Option<ThreadKept> {
        let nominal = metric_for_hole(hole)?;
        Some(ThreadKept { nominal, pitch: metric_coarse_pitch(nominal), hand: Hand::Right, side: ThreadSide::Internal })
    }
}

/// The values of a thread milling as the toolpath takes them ([`ThreadRecord::values`]).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ThreadValues {
    /// The thread mill.
    pub tool: ThreadMill,
    /// The number the controller knows it by.
    pub number: ToolNumber,
    /// The feeds.
    pub feeds: FeedTable,
    /// The speed of the spindle.
    pub spindle: SpindleSpeed,
}

impl ThreadRecord {
    /// A fresh thread milling of `thread` in `holes`: the whole hole, climb, one pass, the fresh heights and the rates
    /// of an engraving. `None` for no hole: a thread milling threads one.
    #[must_use]
    pub fn of(holes: HolesTaken, thread: ThreadKept) -> Option<ThreadRecord> {
        holes.holes.first()?;
        Some(ThreadRecord {
            holes,
            heights: HelicalHeights::DEFAULT,
            thread,
            length: None,
            direction: Direction::Climb,
            passes: 1,
            rates: OpRates::ENGRAVER,
        })
    }

    /// THE VALUES OF THE THREAD MILLING AS THE TOOLPATH TAKES THEM, each made by its own maker.
    ///
    /// # Errors
    ///
    /// The refusal of the first maker that refuses: the cutter, a pitch not of it, its number, a feed, the spindle.
    pub fn values(&self, tool: &CamTool) -> Result<ThreadValues, InputRefusal> {
        let mill = tool.thread_mill()?;
        mill.rows_for(self.thread.pitch)?;
        Ok(ThreadValues {
            tool: mill,
            number: tool.tool_number()?,
            feeds: FeedTable { cut: Feed::new(self.rates.cut)?, plunge: Feed::new(self.rates.plunge)? },
            spindle: SpindleSpeed::new(self.rates.spindle)?,
        })
    }
}

/// What a boring or a thread milling is computed from: the record, its tool, the setup as measured, the part its holes
/// are of.
pub(crate) struct HelicalInput<'a, R> {
    /// The record.
    pub(crate) record: &'a R,
    /// The tool.
    pub(crate) tool: &'a CamTool,
    /// The setup as it stands.
    pub(crate) setup: SetupLaid,
    /// The part the holes are of.
    pub(crate) part: &'a ImportedPart,
    /// The way the spindle turns as it cuts.
    pub(crate) turn: SpindleTurn,
}

impl<R> Clone for HelicalInput<'_, R> {
    fn clone(&self) -> Self {
        *self
    }
}

impl<R> Copy for HelicalInput<'_, R> {}

/// Each hole of `holes` laid in `setup`, with the level a helix starts at over it - its mouth, or the top of the stock
/// that still stands over it - and how it ends.
fn holes_laid(holes: &HolesTaken, setup: SetupLaid, part: &ImportedPart) -> Result<Vec<RoundLaid>, CamRefusal> {
    if holes.taken().of_other_copy(part) {
        return Err(CamRefusal::HolesNotOfCopy);
    }
    let mut laid = Vec::with_capacity(holes.holes.len());
    for hole in &holes.holes {
        let at = hole_laid(hole, setup, part)?;
        let end = match hole.end {
            HoleEndKept::Through => RoundEnd::Through,
            HoleEndKept::Flat | HoleEndKept::Tip { .. } => RoundEnd::Blind,
        };
        laid.push(RoundLaid { at, diameter: hole.diameter, end });
    }
    Ok(laid)
}

/// One hole laid in its setup with its diameter and its end.
#[derive(Clone, Copy)]
struct RoundLaid {
    at: HoleLaid,
    diameter: Length,
    end: RoundEnd,
}

impl RoundLaid {
    /// The lowest the end of a cutter goes in it: its floor, or `past` under its bottom where it comes out.
    fn bottom(self, past: Length) -> f64 {
        match self.end {
            RoundEnd::Through => self.at.floor - past.mm,
            RoundEnd::Blind => self.at.floor,
        }
    }
}

/// The levels a cut round holes runs at in `setup`: across at the clearance over the highest of the stock as it came
/// and the mouths, down at a rapid to `feed_above` over the highest of the material left and the mouths.
fn levels_of(heights: HelicalHeights, setup: SetupLaid, laid: &[RoundLaid], feeds: FeedTable) -> HoleLevels {
    let mouth = laid.iter().map(|hole| hole.at.mouth).fold(f64::NEG_INFINITY, f64::max);
    HoleLevels {
        clearance: mouth.max(setup.stock_top()) + heights.clearance.mm,
        retract: mouth.max(setup.left_top) + heights.feed_above.mm,
        feeds,
        from: Point2 { x: 0.0, y: 0.0 },
    }
}

/// THE PATH OF A BORING: its holes laid in the setup, each bored from the top of the material over it down to its floor
/// or past its bottom where it comes out ([`BoreJob::toolpath`]).
///
/// # Errors
///
/// [`CamRefusal::HolesNotOfCopy`], [`CamRefusal::HoleNotAlongZ`], [`CamRefusal::Value`] for a value refused,
/// [`CamRefusal::Bore`] for the refusal of the boring.
pub(crate) fn bore_path(input: HelicalInput<'_, BoreRecord>) -> Result<PathOf, CamRefusal> {
    let HelicalInput { record, tool, setup, part, turn } = input;
    let laid = holes_laid(&record.holes, setup, part)?;
    let values = record.job_values(tool).map_err(|value| CamRefusal::Value { value })?;
    let holes: Vec<RoundAt> = laid
        .iter()
        .map(|hole| RoundAt {
            centre: hole.at.centre,
            radius: Length::mm(hole.diameter.mm / 2.0),
            top: hole.at.mouth.max(setup.left_top),
            bottom: hole.bottom(record.heights.past),
            end: hole.end,
        })
        .collect();
    let job = BoreJob {
        holes: &holes,
        tool: values.tool,
        pitch: record.pitch,
        clear: record.clear,
        direction: record.direction,
        spindle: turn,
        finish: record.finish,
        levels: levels_of(record.heights, setup, &laid, values.feeds),
    };
    let toolpath = job.toolpath().map_err(|bore| CamRefusal::Bore { bore })?;
    Ok(PathOf::moves(toolpath, setup))
}

/// THE PATH OF A THREAD MILLING: its holes laid in the setup, the thread of each from its mouth down its length, to its
/// floor or past its bottom where it comes out ([`ThreadMillJob::toolpath`]). The end of the cutter stands under its
/// teeth by its tip: it goes no lower than the floor of a blind hole, so the thread there stops a tip short of it, and
/// lower than the teeth of a thread that runs through or its length.
///
/// # Errors
///
/// [`CamRefusal::HolesNotOfCopy`], [`CamRefusal::HoleNotAlongZ`], [`CamRefusal::Value`] for a value refused,
/// [`CamRefusal::Thread`] for the refusal of the thread milling.
pub(crate) fn thread_path(input: HelicalInput<'_, ThreadRecord>) -> Result<PathOf, CamRefusal> {
    let HelicalInput { record, tool, setup, part, turn } = input;
    let laid = holes_laid(&record.holes, setup, part)?;
    let values = record.values(tool).map_err(|value| CamRefusal::Value { value })?;
    let threads: Vec<ThreadAt> = laid
        .iter()
        .map(|hole| {
            let tip = values.tool.size().tip.mm;
            let lowest = hole.bottom(Length::mm(record.heights.past.mm + tip));
            let bottom = record.length.map_or(lowest, |length| (hole.at.mouth - length.mm - tip).max(lowest));
            ThreadAt {
                centre: hole.at.centre,
                side: record.thread.side,
                tips: record.thread.tips(),
                blank: hole.diameter,
                top: hole.at.mouth,
                bottom,
            }
        })
        .collect();
    let job = ThreadMillJob {
        threads: &threads,
        tool: values.tool,
        pitch: record.thread.pitch,
        hand: record.thread.hand,
        direction: record.direction,
        spindle: turn,
        passes: record.passes,
        levels: levels_of(record.heights, setup, &laid, values.feeds),
    };
    let toolpath = job.toolpath().map_err(|thread| CamRefusal::Thread { thread })?;
    Ok(PathOf::moves(toolpath, setup))
}
