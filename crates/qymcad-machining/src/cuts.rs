//! A cut of the Machining's section - a 2D contour, a 2D pocket - as a request names it: the chain picked on a copy,
//! the depth from the top of the stock, the cutter's diameter, the step down and the stepover in their fields, the side
//! in its switch. The one job owned here: a request on a cut read into the operation it asks
//! ([`qymcad_cam::OperationKind`]) and the setup it is cut in - the one reading the operation of the section and the
//! preview of the tool make.

use qymcad_cam::{
    CamTool, ContourRecord, ContourSide, HeightAt, HeightFrom, OpLeads, OperationDraft, OperationKind, PocketRecord,
    SetupId,
};
use qymcad_doc::Refusal;
use qymcad_math::Length;
use qymcad_phrase::{Phrase, Said, Tone, key};
use qymcad_tool::{Lit, SectionRequest, SlotValue};

use crate::chain::{ChainRead, chains_of, region_of};
use crate::named::OperationSort;
use crate::section::{told, typed};

/// The slot the faces or the edges of the chain are put in.
pub(crate) const CHAIN: &str = "chain";
/// The field of the depth, from the top of the stock down to the bottom of the cut.
pub(crate) const DEPTH: &str = "depth";
/// The field of the cutter's diameter.
pub(crate) const DIAMETER: &str = "diameter";
/// The field of the step down of a pass.
pub(crate) const STEP: &str = "step-down";
/// The field of the stepover of a pocket: how far each ring stands from the one before.
pub(crate) const STEPOVER: &str = "stepover";
/// The switch that cuts a contour inside the chain rather than outside it.
pub(crate) const INSIDE: &str = "inside";

/// Why a request on a cut names nothing the CAM can take.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum CutSaid {
    /// The part of the chain is in no setup yet.
    NoSetup,
    /// The parts of the chains are of no one setup.
    PartsOfNoSetup,
    /// A value is typed as a formula over names: the tool works it out before it asks.
    NotNumber,
}

impl Said for CutSaid {
    fn phrase(&self) -> Phrase {
        match self {
            CutSaid::NoSetup => Phrase::new(key!("cam-cut-no-setup")),
            CutSaid::PartsOfNoSetup => Phrase::new(key!("cam-cut-parts-of-no-setup")),
            CutSaid::NotNumber => Phrase::new(key!("cam-cut-not-number")),
        }
    }

    fn tone(&self) -> Tone {
        match self {
            CutSaid::NoSetup | CutSaid::PartsOfNoSetup | CutSaid::NotNumber => Tone::Refusal,
        }
    }
}

/// An operation as a request asks it: the setup it is cut in, and what it does.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct OperationAsked {
    /// The setup of the part the chain lies on: the last one made of it.
    pub(crate) setup: SetupId,
    /// The tool it cuts with.
    pub(crate) tool: CamTool,
    /// The record of its kind.
    pub(crate) kind: OperationKind,
}

impl OperationAsked {
    /// The operation asked, before it is made: unnamed, in its setup, its tool whole.
    pub(crate) fn operation(&self) -> OperationDraft {
        OperationDraft { setup: self.setup, name: None, tool: self.tool.clone(), kind: self.kind.clone() }
    }
}

/// The values every cut takes as typed; `None` where the field is not typed.
#[derive(Clone, Copy, Debug)]
struct CutTyped {
    diameter: Option<Length>,
    step: Option<Length>,
    bottom: Option<HeightAt>,
}

/// A fresh contour `record` cut with `tool`, with the values `typed` and its side: the step down and the arc leads
/// half the cutter.
fn contour_typed(record: ContourRecord, tool: &CamTool, typed: CutTyped, side: ContourSide) -> ContourRecord {
    let mut record = record;
    let half = tool.radius();
    record.step_down = typed.step.unwrap_or(half);
    record.leads = OpLeads::Arc { radius: half };
    record.heights.bottom = typed.bottom.unwrap_or(record.heights.bottom);
    record.side = side;
    record
}

/// A fresh pocket `record` cut with `tool`, with the values `typed`: the step down half the cutter.
fn pocket_typed(record: PocketRecord, tool: &CamTool, typed: CutTyped) -> PocketRecord {
    let mut record = record;
    record.step_down = typed.step.unwrap_or(tool.radius());
    record.heights.bottom = typed.bottom.unwrap_or(record.heights.bottom);
    record
}

