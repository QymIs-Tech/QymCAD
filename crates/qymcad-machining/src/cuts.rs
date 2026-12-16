//! A cut of the Machining's section - a 2D contour, a 2D pocket - as a request names it: the chain picked on a copy,
//! the depth from the top of the stock, the cutter's diameter, the step down and the stepover in their fields, the side
//! in its switch. The one job owned here: a request on a cut read into the operation it asks
//! ([`qymcad_cam::OperationKind`]) and the setup it is cut in - the one reading the operation of the section and the
//! preview of the tool make.

use qymcad_cam::{
    CamRefusal, CamSection, CamTool, ContourRecord, ContourSide, HeightAt, OpLeads, OpRates, OperationDraft,
    OperationKind, PocketRecord, SetupId, SetupSide,
};
use qymcad_doc::Refusal;
use qymcad_math::Length;
use qymcad_phrase::{Phrase, Said, Tone, key};
use qymcad_tool::{Lit, SectionRequest, SlotValue};

use crate::chain::{ChainRead, RegionTaken, chains_of, region_of};
use crate::named::{OperationSort, picks_in};
use crate::section::{told, typed};
use crate::swept::{CutOver, Swept};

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
    /// A value is typed as a formula over names: the tool works it out before it asks.
    NotNumber,
}

impl Said for CutSaid {
    fn phrase(&self) -> Phrase {
        match self {
            CutSaid::NotNumber => Phrase::new(key!("cam-cut-not-number")),
        }
    }

    fn tone(&self) -> Tone {
        match self {
            CutSaid::NotNumber => Tone::Refusal,
        }
    }
}

/// An operation as a request asks it: the setup it is cut in, and what it does.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct OperationAsked {
    /// The setup it is cut in ([`crate::op_setup::of_parts`]).
    pub(crate) setup: SetupId,
    /// The tool it cuts with.
    pub(crate) tool: CamTool,
    /// The record of its kind.
    pub(crate) kind: OperationKind,
    /// How high over its chain the part a cut goes into stands ([`crate::swept::PartUnder::highest`]); `None` where it
    /// goes into nothing, and for a hole drilled and letters cut.
    pub(crate) part_at: Option<Length>,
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
/// chain its picks make on a copy and the islands inside it ([`region_of`]), cut in the setup chosen
/// ([`crate::op_setup::of_parts`]); the cutter of the diameter typed (6 mm untyped) with a step down of half of it
/// unless a step is typed; down from the top of the stock by the depth typed - kept against the chain, so it stays in
/// the part whatever the stock becomes ([`qymcad_cam::HeightRefs::at_depth`]) - to the chain where none is. A contour
/// runs outside the chain, or inside where its switch is on, with arc leads of half the cutter; a pocket clears inside
/// the chain round its islands, stepping over 0.4 of the cutter unless a stepover is typed. The rest of the record is
/// the defaults of a fresh one.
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
    let shape = CutShape::of(sort, &picks_in(request, CHAIN), read)?;
    let setup = crate::op_setup::of_parts(request, read.section, &shape.parts())?;
    let chosen = crate::tools::chosen(request, read)?;
    // the diameter is typed for the fresh tool alone: its field stands hidden while another tool is chosen
    let diameter = if chosen.is_none() { length_typed(request, DIAMETER)? } else { None };
    let depth = length_typed(request, DEPTH)?;
    let bottom = depth.map(|depth| shape.bottom_at(read.section, setup, depth)).transpose()?;
    let typed = CutTyped { diameter, step: length_typed(request, STEP)?, bottom };
    let tool = chosen.unwrap_or_else(|| CamTool::fresh_end_mill().typed(typed.diameter));
    let rates = crate::op_rates::cut_rates(request, OpRates::DEFAULT)?;
    let side = side_asked(request);
    let part_at = shape.part_at(Band {
        side,
        from: read.section.setup(setup).map(|setup| setup.side).unwrap_or_default(),
        wide: tool.diameter(),
        // the bottom typed is kept against the chain; none typed, it stands at the chain
        bottom: typed.bottom.map_or(Length::mm(0.0), |bottom| bottom.offset),
    });
    let kind = match shape {
        CutShape::Chains(regions) => {
            let chains = regions.into_iter().map(|region| region.outline).collect();
            let record = contour_typed(ContourRecord::of(chains, &tool), &tool, typed, side);
            OperationKind::Contour(ContourRecord { rates, ..record })
        }
        CutShape::Region(region) => {
            let record = pocket_typed(PocketRecord::of(region.outline, region.islands, &tool), &tool, typed);
            let across = tool.diameter().mm;
            let offered = Length::mm(across * PocketRecord::STEPOVER_SHARE);
            let stepover = length_typed(request, STEPOVER)?.unwrap_or(offered);
            OperationKind::Pocket(PocketRecord { stepover, rates, ..record })
        }
    };
    Ok(OperationAsked { setup, tool, kind, part_at })
}

