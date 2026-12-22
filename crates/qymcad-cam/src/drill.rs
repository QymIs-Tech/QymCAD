//! The drilling of holes of a part as the document keeps it, and its path. The one job owned here: the record of a
//! drilling - the holes taken off a copy, the cutter fed down them (a drill, a spot drill, a countersink, a tap, a
//! reamer, a counterbore), the cycle, the heights and the rates - checked by its own law, and its holes carried into
//! the setup and cut into cycles by the drilling of `qymcad-toolpath`.

use std::time::Duration;

use qymcad_curve2::thread::StandardSize;
use qymcad_doc::NameId;
use qymcad_math::{Angle, Bits128, Length, Point2, Point3, Unit3, tol};
use qymcad_toolpath::{
    CycleReturn, DrillCycle, DrillJob, Dwell, Feed, FeedTable, HoleAt, HoleCutter, InputRefusal, Peck, SpindleSpeed,
    StepDown, ToolNumber, Toolpath,
};
use serde::{Deserialize, Serialize};

use crate::codec::StoredFault;
use crate::{CamRefusal, DrillRatesBy, ImportedPart, PartCopyId, SetupLaid, SketchSource, TakenFrom};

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

/// The holes of a drilling as they were taken: the part they are of, each hole in the frame of its copy, and where they
/// came from. Kept so the path is computed with no kernel: holes of the copy are stale exactly when it is brought in
/// again; places of a sketch follow the part and are told changed by their print.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(try_from = "HolesStored", into = "HolesStored")]
pub struct HolesTaken {
    /// The part brought in whose copy they are holes of.
    pub part: PartCopyId,
    /// The holes, in the order taken.
    pub holes: Vec<HoleTaken>,
    /// Where they came from.
    pub from: HolesFrom,
}

/// Where holes were taken.
#[derive(Clone, Debug, PartialEq)]
pub enum HolesFrom {
    /// Walls or rims of holes of the copy, of the bringing in `imports` ([`ImportedPart::imports`]).
    Copy {
        /// The count of the part's bringing in they were taken from.
        imports: u32,
    },
    /// Points and circles of a sketch on the part, each drilled through the part under it.
    Sketch(SketchSource),
}

/// Holes as a file keeps them: with the bringing in of their copy, written bare as before sketches were drilled, or
/// with the sketch they came from. Written and read by this one shape.
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct HolesStored {
    part: PartCopyId,
    #[serde(
        default,
        skip_serializing_if = "Option::is_none",
        deserialize_with = "crate::codec::bare",
        serialize_with = "crate::codec::write_bare"
    )]
    imports: Option<u32>,
    holes: Vec<HoleTaken>,
    #[serde(
        default,
        skip_serializing_if = "Option::is_none",
        deserialize_with = "crate::codec::bare",
        serialize_with = "crate::codec::write_bare"
    )]
    source: Option<SketchSource>,
}

impl TryFrom<HolesStored> for HolesTaken {
    type Error = StoredFault;

    fn try_from(stored: HolesStored) -> Result<HolesTaken, StoredFault> {
        let HolesStored { part, imports, holes, source } = stored;
        let from = match imports {
            Some(imports) if source.is_none() => HolesFrom::Copy { imports },
            None => HolesFrom::Sketch(source.ok_or(StoredFault::NoSource)?),
            Some(_) => return Err(StoredFault::NoSource),
        };
        Ok(HolesTaken { part, holes, from })
    }
}

impl From<HolesTaken> for HolesStored {
    fn from(taken: HolesTaken) -> HolesStored {
        let HolesTaken { part, holes, from } = taken;
        let mut imports = None;
        let mut source = None;
        match from {
            HolesFrom::Copy { imports: count } => imports = Some(count),
            HolesFrom::Sketch(sketch) => source = Some(sketch),
        }
        HolesStored { part, imports, holes, source }
    }
}

impl HolesTaken {
    /// The copy they were taken from: the bringing in for holes of the copy, none for places of a sketch.
    #[must_use]
    pub fn taken(&self) -> TakenFrom {
        let imports = match self.from {
            HolesFrom::Copy { imports } => Some(imports),
            HolesFrom::Sketch(_) => None,
        };
        TakenFrom { part: self.part, imports }
    }

    /// The sketch they were taken from; `None` for holes of the copy.
    #[must_use]
    pub fn sketch(&self) -> Option<&SketchSource> {
        match &self.from {
            HolesFrom::Sketch(source) => Some(source),
            HolesFrom::Copy { .. } => None,
        }
    }

