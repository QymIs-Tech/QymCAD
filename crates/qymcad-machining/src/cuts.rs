//! A cut of the Machining's section - a 2D contour, a 2D pocket - as a request names it: the curves picked on a copy or
//! of a sketch ([`crate::taken`]),
//! the depth from the top of the stock, the cutter's diameter, the step down and the stepover in their fields, the side
//! in its switch. The one job owned here: a request on a cut read into the operation it asks
//! ([`qymcad_cam::OperationKind`]) and the setup it is cut in - the one reading the operation of the section and the
//! preview of the tool make.

use qymcad_cam::{
    CamRefusal, CamSection, CamTool, ContourRecord, ContourSide, CurvesTaken, HeightAt, HeightFrom, OpLeads,
    OperationDraft, OperationKind, PartCopyId, PartExtent, PocketRecord, SetupId, SetupSide,
};
use qymcad_doc::Refusal;
use qymcad_math::Length;
use qymcad_phrase::{Notice, Phrase, Said, Tone, key};
use qymcad_tool::{Lit, SectionRequest};

use crate::chain::ChainRead;
use crate::named::OperationSort;
use crate::section::{told, typed};
use crate::swept::{CutOver, Swept};
use crate::taken::{CurvesAsk, TakenOn, curves_asked, one_taken};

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
    /// What there is to say of the rates the program offers it ([`crate::op_rates::rated`]).
    pub(crate) rates_said: Vec<Notice>,
}

impl OperationAsked {
    /// The operation asked, before it is made: unnamed, in its setup, its tool whole.
    pub(crate) fn operation(&self) -> OperationDraft {
        OperationDraft { setup: self.setup, name: None, tool: self.tool.clone(), kind: self.kind.clone() }
    }
}

/// The values every cut takes: as typed, `None` where the field is not typed, and its bottom.
#[derive(Clone, Copy, Debug)]
struct CutTyped {
    diameter: Option<Length>,
    step: Option<Length>,
    bottom: HeightAt,
}

/// A fresh contour `record` cut with `tool`, with the values `typed` and its side: the step down and the arc leads
/// half the cutter.
fn contour_typed(record: ContourRecord, tool: &CamTool, typed: CutTyped, side: ContourSide) -> ContourRecord {
    let mut record = record;
    let half = tool.radius();
    record.step_down = typed.step.unwrap_or(half);
    record.leads = OpLeads::Arc { radius: half };
    record.heights.bottom = typed.bottom;
    record.side = side;
    record
}

/// A fresh pocket `record` cut with `tool`, with the values `typed`: the step down half the cutter.
fn pocket_typed(record: PocketRecord, tool: &CamTool, typed: CutTyped) -> PocketRecord {
    let mut record = record;
    record.step_down = typed.step.unwrap_or(tool.radius());
    record.heights.bottom = typed.bottom;
    record
}

/// THE OPERATION OF `sort` `request` ASKS - a drilling read by [`crate::drills::drill_asked`] - and for a cut: the
/// curves its picks make ([`curves_asked`]), cut in the setup chosen
/// ([`crate::op_setup::of_parts`]); the cutter of the diameter typed (6 mm untyped) with a step down of half of it
/// unless a step is typed; down from the top of the stock by the depth typed - kept against the chain, so it stays in
/// the part whatever the stock becomes ([`qymcad_cam::HeightRefs::at_depth`]) - to the one offered where none is
/// ([`bottom_offered`]). A contour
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
    let asked = match sort {
        OperationSort::Contour => cut_asked(request, read, CutSort::Contour),
        OperationSort::Pocket => cut_asked(request, read, CutSort::Pocket),
        OperationSort::Drill => crate::drills::drill_asked(request, read),
        OperationSort::Engrave => crate::engraves::engrave_asked(request, read),
    }?;
    crate::op_rates::rated(asked, request, read)
}

