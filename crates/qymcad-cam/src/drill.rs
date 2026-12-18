//! The drilling of holes of a part as the document keeps it, and its path. The one job owned here: the record of a
//! drilling - the holes taken off a copy, the drill, the cycle, the heights and the rates - checked by its own law, and
//! its holes carried into the setup and cut into cycles by the drilling of `qymcad-toolpath`.

use std::time::Duration;

use qymcad_doc::NameId;
use qymcad_math::{Length, Point2, Point3, Unit3, tol};
use qymcad_toolpath::{
    CycleReturn, DrillCycle, DrillJob, Dwell, Feed, FeedTable, HoleAt, InputRefusal, Peck, SpindleSpeed, StepDown,
    ToolNumber, Toolpath, TwistDrill,
};
use serde::{Deserialize, Serialize};

use crate::{CamRefusal, DrillRatesBy, ImportedPart, PartCopyId, SetupLaid};

/// THE DRILLING as the document keeps it.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct DrillRecord {
    /// The holes, as taken from the copy.
    pub holes: HolesTaken,
    /// How it goes down each hole.
    pub cycle: DrillCycleKind,
    /// Its heights.
    pub heights: DrillHeights,
    /// The feed down and the speed.
    pub rates: DrillRates,
    /// Where it returns between holes.
    pub back: CycleBack,
}

/// The holes of a drilling as they were taken: their copy, and each hole in the frame of the copy. A function of the
/// copy, which never changes until it is brought in again: kept so the path is computed with no kernel, stale exactly
/// when `imports` is not the part's.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct HolesTaken {
    /// The part brought in whose copy they are holes of.
    pub part: PartCopyId,
    /// The count of the part's bringing in they were taken from ([`ImportedPart::imports`]).
    pub imports: u32,
    /// The holes, in the order taken.
    pub holes: Vec<HoleTaken>,
}

impl HolesTaken {
    /// The depth of the deepest of them; zero for none.
    #[must_use]
    pub fn deepest(&self) -> Length {
        Length::mm(self.holes.iter().map(|hole| hole.depth.mm).fold(0.0, f64::max))
    }
}

/// One hole as taken, in the frame of the copy.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct HoleTaken {
    /// The names of its walls on the copy: what the tool reopened shows picked.
    pub faces: Vec<NameId>,
    /// The centre of its mouth.
    pub top: Point3,
    /// The way down its axis.
    pub down: Unit3,
    /// Its diameter.
    pub diameter: Length,
    /// From the mouth to where the full diameter ends.
    pub depth: Length,
    /// How it ends.
    pub end: HoleEndKept,
}

/// How a hole taken ends, as the document keeps it.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub enum HoleEndKept {
    /// It comes out of the part.
    Through,
    /// A flat floor.
    Flat,
    /// The cone a drill left, reaching `length` below the full diameter.
    Tip {
        /// How far the cone reaches.
        length: Length,
    },
}

/// How a drilling goes down each hole, as the document keeps it.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub enum DrillCycleKind {
    /// In one stroke (`G81`).
    Drill,
    /// In one stroke with a pause at the bottom (`G82`).
    Dwell {
        /// The pause, seconds.
        seconds: f64,
    },
    /// In pecks out to the retract plane (`G83`).
    Peck {
        /// Each peck.
        step: Length,
    },
    /// In pecks backing off a little (`G73`).
    ChipBreak {
        /// Each peck.
        step: Length,
    },
}

/// The depth a twist drill clears its chips from in one stroke, in diameters: past three they pack in the flutes.
const ONE_STROKE: f64 = 3.0;

/// A hole to choose the cycle of: how deep it is and how wide the drill.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct DeepHole {
    /// Its depth.
    pub depth: Length,
    /// The diameter of the drill.
    pub diameter: Length,
}

impl DrillCycleKind {
    /// THE CYCLE A HOLE ASKS BY ITS DEPTH: one stroke down to three diameters, deeper in pecks of a diameter out to the
    /// retract plane, which clears the chips.
    #[must_use]
    pub fn by_depth(hole: DeepHole) -> DrillCycleKind {
        if hole.depth.mm > ONE_STROKE * hole.diameter.mm {
            DrillCycleKind::Peck { step: hole.diameter }
        } else {
            DrillCycleKind::Drill
        }
    }
}

/// The heights of a drilling.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct DrillHeights {
    /// The clearance over the top of the stock: where the drill travels between cycles and returns to.
    pub clearance: Length,
    /// The retract plane (R) over the top of the stock, or over the mouth of a hole that stands above it: the drill
    /// goes down to it as fast as the machine goes, and the stock over a hole on a floor may not be cut yet.
    pub feed_above: Length,
    /// Where the tip stops.
    pub bottom: DrillBottom,
}

/// Where the tip of the drill stops.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub enum DrillBottom {
    /// At the bottom of the full diameter of the hole.
    HoleBottom,
    /// Past the bottom of a hole that comes out: the full diameter past it by `past`, the point further by its length.
    TipThrough {
        /// How far the full diameter goes past the bottom.
        past: Length,
    },
}

