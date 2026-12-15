//! The operations of a setup: what it cuts, each a record of its kind with the values it was asked with. The one job
//! owned here: the shape of a record and the check of its own values (a closed chain of exact curves, a cutter that
//! cuts, a step, rates and leads their makers take), so a file read and an operation applied hold the same law. The
//! values are kept as plain numbers and turned into the checked types of `qymcad-toolpath` where they are checked and
//! where a path is computed.

use qymcad_curve2::{Closure, Contour, Curve, TaggedEdge};
use qymcad_doc::{Name, NameId};
use qymcad_math::{Frame3, Length};
use qymcad_toolpath::{
    CutterUse, Direction, Feed, FeedTable, FlatEndMill, InputRefusal, Lead, LeadSize, Leads, SpindleSpeed, StepDown,
    Stepover, ToolDiameter, ToolNumber,
};
use serde::{Deserialize, Serialize};

use crate::{CamTool, CamToolId, OperationId, PartCopyId, SetupId};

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
            OperationKind::Contour(contour) => contour.chains.iter().map(ChainTaken::taken).collect(),
            OperationKind::Pocket(pocket) => vec![pocket.outline.taken()],
            OperationKind::Drill(drill) => {
                vec![TakenFrom { part: drill.holes.part, imports: Some(drill.holes.imports) }]
            }
            OperationKind::Engrave(engrave) => vec![TakenFrom { part: engrave.curves.part, imports: None }],
        }
    }

    /// The job the operation asks of its cutter ([`CutterShape::serves`](qymcad_toolpath::CutterShape::serves)): a
    /// contour and a pocket walls, an engraving a line, a drilling holes.
    #[must_use]
    pub fn cutter_use(&self) -> CutterUse {
        match self {
            OperationKind::Contour(_) | OperationKind::Pocket(_) => CutterUse::Wall,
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

/// What a cut of a flat end mill along a chain keeps, whatever its kind: what its tool reads of it.
#[derive(Clone, Copy, Debug)]
pub struct CutView<'a> {
    /// The chain it runs along - the first of a contour, all its chains at one level - or the outline it clears
    /// inside.
    pub chain: &'a ChainTaken,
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
    /// The cut of a flat end mill along a chain the operation is - a contour, a pocket - or `None` for a drilling.
    #[must_use]
    pub fn cut(&self) -> Option<CutView<'_>> {
        match self {
            OperationKind::Contour(contour) => {
                contour.chains.first().map(|chain| CutView { chain, heights: contour.heights })
            }
            OperationKind::Pocket(pocket) => Some(CutView { chain: &pocket.outline, heights: pocket.heights }),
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
            OperationKind::Engrave(engrave) => engrave.job_values(tool).map(end_mill_values),
            OperationKind::Drill(drill) => drill.values(tool).map(|values| ToolValues {
                number: values.number,
                diameter: values.drill.diameter(),
                spindle: values.spindle,
            }),
        }
    }

    /// Why the shape of the operation is not taken, cutting with `tool`, or `None`: a chain that does not close, an
    /// island of a pocket that does not close or does not lie whole inside the outline, holes of a drilling of no one
    /// drill.
    #[must_use]
    pub fn shape_refused(&self, tool: &CamTool) -> Option<crate::CamRefusal> {
        match self {
            OperationKind::Contour(contour) => match contour.chains.first() {
                None => Some(crate::CamRefusal::NoChain),
                Some(_) => contour.chains.iter().find_map(|chain| chain.contour().err()),
            },
            OperationKind::Pocket(pocket) => {
                let outline = match pocket.outline.contour() {
                    Ok(outline) => outline,
                    Err(refusal) => return Some(refusal),
                };
                pocket.islands.iter().find_map(|island| match island.contour() {
                    Ok(contour) => (!outline.holds_whole(&contour)).then_some(crate::CamRefusal::IslandOutside),
                    Err(refusal) => Some(refusal),
                })
            }
            OperationKind::Drill(drill) => drill.holes_refused(tool),
            OperationKind::Engrave(engrave) => engrave.curves.contours().err(),
        }
    }

    /// Why the values of the operation are not taken by the toolpath, cutting with `tool`, or `None`: those of a cut
    /// ([`JobValues`]) with the leads of a contour and the stepover of a pocket against its cutter, those of a
    /// drilling. What needs the stock of the setup - the order of the heights - is judged where the path is computed.
    #[must_use]
    pub fn values_refused(&self, tool: &CamTool) -> Option<InputRefusal> {
        match self {
            OperationKind::Contour(contour) => contour.job_values(tool).err().or_else(|| contour.leads().err()),
            OperationKind::Pocket(pocket) => pocket.job_values(tool).err().or_else(|| pocket.stepover(tool).err()),
            OperationKind::Drill(drill) => drill.values(tool).err(),
            OperationKind::Engrave(engrave) => engrave.job_values(tool).err(),
        }
    }

    /// The refusal of an operation taken from an earlier copy of its part than the one held now.
    #[must_use]
    pub fn stale(&self) -> crate::CamRefusal {
        match self {
            OperationKind::Contour(_) | OperationKind::Pocket(_) | OperationKind::Engrave(_) => {
                crate::CamRefusal::ChainNotOfCopy
            }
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
    /// Holes drilled, in cycles, by the shortest way between them.
    Drill(crate::DrillRecord),
    /// The curves of a sketch cut along by the centre of the cutter: lines, outlines, text.
    Engrave(crate::EngraveRecord),
}

/// THE 2D CONTOUR as the document keeps it.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(try_from = "ContourStored", into = "ContourStored")]
pub struct ContourRecord {
    /// The chains it runs along, in the order they are cut, each as taken from its copy: of one part or of several,
    /// all at one level of the setup; one at least.
    pub chains: Vec<ChainTaken>,
    /// Outside or inside the chain.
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
}

/// One edge of a chain: the copy's name of it and its curve in the plane of the chain.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ChainEdge {
    /// The name the copy knows the edge by, as the kernel named it in the bytes of the copy.
    pub name: NameId,
    /// The edge in the 2D coordinates of the plane of the chain, in the running direction of the chain.
    pub curve: Curve,
}

/// A CHAIN OF EDGES OF A COPY as it was taken: the plane they lie in, in the frame of the copy, and its edges in
/// running order. The curves are a function of the copy and the names, and a copy never changes until it is brought in
/// again: they are kept so the path is computed with no kernel, and they are stale exactly when `imports` is not the
/// part's.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ChainTaken {
    /// The part brought in whose copy it lies on.
    pub part: PartCopyId,
    /// The count of the part's bringing in the copy was taken from ([`crate::ImportedPart::imports`]).
    pub imports: u32,
    /// The plane the edges lie in, in the frame of the copy.
    pub plane: Frame3,
    /// The edges, in running order, closed.
    pub edges: Vec<ChainEdge>,
}

