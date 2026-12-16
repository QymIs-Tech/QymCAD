//! The operations of a setup: what it cuts, each a record of its kind with the values it was asked with. The one job
//! owned here: the shape of a record and the check of its own values (a closed chain of exact curves, a cutter that
//! cuts, a step, rates and leads their makers take), so a file read and an operation applied hold the same law. The
//! values are kept as plain numbers and turned into the checked types of `qymcad-toolpath` where they are checked and
//! where a path is computed.

use qymcad_doc::Name;
use qymcad_math::Length;
use qymcad_toolpath::{
    CutterUse, Direction, Feed, FeedTable, FlatEndMill, InputRefusal, Lead, LeadSize, Leads, SpindleSpeed, StepDown,
    Stepover, Tabs, TabsSpec, ToolDiameter, ToolNumber,
};
use serde::{Deserialize, Serialize};

use crate::records::ChainAge;
use crate::stored::{ContourStored, PocketStored};
use crate::{CamTool, CamToolId, CurvesTaken, CutRatesBy, OperationId, PartCopyId, SetupId};

/// An operation of a setup.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct CamOperation {
    /// The setup it is cut in: its zero and its stock.
    pub setup: SetupId,
    /// The name the person gave it; `None`: shown by its kind and its place in the plan.
    pub name: Option<Name>,
    /// The tool it cuts with, of the table of tools of the section.
    pub tool: CamToolId,
    /// What it does.
    pub kind: OperationKind,
}

/// AN OPERATION AS IT IS ASKED: the tool it cuts with as a whole, not yet of the table; the operation that adds it
/// finds the tool in the table or puts it in ([`crate::CamSection`]) and keeps the operation naming it by id. What a
/// path is computed from, for an operation asked and one held alike ([`crate::CamSection::draft`]).
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct OperationDraft {
    /// The setup it is cut in.
    pub setup: SetupId,
    /// The name the person gave it.
    pub name: Option<Name>,
    /// The tool it cuts with.
    pub tool: CamTool,
    /// What it does.
    pub kind: OperationKind,
}

impl OperationDraft {
    /// The operation the draft is, cutting with the tool of the table `tool`.
    #[must_use]
    pub fn operation(self, tool: CamToolId) -> CamOperation {
        CamOperation { setup: self.setup, name: self.name, tool, kind: self.kind }
    }
}

impl CamOperation {
    /// The copies it was taken from, whatever its kind: each part it cuts and the bringing in of that part.
    #[must_use]
    pub fn taken(&self) -> Vec<TakenFrom> {
        self.kind.taken()
    }

    /// The parts whose copies it cuts, each once, in the order taken.
    #[must_use]
    pub fn parts(&self) -> Vec<PartCopyId> {
        let mut parts: Vec<PartCopyId> = Vec::new();
        for taken in self.taken() {
            if !parts.contains(&taken.part) {
                parts.push(taken.part);
            }
        }
        parts
    }
}

impl OperationKind {
    /// THE COPIES THE OPERATION WAS TAKEN FROM, whatever its kind, in the order taken: the part of each and the
    /// bringing in of that part - one for all but a contour, which runs along chains of one part or several.
    #[must_use]
    pub fn taken(&self) -> Vec<TakenFrom> {
        match self {
            OperationKind::Contour(_)
            | OperationKind::Pocket(_)
            | OperationKind::Face(_)
            | OperationKind::Engrave(_) => self.curves().iter().map(CurvesTaken::taken).collect(),
            OperationKind::Drill(drill) => {
                vec![TakenFrom { part: drill.holes.part, imports: Some(drill.holes.imports) }]
            }
        }
    }