/// The rates of a drilling.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct DrillRates {
    /// The feed down, mm/min.
    pub feed: f64,
    /// The speed of the spindle, turns per minute, clockwise.
    pub spindle: f64,
    /// Who gave each: the ones the program offers follow the material of the setup ([`crate::offered_rates`]).
    #[serde(default, skip_serializing_if = "DrillRatesBy::typed")]
    pub by: DrillRatesBy,
}

impl DrillRates {
    /// The rates of a fresh drilling: 300 mm/min down at 6000 rpm, a twist drill in wood and plastics on a router
    /// spindle turned down to its lowest speed.
    pub const DEFAULT: DrillRates = DrillRates { feed: 300.0, spindle: 6000.0, by: DrillRatesBy::OFFERED };
}

/// Where the drill returns between holes, as the document keeps it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum CycleBack {
    /// To the clearance (`G98`).
    Clearance,
    /// To the retract plane (`G99`).
    Retract,
}

/// How far the full diameter of a drill goes past the bottom of a hole that comes out: 1 mm into the spoil board, the
/// stock having no margin under the part.
const BREAK_THROUGH: Length = Length::mm(1.0);
/// The heights of a fresh drilling: clearance 10 over the stock, the retract plane 2 over it.
const FRESH_CLEARANCE: Length = Length::mm(10.0);
/// See [`FRESH_CLEARANCE`].
const FRESH_FEED_ABOVE: Length = Length::mm(2.0);

impl DrillRecord {
    /// A fresh drilling of `holes`: by its depth ([`DrillCycleKind::by_depth`]); clearance 10 over the stock, the
    /// retract plane 2 over it, a hole that comes out drilled 1 mm past its bottom; 300 mm/min at 6000 rpm; back to the
    /// clearance between holes. The drill is the tool of its operation ([`crate::CamTool::fresh_drill`]). `None` for no
    /// hole: a drilling drills one.
    #[must_use]
    pub fn of(holes: HolesTaken) -> Option<DrillRecord> {
        holes.holes.first()?;
        let through = holes.holes.iter().any(|hole| hole.end == HoleEndKept::Through);
        let bottom = if through { DrillBottom::TipThrough { past: BREAK_THROUGH } } else { DrillBottom::HoleBottom };
        let deep = DeepHole { depth: holes.deepest(), diameter: holes.holes.first()?.diameter };
        Some(DrillRecord {
            holes,
            cycle: DrillCycleKind::by_depth(deep),
            heights: DrillHeights { clearance: FRESH_CLEARANCE, feed_above: FRESH_FEED_ABOVE, bottom },
            rates: DrillRates::DEFAULT,
            back: CycleBack::Clearance,
        })
    }

    /// Why the holes of the record are no drilling of one drill, or `None`: none taken, of two diameters, a drill wider
    /// than a hole.
    #[must_use]
    pub fn holes_refused(&self, tool: &crate::CamTool) -> Option<CamRefusal> {
        let Some(first) = self.holes.holes.first() else {
            return Some(CamRefusal::Value { value: InputRefusal::NoHoles });
        };
        let narrowest = self.holes.holes.iter().map(|hole| hole.diameter.mm).fold(f64::INFINITY, f64::min);
        if self.holes.holes.iter().any(|hole| (hole.diameter.mm - first.diameter.mm).abs() > tol::HELD.mm) {
            return Some(CamRefusal::HolesOfTwoDiameters);
        }
        let drill = tool.diameter();
        (drill.mm > narrowest + tol::HELD.mm)
            .then_some(CamRefusal::DrillWiderThanHole { drill, hole: Length::mm(narrowest) })
    }

    /// THE VALUES OF THE DRILLING AS THE TOOLPATH TAKES THEM, each made by its own maker.
    ///
    /// # Errors
    ///
    /// The refusal of the first maker that refuses: the drill, its number, the feed, the spindle, the pause or the
    /// peck.
    pub fn values(&self, tool: &crate::CamTool) -> Result<DrillValues, InputRefusal> {
        let peck = match self.cycle {
            DrillCycleKind::Drill => Peck::Whole,
            DrillCycleKind::Dwell { seconds } => {
                let time = Duration::try_from_secs_f64(seconds).map_err(|_| InputRefusal::NotFinite)?;
                Peck::WholeDwell { dwell: Dwell::new(time)? }
            }
            DrillCycleKind::Peck { step } => Peck::Steps { step: StepDown::new(step)?.length() },
            DrillCycleKind::ChipBreak { step } => Peck::ChipBreak { step: StepDown::new(step)?.length() },
        };
        Ok(DrillValues {
            drill: tool.twist_drill()?,
            number: tool.tool_number()?,
            feed: Feed::new(self.rates.feed)?,
            spindle: SpindleSpeed::new(self.rates.spindle)?,
            peck,
        })
    }
}

/// The values of a drilling as the toolpath takes them ([`DrillRecord::values`]).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct DrillValues {
    /// The drill.
    pub drill: TwistDrill,
    /// The number the controller knows it by.
    pub number: ToolNumber,
    /// The feed down.
    pub feed: Feed,
    /// The speed of the spindle.
    pub spindle: SpindleSpeed,
    /// How it goes down each hole.
    pub peck: Peck,
}