    /// The depth of the deepest of them; zero for none.
    #[must_use]
    pub fn deepest(&self) -> Length {
        Length::mm(self.holes.iter().map(|hole| hole.depth.mm).fold(0.0, f64::max))
    }
}

/// THE PRINT OF HOLES: the digest of their places, diameters and depths ([`qymcad_doc::record_digest`]) - two takings
/// of the same places of a sketch on the same part print alike, a point moved or the part grown thicker under it prints
/// otherwise.
#[must_use]
pub fn holes_print(holes: &[HoleTaken]) -> Bits128 {
    Bits128::of(qymcad_doc::record_digest(&holes))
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
    /// How it opens: straight into the face where nothing else is kept.
    #[serde(default, skip_serializing_if = "HoleMouthKept::plain")]
    pub mouth: HoleMouthKept,
}

/// How a hole taken opens, as the document keeps it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub enum HoleMouthKept {
    /// Straight into the face.
    #[default]
    Plain,
    /// Through a countersink `across` wide at its top, its flanks `angle` apart, its top `rise` over the mouth.
    Countersink {
        /// Its diameter at its top.
        across: Length,
        /// The whole angle between its flanks.
        angle: Angle,
        /// How far its top stands over the mouth of the hole.
        rise: Length,
    },
    /// On the flat floor of a counterbore `across` wide.
    UnderStep {
        /// The diameter of the counterbore.
        across: Length,
    },
}

impl HoleMouthKept {
    /// Whether the hole opens straight into the face.
    #[must_use]
    pub fn plain(&self) -> bool {
        *self == HoleMouthKept::Plain
    }

    /// How far the face a cone spots stands over the mouth: the top of a countersink, the mouth itself else.
    #[must_use]
    pub fn rise(self) -> Length {
        match self {
            HoleMouthKept::Countersink { rise, .. } => rise,
            HoleMouthKept::Plain | HoleMouthKept::UnderStep { .. } => Length::mm(0.0),
        }
    }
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
    /// Tapped: down at one pitch a turn, the spindle turned back at the bottom, out at the same feed (`G84`, `G74`).
    Tap,
    /// Reamed: down at the feed, out at the feed (`G85`).
    Ream,
    /// Reamed with a pause at the bottom (`G89`).
    ReamDwell {
        /// The pause, seconds.
        seconds: f64,
    },
}

/// The depth a twist drill clears its chips from in one stroke, in diameters: past three they pack in the flutes.
const ONE_STROKE: f64 = 3.0;

/// A hole to choose the cycle of: how deep it is and what is fed down it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct DeepHole {
    /// Its depth.
    pub depth: Length,
    /// The cutter fed down it.
    pub cutter: HoleCutter,
}