    /// The curves it runs along or clears inside, as taken: every taking of a contour, the one of a pocket or an
    /// engraving, none of a drilling.
    #[must_use]
    pub fn curves(&self) -> &[CurvesTaken] {
        match self {
            OperationKind::Contour(contour) => &contour.curves,
            OperationKind::Pocket(pocket) => core::slice::from_ref(&pocket.curves),
            OperationKind::Face(face) => core::slice::from_ref(&face.curves),
            OperationKind::Engrave(engrave) => core::slice::from_ref(&engrave.curves),
            OperationKind::Drill(_) => &[],
        }
    }

    /// The curves it runs along or clears inside ([`OperationKind::curves`]), to be taken again.
    pub fn curves_mut(&mut self) -> &mut [CurvesTaken] {
        match self {
            OperationKind::Contour(contour) => &mut contour.curves,
            OperationKind::Pocket(pocket) => core::slice::from_mut(&mut pocket.curves),
            OperationKind::Face(face) => core::slice::from_mut(&mut face.curves),
            OperationKind::Engrave(engrave) => core::slice::from_mut(&mut engrave.curves),
            OperationKind::Drill(_) => &mut [],
        }
    }

    /// The job the operation asks of its cutter ([`CutterShape::serves`](qymcad_toolpath::CutterShape::serves)): a
    /// contour, a pocket and a facing walls and floors, an engraving a line, a drilling holes.
    #[must_use]
    pub fn cutter_use(&self) -> CutterUse {
        match self {
            OperationKind::Contour(_) | OperationKind::Pocket(_) | OperationKind::Face(_) => CutterUse::Wall,
            OperationKind::Engrave(_) => CutterUse::Engrave,
            OperationKind::Drill(_) => CutterUse::Hole,
        }
    }
}

/// The copy an operation was taken from: its part and the count of its bringing in.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TakenFrom {
    /// The part brought in whose copy it was taken on.
    pub part: PartCopyId,
    /// The count of the part's bringing in the copy was taken from ([`crate::ImportedPart::imports`]); `None` for what
    /// lies on no copy but on the part (the curves of a sketch), stale on none.
    pub imports: Option<u32>,
}

impl TakenFrom {
    /// Whether it was taken from another copy than the one `part` holds now: the one rule of what is stale.
    #[must_use]
    pub fn of_other_copy(self, part: &crate::ImportedPart) -> bool {
        self.imports.is_some_and(|imports| imports != part.imports)
    }
}

/// What a cut of a flat end mill along a chain keeps, whatever its kind: what its tool reads of it.
#[derive(Clone, Copy, Debug)]
pub struct CutView<'a> {
    /// The curves it runs along - the first of a contour, all its curves at one level - or the outlines it clears
    /// inside.
    pub curves: &'a CurvesTaken,
    /// The four heights.
    pub heights: OpHeights,
}

/// The tool an operation is cut with, as a program names it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ToolValues {
    /// The number the controller knows it by.
    pub number: ToolNumber,
    /// Its cutting diameter.
    pub diameter: ToolDiameter,
    /// The speed of the spindle.
    pub spindle: SpindleSpeed,
}