impl ChainTaken {
    /// The edges as one contour tagged by their names: the one reading of a chain, for its check and for its path.
    ///
    /// # Errors
    ///
    /// [`crate::CamRefusal::ChainNotClosed`] for no edge, an edge not finite, a gap, or ends that do not come back.
    pub fn contour(&self) -> Result<Contour<NameId>, crate::CamRefusal> {
        closed_contour(&self.edges)
    }

    /// The copy the chain was taken from.
    #[must_use]
    pub fn taken(&self) -> TakenFrom {
        TakenFrom { part: self.part, imports: Some(self.imports) }
    }
}

/// The edges of a chain or an island as one closed contour tagged by their names: the one reading of edges kept.
fn closed_contour(edges: &[ChainEdge]) -> Result<Contour<NameId>, crate::CamRefusal> {
    let edges = edges.iter().map(|edge| TaggedEdge { curve: edge.curve.clone(), tag: edge.name }).collect();
    let contour = Contour::new(edges).map_err(|_| crate::CamRefusal::ChainNotClosed)?;
    match contour.closure() {
        Closure::Closed => Ok(contour),
        Closure::Open => Err(crate::CamRefusal::ChainNotClosed),
    }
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
}

impl OpRates {
    /// The rates of a fresh contour: 1000 mm/min along, 300 down, 18 000 rpm - a router's spindle and a feed a 6 mm
    /// cutter takes in wood.
    pub const DEFAULT: OpRates = OpRates { cut: 1000.0, plunge: 300.0, spindle: 18_000.0 };
    /// The rates of a fresh engraving: 400 mm/min along, 100 down, 18 000 rpm - an engraver of 1 mm in wood.
    pub const ENGRAVER: OpRates = OpRates { cut: 400.0, plunge: 100.0, spindle: 18_000.0 };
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

/// A contour as a file keeps it: with its chains, or - as version 6 and before, and version 7 before it took chains -
/// with its one chain. Written and read by this
/// one shape, so what is written reads back.
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct ContourStored {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    chains: Option<Vec<ChainTaken>>,
    #[serde(default, skip_serializing_if = "Option::is_none", deserialize_with = "crate::codec::bare")]
    chain: Option<ChainTaken>,
    side: ContourSide,
    heights: OpHeights,
    step_down: Length,
    rates: OpRates,
    leads: OpLeads,
    direction: Direction,
}

impl TryFrom<ContourStored> for ContourRecord {
    type Error = crate::codec::StoredFault;