impl DrillCycleKind {
    /// THE CYCLE A HOLE ASKS BY ITS CUTTER AND DEPTH: a tap its tapping, a reamer fed out, a cone and a counterbore one
    /// stroke; a twist drill one stroke down to three diameters, deeper pecks of a diameter out to the retract plane,
    /// which clears the chips.
    #[must_use]
    pub fn by_tool(hole: DeepHole) -> DrillCycleKind {
        match hole.cutter {
            HoleCutter::Tap(_) => DrillCycleKind::Tap,
            HoleCutter::Reamer(_) => DrillCycleKind::Ream,
            HoleCutter::Cone(_) | HoleCutter::Counterbore(_) => DrillCycleKind::Drill,
            HoleCutter::Twist(_) => {
                let diameter = hole.cutter.diameter();
                if hole.depth.mm > ONE_STROKE * diameter.mm {
                    DrillCycleKind::Peck { step: diameter }
                } else {
                    DrillCycleKind::Drill
                }
            }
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
    /// Where a cone stands `across` wide at the face it spots: a spot drill's chamfer, a countersink to its top.
    AcrossMouth {
        /// The width at the face.
        across: Length,
    },
    /// `depth` under the mouth of each hole, whatever the hole: the tip of the cutter there.
    Depth {
        /// From the mouth down to the tip.
        depth: Length,
    },
}

/// The rates of a drilling.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct DrillRates {
    /// The feed down, mm/min.
    pub feed: f64,
    /// The speed of the spindle, turns per minute, clockwise.
    pub spindle: f64,
    /// Who gave each: the ones the program offers follow the cutter's own preset for the stock, else the material of
    /// the setup ([`crate::offered_rates`]).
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
    /// A fresh drilling of `holes`: by the depth for the fresh drill ([`DrillCycleKind::by_tool`]); clearance 10 over
    /// the stock, the retract plane 2 over it, a hole that comes out drilled 1 mm past its bottom; 300 mm/min at 6000
    /// rpm; back to the clearance between holes. The drill is the tool of its operation
    /// ([`crate::CamTool::fresh_drill`]). `None` for no hole: a drilling drills one.
    #[must_use]
    pub fn of(holes: HolesTaken) -> Option<DrillRecord> {
        holes.holes.first()?;
        let through = holes.holes.iter().any(|hole| hole.end == HoleEndKept::Through);
        let bottom = if through { DrillBottom::TipThrough { past: BREAK_THROUGH } } else { DrillBottom::HoleBottom };
        let cutter = crate::CamTool::fresh_drill(holes.holes.first()?.diameter).hole_cutter().ok()?;
        let deep = DeepHole { depth: holes.deepest(), cutter };
        Some(DrillRecord {
            holes,
            cycle: DrillCycleKind::by_tool(deep),
            heights: DrillHeights { clearance: FRESH_CLEARANCE, feed_above: FRESH_FEED_ABOVE, bottom },
            rates: DrillRates::DEFAULT,
            back: CycleBack::Clearance,
        })
    }

    /// Why the holes of the record are no drilling of one cutter, or `None`: none taken, of two diameters, a drill, a
    /// reamer or a counterbore wider than a hole, a tap whose tap drill the hole is not. A cone spots and countersinks
    /// wider than a hole.
    #[must_use]
    pub fn holes_refused(&self, tool: &crate::CamTool) -> Option<CamRefusal> {
        let Some(first) = self.holes.holes.first() else {
            return Some(CamRefusal::Value { value: InputRefusal::NoHoles });
        };
        let narrowest = self.holes.holes.iter().map(|hole| hole.diameter.mm).fold(f64::INFINITY, f64::min);
        if self.holes.holes.iter().any(|hole| !Diameters { one: hole.diameter, other: first.diameter }.same()) {
            return Some(CamRefusal::HolesOfTwoDiameters);
        }
        let hole = Length::mm(narrowest);
        match tool.hole_cutter() {
            Ok(HoleCutter::Cone(_)) => None,
            Ok(HoleCutter::Tap(tap)) => {
                let size = StandardSize { nominal: tap.size().diameter, pitch: tap.size().pitch };
                (!size.drilled_by(hole)).then_some(CamRefusal::TapNotOfHole { tap: size.nominal, hole })
            }
            Ok(HoleCutter::Twist(_) | HoleCutter::Reamer(_) | HoleCutter::Counterbore(_)) | Err(_) => {
                let drill = tool.diameter();
                (drill.mm > narrowest + tol::HELD.mm).then_some(CamRefusal::DrillWiderThanHole { drill, hole })
            }
        }
    }

    /// THE VALUES OF THE DRILLING AS THE TOOLPATH TAKES THEM, each made by its own maker.
    ///
    /// # Errors
    ///
    /// The refusal of the first maker that refuses: the cutter, its number, the feed, the spindle, the pause or the
    /// peck; [`InputRefusal::CycleNotOfCutter`] for a cycle the cutter is not fed by ([`HoleCutter::takes`]).
    pub fn values(&self, tool: &crate::CamTool) -> Result<DrillValues, InputRefusal> {
        let cutter = tool.hole_cutter()?;
        let pause = |seconds: f64| -> Result<Dwell, InputRefusal> {
            Dwell::new(Duration::try_from_secs_f64(seconds).map_err(|_| InputRefusal::NotFinite)?)
        };
        let peck = match self.cycle {
            DrillCycleKind::Drill => Peck::Whole,
            DrillCycleKind::Dwell { seconds } => Peck::WholeDwell { dwell: pause(seconds)? },
            DrillCycleKind::Peck { step } => Peck::Steps { step: StepDown::new(step)?.length() },
            DrillCycleKind::ChipBreak { step } => Peck::ChipBreak { step: StepDown::new(step)?.length() },
            DrillCycleKind::Tap => match cutter {
                HoleCutter::Tap(tap) => tap.peck(),
                HoleCutter::Twist(_) | HoleCutter::Cone(_) | HoleCutter::Reamer(_) | HoleCutter::Counterbore(_) => {
                    return Err(InputRefusal::CycleNotOfCutter);
                }
            },
            DrillCycleKind::Ream => Peck::FedOut { dwell: None },
            DrillCycleKind::ReamDwell { seconds } => Peck::FedOut { dwell: Some(pause(seconds)?) },
        };
        cutter.takes(peck)?;
        let spindle = SpindleSpeed::new(self.rates.spindle)?;
        let feed = match cutter {
            HoleCutter::Tap(tap) => tap.feed(spindle)?,
            HoleCutter::Twist(_) | HoleCutter::Cone(_) | HoleCutter::Reamer(_) | HoleCutter::Counterbore(_) => {
                Feed::new(self.rates.feed)?
            }
        };
        Ok(DrillValues { cutter, number: tool.tool_number()?, feed, spindle, peck })
    }
}

/// The values of a drilling as the toolpath takes them ([`DrillRecord::values`]).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct DrillValues {
    /// The cutter fed down the holes.
    pub cutter: HoleCutter,
    /// The number the controller knows it by.
    pub number: ToolNumber,
    /// The feed down: of a tap its pitch a turn, whatever the record says.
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
    if drill.holes.taken().of_other_copy(part) {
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
/// asked, the full diameter down to the end of a drill point, the point of a cone where it stands as wide as asked at
/// the face it spots.
fn hole_at(ask: &HoleAsk<'_>) -> Result<HoleAt, CamRefusal> {
    let HoleAsk { hole, drill, values, setup, part } = *ask;
    let HoleLaid { centre, mouth, floor } = hole_laid(hole, setup, part)?;
    let value = |value| CamRefusal::Value { value };
    let bottom = match (drill.heights.bottom, hole.end) {
        (DrillBottom::AcrossMouth { across }, _) => {
            let HoleCutter::Cone(cone) = values.cutter else { return Err(value(InputRefusal::NotCone)) };
            mouth + hole.mouth.rise().mm - cone.point_under(across).map_err(value)?.mm
        }
        (DrillBottom::Depth { depth }, _) => mouth - depth.mm,
        (DrillBottom::TipThrough { past }, HoleEndKept::Through) => floor - past.mm - values.cutter.tip_length().mm,
        (DrillBottom::TipThrough { .. } | DrillBottom::HoleBottom, HoleEndKept::Tip { length }) => floor - length.mm,
        (DrillBottom::TipThrough { .. } | DrillBottom::HoleBottom, HoleEndKept::Through | HoleEndKept::Flat) => floor,
    };
    // the flutes carry the chips out: past them they pack in the hole and the drill breaks
    values.cutter.reaches(Length::mm(mouth + hole.mouth.rise().mm - bottom)).map_err(value)?;
    let retract = mouth.max(setup.left_top) + drill.heights.feed_above.mm;
    Ok(HoleAt { at: centre, retract, bottom })
}

/// A hole taken, laid in its setup: where its axis stands, the level of its mouth and of the bottom of its full
/// diameter.
#[derive(Clone, Copy, Debug)]
pub(crate) struct HoleLaid {
    /// Where its axis stands.
    pub(crate) centre: Point2,
    /// The level of its mouth.
    pub(crate) mouth: f64,
    /// The level where its full diameter ends.
    pub(crate) floor: f64,
}

/// THE HOLE IN ITS SETUP, whatever goes down it: carried from the copy into the world by where the copy stands, its
/// axis checked down the Z of the setup, its place and levels measured from the zero.
///
/// # Errors
///
/// [`CamRefusal::HoleNotAlongZ`].
pub(crate) fn hole_laid(hole: &HoleTaken, setup: SetupLaid, part: &ImportedPart) -> Result<HoleLaid, CamRefusal> {
    // the hole carried into the world by where the copy stands, then into the axes of the setup
    let down = setup.frame.rotation.inverse().apply_unit(part.placed.rotation.apply_unit(hole.down));
    if down.get().z > -1.0 + tol::SAME_WAY {
        return Err(CamRefusal::HoleNotAlongZ);
    }
    let top = setup.in_setup(part.placed.point(hole.top));
    Ok(HoleLaid { centre: top.flat(), mouth: top.z, floor: top.z - hole.depth.mm })
}

/// Two round things measured across, to tell whether they are of one diameter.
#[derive(Clone, Copy, Debug)]
pub struct Diameters {
    /// The one.
    pub one: Length,
    /// The other.
    pub other: Length,
}

impl Diameters {
    /// WHETHER THE TWO ARE OF ONE DIAMETER, within the weld of holes held alike ([`tol::HELD`]).
    #[must_use]
    pub fn same(self) -> bool {
        (self.one.mm - self.other.mm).abs() <= tol::HELD.mm
    }
}