impl OperationKind {
    /// The cut of a flat end mill by curves the operation is - a contour, a pocket, a facing down to their level - or
    /// `None` for a drilling and an engraving.
    #[must_use]
    pub fn cut(&self) -> Option<CutView<'_>> {
        match self {
            OperationKind::Contour(contour) => {
                contour.curves.first().map(|curves| CutView { curves, heights: contour.heights })
            }
            OperationKind::Pocket(pocket) => Some(CutView { curves: &pocket.curves, heights: pocket.heights }),
            OperationKind::Face(face) => Some(CutView { curves: &face.curves, heights: face.heights }),
            OperationKind::Drill(_) | OperationKind::Engrave(_) => None,
        }
    }

    /// THE TOOL OF THE OPERATION AS A PROGRAM NAMES IT, cutting with `tool`, whatever its kind: its number, diameter
    /// and spindle, each made by its maker.
    ///
    /// # Errors
    ///
    /// The refusal of the first maker that refuses.
    pub fn tool(&self, tool: &CamTool) -> Result<ToolValues, InputRefusal> {
        match self {
            OperationKind::Contour(contour) => contour.job_values(tool).map(end_mill_values),
            OperationKind::Pocket(pocket) => pocket.job_values(tool).map(end_mill_values),
            OperationKind::Face(face) => face.job_values(tool).map(end_mill_values),
            OperationKind::Engrave(engrave) => engrave.job_values(tool).map(end_mill_values),
            OperationKind::Drill(drill) => drill.values(tool).map(|values| ToolValues {
                number: values.number,
                diameter: values.drill.diameter(),
                spindle: values.spindle,
            }),
        }
    }

    /// Why the shape of the operation is not taken, cutting with `tool`, or `None`: a loop of a contour or a pocket
    /// that does not close, two that cross, runs of an engraving that do not read, holes of a drilling of no one drill.
    /// One kept by the section is not weighed for loops that cross: its path refuses them, and the rest of the section
    /// is read on.
    #[must_use]
    pub(crate) fn shape_refused(&self, tool: &CamTool, age: ChainAge) -> Option<crate::CamRefusal> {
        let refused = |curves: &CurvesTaken| match age {
            ChainAge::Current => curves.regions().err(),
            ChainAge::Kept => curves.loops().err(),
        };
        match self {
            OperationKind::Contour(contour) => match contour.curves.first() {
                None => Some(crate::CamRefusal::NoChain),
                Some(_) => contour.curves.iter().find_map(refused),
            },
            OperationKind::Pocket(pocket) => refused(&pocket.curves),
            OperationKind::Face(face) => refused(&face.curves),
            OperationKind::Drill(drill) => drill.holes_refused(tool),
            OperationKind::Engrave(engrave) => engrave.curves.contours().err(),
        }
    }

    /// Why the values of the operation are not taken by the toolpath, cutting with `tool`, or `None`: those of a cut
    /// ([`JobValues`]) with the leads of a contour and the stepover of a pocket and of a facing against its cutter,
    /// those of a drilling. What needs the stock of the setup - the order of the heights - is judged where the path
    /// is computed.
    #[must_use]
    pub fn values_refused(&self, tool: &CamTool) -> Option<InputRefusal> {
        match self {
            OperationKind::Contour(contour) => {
                contour.job_values(tool).err().or_else(|| contour.leads().err()).or_else(|| contour.tabs().err())
            }
            OperationKind::Pocket(pocket) => pocket.job_values(tool).err().or_else(|| pocket.stepover(tool).err()),
            OperationKind::Face(face) => face.job_values(tool).err().or_else(|| face.stepover(tool).err()),
            OperationKind::Drill(drill) => drill.values(tool).err(),
            OperationKind::Engrave(engrave) => engrave.job_values(tool).err(),
        }
    }

    /// The refusal of an operation taken from an earlier copy of its part than the one held now.
    #[must_use]
    pub fn stale(&self) -> crate::CamRefusal {
        match self {
            OperationKind::Contour(_)
            | OperationKind::Pocket(_)
            | OperationKind::Face(_)
            | OperationKind::Engrave(_) => crate::CamRefusal::ChainNotOfCopy,
            OperationKind::Drill(_) => crate::CamRefusal::HolesNotOfCopy,
        }
    }
}

/// The tool of the values of a cut of a flat end mill.
fn end_mill_values(values: JobValues) -> ToolValues {
    ToolValues { number: values.number, diameter: values.tool.diameter(), spindle: values.spindle }
}

/// What an operation does. One variant per strategy.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum OperationKind {
    /// The 2D contour: the cutter run outside or inside a closed chain, level by level.
    Contour(ContourRecord),
    /// The 2D pocket: the material inside a closed outline cleared ring by ring round its islands, level by level.
    Pocket(PocketRecord),
    /// The facing: the whole top of the stock taken off down to the level of a face, in straight rows.
    Face(crate::FaceRecord),
    /// Holes drilled, in cycles, by the shortest way between them.
    Drill(crate::DrillRecord),
    /// The curves of a sketch cut along by the centre of the cutter: lines, outlines, text.
    Engrave(crate::EngraveRecord),
}