/// THE CUT OF `sort` `request` ASKS ([`operation_asked`]).
fn cut_asked(request: &SectionRequest, read: ChainRead<'_>, sort: CutSort) -> Result<OperationAsked, Refusal> {
    let taken = curves_asked(request, read, sort.asks())?;
    // a contour runs along the curves of every part picked; a pocket clears in one plane
    let taken = match sort {
        CutSort::Contour => taken,
        CutSort::Pocket => vec![one_taken(taken)?],
    };
    let parts: Vec<PartCopyId> = taken.iter().map(|one| one.curves.part).collect();
    let setup = crate::op_setup::of_parts(request, read.section, &parts)?;
    let chosen = crate::tools::chosen(request, read)?;
    // the diameter is typed for the fresh tool alone: its field stands hidden while another tool is chosen
    let diameter = if chosen.is_none() { length_typed(request, DIAMETER)? } else { None };
    let depth = length_typed(request, DEPTH)?;
    let bottom = match depth {
        Some(depth) => bottom_at(&taken, read.section, DepthIn { setup, depth })?,
        None => bottom_offered(read.section, CutIn { setup, sort }, taken.iter().map(|one| &one.curves)),
    };
    let typed = CutTyped { diameter, step: length_typed(request, STEP)?, bottom };
    let tool = chosen.unwrap_or_else(|| CamTool::fresh_end_mill().typed(typed.diameter));
    let side = side_asked(request);
    let band = Band {
        side,
        from: read.section.setup(setup).map(|setup| setup.side).unwrap_or_default(),
        wide: tool.diameter(),
        // the bottom is kept against the chain, typed or offered
        bottom: typed.bottom.offset,
    };
    let standing = taken.iter().filter_map(|one| part_at(one, sort, band));
    let part_at = standing.max_by(|one, other| one.mm.total_cmp(&other.mm));
    let mut curves = taken.into_iter().map(|one| one.curves);
    let kind = match sort {
        CutSort::Contour => {
            let record = contour_typed(ContourRecord::of(curves.collect(), &tool), &tool, typed, side);
            OperationKind::Contour(record)
        }
        CutSort::Pocket => {
            let one = curves.next().ok_or_else(|| told(&CamRefusal::NoChain))?;
            let record = pocket_typed(PocketRecord::of(one, &tool), &tool, typed);
            let across = tool.diameter().mm;
            let offered = Length::mm(across * PocketRecord::STEPOVER_SHARE);
            let stepover = length_typed(request, STEPOVER)?.unwrap_or(offered);
            OperationKind::Pocket(PocketRecord { stepover, ..record })
        }
    };
    Ok(OperationAsked { setup, tool, kind, part_at, rates_said: Vec::new() })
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

/// A depth typed in a setup.
#[derive(Clone, Copy)]
struct DepthIn {
    setup: SetupId,
    depth: Length,
}

/// The bottom `at` under the top of the stock of its setup, kept against the curves: the first of a contour, all its
/// curves at one level.
fn bottom_at(taken: &[TakenOn], section: &CamSection, at: DepthIn) -> Result<HeightAt, Refusal> {
    let first = taken.first().ok_or_else(|| told(&CamRefusal::NoChain))?;
    let refs = section.height_refs(at.setup, &first.curves).map_err(|refusal| told(&refusal))?;
    Ok(refs.at_depth(at.depth))
}

/// A cut of a sort in a setup.
#[derive(Clone, Copy)]
pub(crate) struct CutIn {
    /// The setup.
    pub(crate) setup: SetupId,
    /// The sort.
    pub(crate) sort: CutSort,
}

/// THE BOTTOM OFFERED TO A CUT along `curves`: the curves themselves, as they lie on the part at the depth they were
/// drawn for; on a sheet, whose curves lie on a face of it, a contour goes through it to its far side and a pocket to
/// the middle of it - by the deepest of several sheets.
pub(crate) fn bottom_offered<'c>(
    section: &CamSection,
    cut: CutIn,
    curves: impl Iterator<Item = &'c CurvesTaken>,
) -> HeightAt {
    let bottoms = curves.filter_map(|curves| {
        let Sides { near, far } = sheet_sides(section, cut.setup, curves)?;
        Some(match cut.sort {
            CutSort::Contour => far,
            CutSort::Pocket => f64::midpoint(near, far),
        })
    });
    let offset = bottoms.reduce(f64::min).unwrap_or(0.0);
    HeightAt { from: HeightFrom::Chain, offset: Length::mm(offset) }
}

/// How high the two sides of a sheet stand over curves in a setup, below zero under them.
struct Sides {
    /// The side the spindle meets first.
    near: f64,
    /// The side on the table.
    far: f64,
}

/// The sides of the sheet `curves` lie on, over them in `setup`; `None` for a part that is no sheet, and one not
/// measured.
fn sheet_sides(section: &CamSection, setup: SetupId, curves: &CurvesTaken) -> Option<Sides> {
    let part = section.part(curves.part).filter(|part| part.source.shape.sheet().is_some())?;
    let PartExtent::Measured(span) = part.extent else { return None };
    let refs = section.height_refs(setup, curves).ok()?;
    let laid = section.measured(section.setup(setup)?).ok()?;
    let chain = refs.level(HeightAt { from: HeightFrom::Chain, offset: Length::mm(0.0) });
    let levels = span.corners().map(|corner| laid.in_setup(corner).z - chain);
    let near = levels.into_iter().fold(f64::NEG_INFINITY, f64::max);
    let far = levels.into_iter().fold(f64::INFINITY, f64::min);
    Some(Sides { near, far })
}

/// HOW HIGH THE PART STANDS OVER THE CURVES `taken` where a cut of `sort` and `band` goes into it
/// ([`crate::swept::PartUnder::highest`]), the highest over its regions: a pocket inside them and off their holes, a
/// contour beside their outlines and, on the other side, beside their holes. `None` for curves of a sketch.
fn part_at(taken: &TakenOn, sort: CutSort, band: Band) -> Option<Length> {
    let Band { side, from, wide, bottom } = band;
    let part = taken.part.as_ref()?;
    let over = |chain, swept| part.highest(&CutOver { chain, swept, from, wide, bottom });
    let regions = taken.curves.regions().ok()?;
    let mut standing: Vec<Length> = Vec::new();
    for region in &regions {
        match sort {
            CutSort::Pocket => standing.extend(over(&region.outer, Swept::Within(&region.holes))),
            CutSort::Contour => {
                standing.extend(over(&region.outer, Swept::Beside(side)));
                standing.extend(region.holes.iter().filter_map(|hole| over(hole, Swept::Beside(side.of_hole()))));
            }
        }
    }
    standing.into_iter().max_by(|one, other| one.mm.total_cmp(&other.mm))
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

    /// What it asks of its curves.
    fn asks(self) -> CurvesAsk {
        match self {
            CutSort::Contour => CurvesAsk::CONTOUR,
            CutSort::Pocket => CurvesAsk::POCKET,
        }
    }
}
