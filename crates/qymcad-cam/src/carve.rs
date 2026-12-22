//! The paths of the cuts of a cone by its flanks: a V-carving of the regions its curves close, a chamfer along the
//! edges at the top of the walls of a part. The one job owned here: their records made the checked inputs of their
//! strategies of `qymcad-toolpath` and the strategies run, for every reader of a path alike
//! ([`crate::operation_path`]).

use qymcad_math::{Length, tol};
use qymcad_toolpath::{
    Entry, InnerCorners, Lead, Leads, ProfileJob, ProfileRefusal, Side, SidedChain, SpindleTurn, VCarveJob,
};

use crate::curves::regions_bound;
use crate::height_refs::heights_of;
use crate::path::{PathOf, PathWork, SidesAsked, contour_laid, plane_laid, runs_laid};
use crate::{CamRefusal, CamTool, ChamferRecord, ChamferRun, EngraveRecord, ImportedPart, OperationParts, SetupLaid};

/// What the path of a V-carving is computed from: the record, its tool, the setup as it stands, the part its curves
/// lie on.
#[derive(Clone, Copy)]
pub(crate) struct CarveInput<'a> {
    /// The record.
    pub(crate) carve: &'a EngraveRecord,
    /// The tool: a cone.
    pub(crate) tool: &'a CamTool,
    /// The setup as it stands.
    pub(crate) setup: SetupLaid,
    /// The part the curves lie on.
    pub(crate) part: &'a ImportedPart,
}

/// THE PATH OF A V-CARVING: the regions its curves close, laid in the plane of the setup, carved by the cone of its
/// tool from the plane of the curves down to its bottom at most ([`VCarveJob::toolpath`]).
///
/// # Errors
///
/// [`CamRefusal::ChainNotLevel`], [`CamRefusal::CurvesBroken`], [`CamRefusal::ChainNotClosed`],
/// [`CamRefusal::LoopsCross`], [`CamRefusal::Value`] for a cutter that is no cone and for a value refused,
/// [`CamRefusal::Carve`] for the refusal of the strategy.
pub(crate) fn vcarve_path(input: CarveInput<'_>) -> Result<PathOf, CamRefusal> {
    let CarveInput { carve, tool, setup, part } = input;
    let laid = plane_laid(&carve.curves, setup, part)?;
    let regions = regions_bound(&runs_laid(&carve.curves, laid)?)?;
    let value = |value| CamRefusal::Value { value };
    let values = carve.carve_values(tool).map_err(value)?;
    let job = VCarveJob {
        regions: &regions,
        cone: tool.record.shape.cone().map_err(value)?,
        heights: heights_of(carve.heights, laid.refs).map_err(value)?,
        step_down: values.step_down,
        feeds: values.feeds,
    };
    let toolpath = job.toolpath().map_err(|carve| CamRefusal::Carve { carve })?;
    Ok(PathOf { work: PathWork::Moves(toolpath), frame: setup.frame })
}

/// What the path of a chamfer is computed from: the record, its tool, the setup as it stands, the parts its edges lie
/// on.
#[derive(Clone, Copy)]
pub(crate) struct ChamferInput<'a> {
    /// The record.
    pub(crate) chamfer: &'a ChamferRecord,
    /// The tool: a cone.
    pub(crate) tool: &'a CamTool,
    /// The setup as it stands.
    pub(crate) setup: SetupLaid,
    /// The parts the edges lie on.
    pub(crate) parts: &'a OperationParts,
    /// The way the spindle turns as it cuts: climb and conventional are told from it.
    pub(crate) turn: SpindleTurn,
}

/// THE PATH OF A CHAMFER: its edges laid as a contour's are, on the side asked ([`contour_laid`]), run in one pass by
/// the 2D profile with the cone down at the depth and off the edges by what the chamfer asks of it
/// ([`ChamferRecord::cut`]), as a cutter as wide as the cone at the foot of the chamfer
/// ([`qymcad_toolpath::ConeSize::at_foot`]) - straight down at the start of each loop, its point clear of the wall, and
/// straight up.
///
/// # Errors
///
/// The refusals of [`contour_laid`], [`CamRefusal::Value`] for a cutter that is no cone and for a chamfer it does not
/// cut, [`CamRefusal::ChamferPastOutline`] for an outline the cone does not fit inside, [`CamRefusal::Path`] for the
/// other refusals of the strategy.
pub(crate) fn chamfer_path(input: ChamferInput<'_>) -> Result<PathOf, CamRefusal> {
    let ChamferInput { chamfer, tool, setup, parts, turn } = input;
    let laid = contour_laid(SidesAsked { curves: &chamfer.curves, side: chamfer.side }, setup, parts)?;
    let value = |value| CamRefusal::Value { value };
    let ChamferRun { cut, heights, values } = chamfer.run(tool).map_err(value)?;
    // a sharp point asked onto the foot of the chamfer runs on the edges themselves
    let on_edges = cut.off.mm <= tol::SAME_POINT.mm;
    let chains: Vec<SidedChain<u32>> = if on_edges {
        laid.chains.into_iter().map(|sided| SidedChain { chain: sided.chain, side: Side::On }).collect()
    } else {
        laid.chains
    };
    let cutter = if on_edges {
        values.tool
    } else {
        tool.record.shape.cone().and_then(|cone| cone.at_foot(cut)).map_err(value)?
    };
    let direct = Lead::Direct;
    let job = ProfileJob {
        chains: &chains,
        tool: cutter,
        heights: heights_of(heights, laid.refs).map_err(value)?,
        step_down: values.step_down,
        stock_to_leave: Length::mm(0.0),
        finish: None,
        feeds: values.feeds,
        leads: Leads { lead_in: direct, lead_out: direct },
        tabs: None,
        entry: Entry::Plunge,
        start: None,
        corners: InnerCorners::Rounded,
        direction: chamfer.direction,
        spindle: turn,
        compensation: qymcad_toolpath::Compensation::InComputer,
        between: qymcad_toolpath::Between::Lift,
    };
    // the cutter the profile is told of is as wide as the cone at the foot of the chamfer: an outline it does not fit
    // is one the axis of the cone stands too far off
    let toolpath = job.toolpath().map_err(|path| match path {
        ProfileRefusal::ToolTooBig { .. } => CamRefusal::ChamferPastOutline { off: cut.off },
        path @ (ProfileRefusal::NoChains
        | ProfileRefusal::SideOfOpenChain { .. }
        | ProfileRefusal::Offset { .. }
        | ProfileRefusal::StockOnCentreline { .. }
        | ProfileRefusal::LeadOnCentreline
        | ProfileRefusal::LeadHitsPart { .. }
        | ProfileRefusal::HelixOnCentreline
        | ProfileRefusal::HelixHitsPart { .. }
        | ProfileRefusal::TabsTooMany { .. }
        | ProfileRefusal::Input(_)
        | ProfileRefusal::PieceNotLaid { .. }
        | ProfileRefusal::Move(_)
        | ProfileRefusal::CompensationOnCentreline
        | ProfileRefusal::CompensationNeedsLead
        | ProfileRefusal::CompensationWithRelief
        | ProfileRefusal::CompensationWithTabs
        | ProfileRefusal::CompensationGouges { .. }) => CamRefusal::Path { path },
    })?;
    Ok(PathOf { work: PathWork::Moves(toolpath), frame: setup.frame })
}