/// THE 2D CONTOUR as the document keeps it.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(try_from = "ContourStored", into = "ContourStored")]
pub struct ContourRecord {
    /// The curves it runs along, in the order they are cut: of one part or of several, all at one level of the setup;
    /// one at least. Loops standing in each other are told apart within one taking ([`CurvesTaken::regions`]).
    pub curves: Vec<CurvesTaken>,
    /// Outside or inside their outlines, the holes in them on the other side.
    pub side: ContourSide,
    /// The four heights, each from its reference.
    pub heights: OpHeights,
    /// How deep each pass cuts below the one before.
    pub step_down: Length,
    /// The feeds and the speed.
    pub rates: OpRates,
    /// How every pass is entered and left.
    pub leads: OpLeads,
    /// Climb or conventional.
    pub direction: Direction,
    /// The tabs left along its loops; `None` for none.
    pub tabs: Option<OpTabs>,
}

/// The tabs of a contour as the document keeps them: what holds the part in its stock once it is cut round.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct OpTabs {
    /// How many along each loop.
    pub count: u16,
    /// How wide each is left.
    pub width: Length,
    /// How high each stands over the bottom of the cut.
    pub height: Length,
}

impl OpTabs {
    /// The tabs offered: four of 6 mm, 1.5 mm high - what holds a part of plywood or of plastic the size of a hand and
    /// is cut away with a knife.
    pub const DEFAULT: OpTabs = OpTabs { count: 4, width: Length::mm(6.0), height: Length::mm(1.5) };
}

/// Where the cutter runs relative to a closed chain: the sides of [`qymcad_toolpath::Side`] a contour of a part is
/// cut on - the outline and a hole. On, left and right are the sides of an open chain, which a contour is not.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum ContourSide {
    /// Outside: the outline of a part.
    Outside,
    /// Inside: a hole, the wall of a pocket.
    Inside,
}

impl ContourSide {
    /// The side the cutter runs on round a hole of what is cut on this one.
    #[must_use]
    pub fn of_hole(self) -> ContourSide {
        match self {
            ContourSide::Outside => ContourSide::Inside,
            ContourSide::Inside => ContourSide::Outside,
        }
    }
}

/// The four heights of an operation, each a reference and an offset from it.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct OpHeights {
    /// Where the cutter travels between chains.
    pub clearance: HeightAt,
    /// Where it rises to between passes and plunges from.
    pub retract: HeightAt,
    /// The top of the material it cuts.
    pub top: HeightAt,
    /// The deepest it goes.
    pub bottom: HeightAt,
}

impl OpHeights {
    /// The heights of a fresh contour: clearance 10 mm and retract 5 mm over the stock, from the top of the stock down
    /// to the chain picked.
    pub const DEFAULT: OpHeights = OpHeights {
        clearance: HeightAt { from: HeightFrom::StockTop, offset: Length::mm(10.0) },
        retract: HeightAt { from: HeightFrom::StockTop, offset: Length::mm(5.0) },
        top: HeightAt { from: HeightFrom::StockTop, offset: Length::mm(0.0) },
        bottom: HeightAt { from: HeightFrom::Chain, offset: Length::mm(0.0) },
    };
}

/// A height: a reference and how far above it (below where negative).
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct HeightAt {
    /// What it is measured from.
    pub from: HeightFrom,
    /// How far above it.
    pub offset: Length,
}

/// What a height is measured from.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum HeightFrom {
    /// The top of the stock of the setup.
    StockTop,
    /// The plane of the chain picked.
    Chain,
    /// The zero of the setup.
    Zero,
}