    /// The step of a contour of one chain to one of chains: its chain a list of one.
    fn try_from(stored: ContourStored) -> Result<ContourRecord, crate::codec::StoredFault> {
        let chains = match (stored.chains, stored.chain) {
            (Some(chains), None) => chains,
            (None, Some(chain)) => vec![chain],
            (Some(_), Some(_)) | (None, None) => return Err(crate::codec::StoredFault::NoChains),
        };
        Ok(ContourRecord {
            chains,
            side: stored.side,
            heights: stored.heights,
            step_down: stored.step_down,
            rates: stored.rates,
            leads: stored.leads,
            direction: stored.direction,
        })
    }
}

impl From<ContourRecord> for ContourStored {
    fn from(record: ContourRecord) -> ContourStored {
        ContourStored {
            chains: Some(record.chains),
            chain: None,
            side: record.side,
            heights: record.heights,
            step_down: record.step_down,
            rates: record.rates,
            leads: record.leads,
            direction: record.direction,
        }
    }
}

impl ContourRecord {
    /// A fresh contour along `chains`, in their order, cut with `tool`, outside them, with the defaults of a router:
    /// the heights and the rates of their `DEFAULT`, a pass half the diameter deep, arc leads of half the diameter,
    /// climb.
    #[must_use]
    pub fn of(chains: Vec<ChainTaken>, tool: &CamTool) -> ContourRecord {
        let half = tool.radius();
        ContourRecord {
            chains,
            side: ContourSide::Outside,
            heights: OpHeights::DEFAULT,
            step_down: half,
            rates: OpRates::DEFAULT,
            leads: OpLeads::Arc { radius: half },
            direction: Direction::Climb,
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
}

/// THE 2D POCKET as the document keeps it.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct PocketRecord {
    /// The outline: the walls of the pocket, as taken from the copy.
    pub outline: ChainTaken,
    /// The islands inside it, in the plane of the outline, of the same copy: the cutter runs round them.
    pub islands: Vec<IslandTaken>,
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

/// An island of a pocket: its edges in running order, closed, in the 2D coordinates of the plane of the outline.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct IslandTaken {
    /// The edges.
    pub edges: Vec<ChainEdge>,
}

impl IslandTaken {
    /// The edges as one closed contour tagged by their names, read as [`ChainTaken::contour`] reads a chain.
    ///
    /// # Errors
    ///
    /// [`crate::CamRefusal::ChainNotClosed`] for no edge, an edge not finite, a gap, or ends that do not come back.
    pub fn contour(&self) -> Result<Contour<NameId>, crate::CamRefusal> {
        closed_contour(&self.edges)
    }
}

impl PocketRecord {
    /// The share of the diameter a fresh pocket steps over: 0.4, under the half that clears every place of the
    /// region, the stepover a router's end mill takes in wood without chatter.
    pub const STEPOVER_SHARE: f64 = 0.4;

    /// A fresh pocket of `outline` round `islands` cut with `tool`, with the defaults of a router: the heights and the
    /// rates of their `DEFAULT`, a level half the diameter deep, a stepover of 0.4 of it, no stock left, climb.
    #[must_use]
    pub fn of(outline: ChainTaken, islands: Vec<IslandTaken>, tool: &CamTool) -> PocketRecord {
        let diameter = tool.diameter().mm;
        PocketRecord {
            outline,
            islands,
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