/// THE OPERATION OF `sort` `request` ASKS - a drilling read by [`crate::drills::drill_asked`] - and for a cut: the
/// chain its picks make on a copy and the islands inside it ([`region_of`]), cut in the last setup of that part; the
/// cutter of the diameter typed (6 mm untyped) with a step down of half of it unless a step is typed; down from the top
/// of the stock by the depth typed, to the chain where none is. A contour runs outside the chain, or inside where its
/// switch is on, with arc leads of half the cutter; a pocket clears inside the chain round its islands, stepping over
/// 0.4 of the cutter unless a stepover is typed. The rest of the record is the defaults of a fresh one.
///
/// # Errors
///
/// The picks make no chain, its part is in no setup, a value is a formula over names.
pub(crate) fn operation_asked(
    request: &SectionRequest,
    read: ChainRead<'_>,
    sort: OperationSort,
) -> Result<OperationAsked, Refusal> {
    match sort {
        OperationSort::Contour => cut_asked(request, read, CutSort::Contour),
        OperationSort::Pocket => cut_asked(request, read, CutSort::Pocket),
        OperationSort::Drill => crate::drills::drill_asked(request, read),
        OperationSort::Engrave => crate::engraves::engrave_asked(request, read),
    }
}

/// THE CUT OF `sort` `request` ASKS ([`operation_asked`]).
fn cut_asked(request: &SectionRequest, read: ChainRead<'_>, sort: CutSort) -> Result<OperationAsked, Refusal> {
    let picks: Vec<SlotValue> =
        request.picks.iter().filter(|put| put.slot.as_str() == CHAIN).map(|put| put.value).collect();
    let shape = CutShape::of(sort, &picks, read)?;
    let setup = shape.setup(read)?;
    let number = |field| typed(request, field, &CutSaid::NotNumber);
    let chosen = crate::tools::chosen(request, read)?;
    // the diameter is typed for the fresh tool alone: its field stands hidden while another tool is chosen
    let diameter = if chosen.is_none() { number(DIAMETER)?.map(Length::mm) } else { None };
    let typed = CutTyped {
        diameter,
        step: number(STEP)?.map(Length::mm),
        bottom: number(DEPTH)?.map(|depth| HeightAt { from: HeightFrom::StockTop, offset: Length::mm(-depth) }),
    };
    let tool = chosen.unwrap_or_else(|| CamTool::fresh_end_mill().typed(typed.diameter));
    let kind = match shape {
        CutShape::Chains(chains) => {
            let inside = request.switches.iter().any(|switch| switch.key.as_str() == INSIDE && switch.is == Lit::On);
            let side = if inside { ContourSide::Inside } else { ContourSide::Outside };
            OperationKind::Contour(contour_typed(ContourRecord::of(chains, &tool), &tool, typed, side))
        }
        CutShape::Region(region) => {
            let record = pocket_typed(PocketRecord::of(region.outline, region.islands, &tool), &tool, typed);
            let across = tool.diameter().mm;
            let stepover = number(STEPOVER)?.map_or(Length::mm(across * PocketRecord::STEPOVER_SHARE), Length::mm);
            OperationKind::Pocket(PocketRecord { stepover, ..record })
        }
    };
    Ok(OperationAsked { setup, tool, kind })
}

/// What the picks of a cut make: the chains of a contour, one to a copy; the region of a pocket on one copy.
enum CutShape {
    /// The chains of a contour.
    Chains(Vec<qymcad_cam::ChainTaken>),
    /// The outline and the islands of a pocket.
    Region(crate::chain::RegionTaken),
}

impl CutShape {
    /// The shape the picks of a cut of `sort` make: a contour runs along a chain of every copy picked, a pocket clears
    /// inside the chain of one copy.
    fn of(sort: CutSort, picks: &[SlotValue], read: ChainRead<'_>) -> Result<CutShape, Refusal> {
        Ok(match sort {
            CutSort::Contour => CutShape::Chains(chains_of(picks, read)?),
            CutSort::Pocket => CutShape::Region(region_of(picks, read)?),
        })
    }

    /// THE SETUP THE CUT GOES INTO: the last made of every part it cuts.
    ///
    /// # Errors
    ///
    /// A part of no setup; parts of no one setup.
    fn setup(&self, read: ChainRead<'_>) -> Result<SetupId, Refusal> {
        let parts: Vec<qymcad_cam::PartCopyId> = match self {
            CutShape::Chains(chains) => chains.iter().map(|chain| chain.part).collect(),
            CutShape::Region(region) => vec![region.outline.part],
        };
        let first = parts.first().ok_or_else(|| told(&CutSaid::NoSetup))?;
        let mut held = read.section.setups_of(*first).collect::<Vec<SetupId>>();
        if held.is_empty() {
            return Err(told(&CutSaid::NoSetup));
        }
        held.retain(|id| {
            read.section.setup(*id).is_some_and(|setup| parts.iter().all(|part| setup.parts.contains(part)))
        });
        held.last().copied().ok_or_else(|| told(&CutSaid::PartsOfNoSetup))
    }
}

/// The sorts of operation cut along a chain by a flat end mill: one tool each.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum CutSort {
    /// A 2D contour.
    Contour,
    /// A 2D pocket.
    Pocket,
}

impl CutSort {
    /// The sort of the operation it makes.
    pub(crate) fn operation(self) -> OperationSort {
        match self {
            CutSort::Contour => OperationSort::Contour,
            CutSort::Pocket => OperationSort::Pocket,
        }
    }
}