/// The rates of an operation.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct OpRates {
    /// The feed along the cut and the leads, mm/min.
    pub cut: f64,
    /// The feed down into the material, mm/min.
    pub plunge: f64,
    /// The speed of the spindle, turns per minute, clockwise.
    pub spindle: f64,
    /// Who gave each: the ones the program offers follow the material of the setup ([`crate::offered_rates`]).
    #[serde(default, skip_serializing_if = "CutRatesBy::typed")]
    pub by: CutRatesBy,
}

impl OpRates {
    /// The rates of a fresh contour with no material chosen: 1000 mm/min along, 300 down, 18 000 rpm - a router's
    /// spindle and a feed a 6 mm cutter takes in wood.
    pub const DEFAULT: OpRates = OpRates { cut: 1000.0, plunge: 300.0, spindle: 18_000.0, by: CutRatesBy::OFFERED };
    /// The rates of a fresh engraving: 400 mm/min along, 100 down, 18 000 rpm - an engraver of 1 mm in wood.
    pub const ENGRAVER: OpRates = OpRates { cut: 400.0, plunge: 100.0, spindle: 18_000.0, by: CutRatesBy::OFFERED };
}

/// How every pass is entered and left: one choice for both ends. A pass entered down a ramp begins on its course, so
/// of these it takes the end off it alone.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub enum OpLeads {
    /// Down onto the path and up off it.
    Direct,
    /// A quarter circle of this radius on the side of the air, in and out.
    Arc {
        /// The radius.
        radius: Length,
    },
}

impl ContourRecord {
    /// A fresh contour along `curves`, in their order, cut with `tool`, outside them, with the defaults of a router:
    /// the heights and the rates of their `DEFAULT`, a pass half the diameter deep, arc leads of half the diameter,
    /// climb.
    #[must_use]
    pub fn of(curves: Vec<CurvesTaken>, tool: &CamTool) -> ContourRecord {
        let half = tool.radius();
        ContourRecord {
            curves,
            side: ContourSide::Outside,
            heights: OpHeights::DEFAULT,
            step_down: half,
            rates: OpRates::DEFAULT,
            leads: OpLeads::Arc { radius: half },
            direction: Direction::Climb,
            tabs: None,
        }
    }

    /// The values every cut of the contour takes with `tool` ([`JobValues`]).
    ///
    /// # Errors
    ///
    /// The refusal of the first maker that refuses.
    pub fn job_values(&self, tool: &CamTool) -> Result<JobValues, InputRefusal> {
        JobValues::of(CutAsk { tool, cutter: tool.mill()?, step_down: self.step_down, rates: self.rates })
    }

    /// The leads of the record as the toolpath takes them: one choice for both ends of every pass.
    ///
    /// # Errors
    ///
    /// The refusal of [`LeadSize::new`].
    pub fn leads(&self) -> Result<Leads, InputRefusal> {
        let lead = match self.leads {
            OpLeads::Direct => Lead::Direct,
            OpLeads::Arc { radius } => Lead::Arc(LeadSize::new(radius)?),
        };
        Ok(Leads { lead_in: lead, lead_out: lead })
    }

    /// The tabs of the record as the toolpath takes them.
    ///
    /// # Errors
    ///
    /// The refusal of [`Tabs::new`].
    pub fn tabs(&self) -> Result<Option<Tabs>, InputRefusal> {
        let of = |OpTabs { count, width, height }| Tabs::new(TabsSpec { count, width, height });
        self.tabs.map(of).transpose()
    }
}

/// THE 2D POCKET as the document keeps it.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(try_from = "PocketStored", into = "PocketStored")]
pub struct PocketRecord {
    /// The loops it clears between: the walls, and the islands the cutter runs round, told apart by how deep each
    /// stands in the others ([`CurvesTaken::regions`]).
    pub curves: CurvesTaken,
    /// The four heights, each from its reference.
    pub heights: OpHeights,
    /// How deep each level cuts below the one before.
    pub step_down: Length,
    /// How far each ring stands from the one before: at most the radius of the cutter.
    pub stepover: Length,
    /// The material left on the walls and round the islands.
    pub stock_to_leave: Length,
    /// The feeds and the speed.
    pub rates: OpRates,
    /// Climb or conventional.
    pub direction: Direction,
}