/// The length typed in the field `field` of a cut; `None` for one not typed.
fn length_typed(request: &SectionRequest, field: &str) -> Result<Option<Length>, Refusal> {
    Ok(typed(request, field, &CutSaid::NotNumber)?.map(Length::mm))
}

/// The side a contour runs on, by its switch.
fn side_asked(request: &SectionRequest) -> ContourSide {
    let inside = request.switches.iter().any(|switch| switch.key.as_str() == INSIDE && switch.is == Lit::On);
    if inside { ContourSide::Inside } else { ContourSide::Outside }
}

/// What the picks of a cut make: the chains of a contour, one to a copy; the region of a pocket on one copy.
enum CutShape {
    /// The chains of a contour, each the outline of its region.
    Chains(Vec<RegionTaken>),
    /// The outline and the islands of a pocket.
    Region(Box<RegionTaken>),
}

impl CutShape {
    /// The shape the picks of a cut of `sort` make: a contour runs along a chain of every copy picked, a pocket clears
    /// inside the chain of one copy.
    fn of(sort: CutSort, picks: &[SlotValue], read: ChainRead<'_>) -> Result<CutShape, Refusal> {
        Ok(match sort {
            CutSort::Contour => CutShape::Chains(chains_of(picks, read)?),
            CutSort::Pocket => CutShape::Region(Box::new(region_of(picks, read)?)),
        })
    }

    /// The regions picked: one to a copy of a contour, the one of a pocket.
    fn regions(&self) -> &[RegionTaken] {
        match self {
            CutShape::Chains(regions) => regions,
            CutShape::Region(region) => core::slice::from_ref(region),
        }
    }

    /// The bottom `depth` under the top of the stock of the setup `setup`, kept against the chain: the first of a
    /// contour, all its chains at one level, or the outline.
    fn bottom_at(&self, section: &CamSection, setup: SetupId, depth: Length) -> Result<HeightAt, Refusal> {
        let first = self.regions().first().ok_or_else(|| told(&CamRefusal::NoChain))?;
        let refs = section.height_refs(setup, &first.outline).map_err(|refusal| told(&refusal))?;
        Ok(refs.at_depth(depth))
    }

    /// The parts it cuts.
    fn parts(&self) -> Vec<qymcad_cam::PartCopyId> {
        self.regions().iter().map(|region| region.outline.part).collect()
    }

    /// How high the part stands over the chains where a cut of `band` goes into it
    /// ([`crate::swept::PartUnder::highest`]): the highest of the parts of a contour.
    fn part_at(&self, band: Band) -> Option<Length> {
        let Band { side, from, wide, bottom } = band;
        let over = |region: &RegionTaken, swept: Swept<'_>| {
            let chain = region.outline.contour().ok()?;
            region.part.highest(&CutOver { chain: &chain, swept, from, wide, bottom })
        };
        match self {
            CutShape::Chains(regions) => {
                let each = regions.iter().filter_map(|region| over(region, Swept::Beside(side)));
                each.max_by(|one, other| one.mm.total_cmp(&other.mm))
            }
            CutShape::Region(region) => {
                let islands: Vec<_> = region.islands.iter().filter_map(|island| island.contour().ok()).collect();
                over(region, Swept::Within(&islands))
            }
        }
    }
}

/// How a cut is run along its chains: the side of a contour, the side of the parts its setup cuts from, the diameter of
/// the cutter, and how high the bottom stands over the chain.
#[derive(Clone, Copy)]
struct Band {
    side: ContourSide,
    from: SetupSide,
    wide: Length,
    bottom: Length,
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