/// What a drilling is computed from: the record, its drill, the setup it is drilled in as measured, the part its holes
/// are of.
#[derive(Clone, Copy, Debug)]
pub struct DrillInput<'a> {
    /// The record.
    pub drill: &'a DrillRecord,
    /// The drill.
    pub tool: &'a crate::CamTool,
    /// The setup as it stands.
    pub setup: SetupLaid,
    /// The part the holes are of.
    pub part: &'a ImportedPart,
}

/// The cycles of a drilling in the frame of the setup, in the order drilled, and the feeds they name.
#[derive(Clone, Debug, PartialEq)]
pub struct DrillCycles {
    /// The cycles.
    pub cycles: Vec<DrillCycle>,
    /// The feeds the cycles name.
    pub feeds: FeedTable,
    /// Each cycle as the moves it stands for, to be drawn ([`DrillCycle::toolpath`]).
    pub drawn: Vec<Toolpath>,
}

/// THE CYCLES OF A DRILLING: every hole carried from the copy into the world by where the copy stands, its axis checked
/// down the Z of the setup, its place and levels measured from the zero; the tip past the bottom of a hole that comes
/// out where asked; the holes ordered and cut into cycles by [`DrillJob::cycles`].
///
/// # Errors
///
/// [`CamRefusal::HolesNotOfCopy`], [`CamRefusal::HoleNotAlongZ`], the refusal of the holes
/// ([`DrillRecord::holes_refused`]), [`CamRefusal::Value`] for a value, a level or a peck refused.
pub fn drill_cycles(input: DrillInput<'_>) -> Result<DrillCycles, CamRefusal> {
    let DrillInput { drill, tool, setup, part } = input;
    if drill.holes.imports != part.imports {
        return Err(CamRefusal::HolesNotOfCopy);
    }
    if let Some(refusal) = drill.holes_refused(tool) {
        return Err(refusal);
    }
    let value = |value| CamRefusal::Value { value };
    let values = drill.values(tool).map_err(value)?;
    let mut holes = Vec::with_capacity(drill.holes.holes.len());
    for hole in &drill.holes.holes {
        holes.push(hole_at(&HoleAsk { hole, drill, values, setup, part })?);
    }
    let job = DrillJob {
        holes: &holes,
        start: setup.stock_top() + drill.heights.clearance.mm,
        peck: values.peck,
        back: match drill.back {
            CycleBack::Clearance => CycleReturn::Start,
            CycleBack::Retract => CycleReturn::Retract,
        },
        from: Point2 { x: 0.0, y: 0.0 },
    };
    let cycles = job.cycles().map_err(value)?;
    let feeds = FeedTable { cut: values.feed, plunge: values.feed };
    let drawn = cycles
        .iter()
        .map(|cycle| cycle.toolpath(feeds))
        .collect::<Result<Vec<Toolpath>, _>>()
        .map_err(|moves| CamRefusal::Moves { moves })?;
    Ok(DrillCycles { cycles, feeds, drawn })
}

/// One hole of a drilling to carry into its setup, with what it is drilled by.
#[derive(Clone, Copy)]
struct HoleAsk<'a> {
    hole: &'a HoleTaken,
    drill: &'a DrillRecord,
    values: DrillValues,
    setup: SetupLaid,
    part: &'a ImportedPart,
}

/// THE HOLE IN ITS SETUP: carried from the copy into the world by where the copy stands, its axis checked down the Z
/// of the setup, its place and levels measured from the zero; the tip past the bottom of a hole that comes out where
/// asked, the full diameter down to the end of a drill point.
fn hole_at(ask: &HoleAsk<'_>) -> Result<HoleAt, CamRefusal> {
    let HoleAsk { hole, drill, values, setup, part } = *ask;
    // the hole carried into the world by where the copy stands, then into the axes of the setup
    let down = setup.frame.rotation.inverse().apply_unit(part.placed.rotation.apply_unit(hole.down));
    if down.get().z > -1.0 + tol::SAME_WAY {
        return Err(CamRefusal::HoleNotAlongZ);
    }
    let top = setup.in_setup(part.placed.point(hole.top));
    let mouth = top.z;
    let floor = mouth - hole.depth.mm;
    let bottom = match (drill.heights.bottom, hole.end) {
        (DrillBottom::TipThrough { past }, HoleEndKept::Through) => floor - past.mm - values.drill.tip_length().mm,
        (DrillBottom::TipThrough { .. } | DrillBottom::HoleBottom, HoleEndKept::Tip { length }) => floor - length.mm,
        (DrillBottom::TipThrough { .. } | DrillBottom::HoleBottom, HoleEndKept::Through | HoleEndKept::Flat) => floor,
    };
    // the flutes carry the chips out: past them they pack in the hole and the drill breaks
    values.drill.reaches(Length::mm(mouth - bottom)).map_err(|value| CamRefusal::Value { value })?;
    let retract = mouth.max(setup.stock_top()) + drill.heights.feed_above.mm;
    Ok(HoleAt { at: top.flat(), retract, bottom })
}