impl PocketRecord {
    /// The share of the diameter a fresh pocket steps over: 0.4, under the half that clears every place of the
    /// region, the stepover a router's end mill takes in wood without chatter.
    pub const STEPOVER_SHARE: f64 = 0.4;

    /// A fresh pocket of `curves` cut with `tool`, with the defaults of a router: the heights and the
    /// rates of their `DEFAULT`, a level half the diameter deep, a stepover of 0.4 of it, no stock left, climb.
    #[must_use]
    pub fn of(curves: CurvesTaken, tool: &CamTool) -> PocketRecord {
        let diameter = tool.diameter().mm;
        PocketRecord {
            curves,
            heights: OpHeights::DEFAULT,
            step_down: tool.radius(),
            stepover: Length::mm(diameter * PocketRecord::STEPOVER_SHARE),
            stock_to_leave: Length::mm(0.0),
            rates: OpRates::DEFAULT,
            direction: Direction::Climb,
        }
    }

    /// The stepover of the record as the toolpath takes it, checked against `tool` ([`Stepover::fits`]).
    ///
    /// # Errors
    ///
    /// The refusal of the cutter, of [`Stepover::new`] or of [`Stepover::fits`].
    pub fn stepover(&self, tool: &CamTool) -> Result<Stepover, InputRefusal> {
        let stepover = Stepover::new(self.stepover)?;
        stepover.fits(tool.mill()?)?;
        Ok(stepover)
    }

    /// The values every cut of the pocket takes with `tool` ([`JobValues`]).
    ///
    /// # Errors
    ///
    /// The refusal of the first maker that refuses.
    pub fn job_values(&self, tool: &CamTool) -> Result<JobValues, InputRefusal> {
        JobValues::of(CutAsk { tool, cutter: tool.mill()?, step_down: self.step_down, rates: self.rates })
    }
}

/// What every cut is asked with, read off its record and its tool.
#[derive(Clone, Copy, Debug)]
pub(crate) struct CutAsk<'a> {
    /// The tool.
    pub(crate) tool: &'a CamTool,
    /// Its cutter as the strategy of the record takes it.
    pub(crate) cutter: FlatEndMill,
    /// The step down.
    pub(crate) step_down: Length,
    /// The rates.
    pub(crate) rates: OpRates,
}

/// The values every cut of an operation takes, as the toolpath takes them ([`OperationKind::job_values`]).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct JobValues {
    /// The cutter.
    pub tool: FlatEndMill,
    /// The number the controller knows it by.
    pub number: ToolNumber,
    /// How deep each pass cuts.
    pub step_down: StepDown,
    /// The feeds.
    pub feeds: FeedTable,
    /// The speed of the spindle.
    pub spindle: SpindleSpeed,
}

impl JobValues {
    /// THE ONE MAKING of the values every cut takes, each by its own maker: for the check of an operation, a file
    /// read, the path computed and the program written alike.
    pub(crate) fn of(ask: CutAsk<'_>) -> Result<JobValues, InputRefusal> {
        Ok(JobValues {
            tool: ask.cutter,
            number: ask.tool.tool_number()?,
            step_down: StepDown::new(ask.step_down)?,
            feeds: FeedTable { cut: Feed::new(ask.rates.cut)?, plunge: Feed::new(ask.rates.plunge)? },
            spindle: SpindleSpeed::new(ask.rates.spindle)?,
        })
    }
}

/// One operation of the section with its id.
#[derive(Clone, Copy, Debug)]
pub struct OperationEntry<'a> {
    /// The id.
    pub id: OperationId,
    /// The operation.
    pub op: &'a CamOperation,
}
