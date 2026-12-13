//! The toolpath of an operation, computed from its record, the setup it is cut in and the part its chain lies on.
//! The one job owned here: the values of a record made the checked inputs of a strategy of `qymcad-toolpath` and the
//! strategy run, so every reader of a path - the preview of the tool, the path laid at rest, the program written -
//! gets the same moves for the same record. A path is no data of the document: it is computed again from what the
//! document keeps.

use qymcad_curve2::arrange::Region;
use qymcad_curve2::{Contour, Frames, Map2};
use qymcad_doc::NameId;
use qymcad_math::{Angle, Frame3, Length, Placement, Plane, Point3, Unit3, tol};
use qymcad_toolpath::{DrawnRun, Heights, HeightsSpec, PocketJob, ProfileJob, Side, SpindleTurn, Toolpath};

use crate::{
    CamRefusal, CamTool, ChainTaken, ContourRecord, ContourSide, HeightAt, HeightFrom, ImportedPart, OpHeights,
    OperationKind, PocketRecord, SetupLaid,
};

/// What a path is computed from: the operation, the setup it is cut in as measured, the part its chain lies on.
#[derive(Clone, Copy, Debug)]
pub struct PathInput<'a> {
    /// The record of the contour.
    pub contour: &'a ContourRecord,
    /// The tool it cuts with.
    pub tool: &'a CamTool,
    /// The setup as it stands: its stock and its zero.
    pub setup: SetupLaid,
    /// The part the chain lies on: where its copy stands in the world.
    pub part: &'a ImportedPart,
}

/// What a path was computed as, in the frame of the setup - its zero the origin, the axes of the world, as the machine
/// reads them - and where that zero stands in the world.
#[derive(Clone, Debug, PartialEq)]
pub struct PathOf {
    /// The moves or the cycles, in the frame of the setup.
    pub work: PathWork,
    /// The axes of the setup in the world: a point of a move stands at `frame.point(p)`.
    pub frame: Placement,
}

/// What a path holds: the moves of a cut, or the cycles of a drilling.
#[derive(Clone, Debug, PartialEq)]
pub enum PathWork {
    /// The moves of a contour or a pocket.
    Moves(Toolpath),
    /// The cycles of a drilling.
    Cycles(crate::DrillCycles),
}

impl PathOf {
    /// THE PATH DRAWN: its runs as the toolpath's one drawing lays them ([`Toolpath::drawn`]), the cycles of a drilling
    /// by the moves they stand for, in the frame of the setup.
    #[must_use]
    pub fn drawn(&self, sag: Length) -> Vec<DrawnRun> {
        match &self.work {
            PathWork::Moves(toolpath) => toolpath.drawn(sag),
            PathWork::Cycles(cycles) => cycles.drawn.iter().flat_map(|toolpath| toolpath.drawn(sag)).collect(),
        }
    }
}

/// What the path of any operation is computed from: the operation, its setup as measured, the part it cuts.
#[derive(Clone, Copy, Debug)]
pub struct OperationInput<'a> {
    /// What the operation does.
    pub kind: &'a OperationKind,
    /// The tool it cuts with.
    pub tool: &'a CamTool,
    /// Its setup as it stands.
    pub setup: SetupLaid,
    /// The part it cuts.
    pub part: &'a ImportedPart,
}

/// THE PATH OF AN OPERATION, whatever its kind: the one door the preview of its tool, the view at rest and the program
/// written read a path by, each kind computed by its strategy ([`contour_path`], [`pocket_path`],
/// [`crate::drill_cycles`]).
///
/// # Errors
///
/// The refusal of the strategy of its kind.
pub fn operation_path(input: OperationInput<'_>) -> Result<PathOf, CamRefusal> {
    let OperationInput { kind, tool, setup, part } = input;
    match kind {
        OperationKind::Contour(contour) => contour_path(PathInput { contour, tool, setup, part }),
        OperationKind::Pocket(pocket) => pocket_path(PocketInput { pocket, tool, setup, part }),
        OperationKind::Engrave(engrave) => engrave_path(EngraveInput { engrave, tool, setup, part }),
        OperationKind::Drill(drill) => {
            let cycles = crate::drill_cycles(crate::DrillInput { drill, tool, setup, part })?;
            Ok(PathOf { work: PathWork::Cycles(cycles), frame: setup.frame })
        }
    }
}

/// THE PATH OF A CONTOUR: its chain laid in the XY plane of its setup, its heights resolved against the top of the
/// stock, the chain and the zero, the 2D profile run.
///
/// # Errors
///
/// [`CamRefusal::ChainNotOfCopy`] for a chain taken from an earlier copy of the part, [`CamRefusal::ChainNotLevel`] for
/// one not square to the axis of the setup, [`CamRefusal::ChainNotClosed`], [`CamRefusal::Value`] for a value or the
/// order of the heights refused, [`CamRefusal::Path`] for the refusal of the strategy.
pub fn contour_path(input: PathInput<'_>) -> Result<PathOf, CamRefusal> {
    let PathInput { contour, tool, setup, part } = input;
    let laid = chain_in_setup(&contour.chain, setup, part)?;
    let value = |value| CamRefusal::Value { value };
    let values = contour.job_values(tool).map_err(value)?;
    let job = ProfileJob {
        chains: std::slice::from_ref(&laid.chain),
        side: match contour.side {
            ContourSide::Outside => Side::Outside,
            ContourSide::Inside => Side::Inside,
        },
        tool: values.tool,
        heights: heights_of(contour.heights, laid.refs).map_err(value)?,
        step_down: values.step_down,
        stock_to_leave: Length::mm(0.0),
        feeds: values.feeds,
        leads: contour.leads().map_err(value)?,
        direction: contour.direction,
        spindle: SpindleTurn::Clockwise,
    };
    let toolpath = job.toolpath().map_err(|path| CamRefusal::Path { path })?;
    Ok(PathOf { work: PathWork::Moves(toolpath), frame: setup.frame })
}

/// What the path of a pocket is computed from: the record, the setup it is cut in as measured, the part its outline
/// lies on.
#[derive(Clone, Copy, Debug)]
pub struct PocketInput<'a> {
    /// The record of the pocket.
    pub pocket: &'a PocketRecord,
    /// The tool it cuts with.
    pub tool: &'a CamTool,
    /// The setup as it stands: its stock and its zero.
    pub setup: SetupLaid,
    /// The part the outline lies on.
    pub part: &'a ImportedPart,
}

/// THE PATH OF A POCKET: its outline laid in the XY plane of its setup, its islands carried by the same map, the
/// region they bound cleared by the 2D pocket, its heights resolved as a contour's are.
///
/// # Errors
///
/// [`CamRefusal::ChainNotOfCopy`], [`CamRefusal::ChainNotLevel`], [`CamRefusal::ChainNotClosed`] for the outline or an
/// island, [`CamRefusal::Value`] for a value or the order of the heights refused, [`CamRefusal::Pocket`] for the
/// refusal of the strategy.
pub fn pocket_path(input: PocketInput<'_>) -> Result<PathOf, CamRefusal> {
    let PocketInput { pocket, tool, setup, part } = input;
    let laid = chain_in_setup(&pocket.outline, setup, part)?;
    let mut holes = Vec::with_capacity(pocket.islands.len());
    for island in &pocket.islands {
        holes.push(island.contour()?.transformed(laid.map));
    }
    let region = Region { outer: laid.chain, holes };
    let value = |value| CamRefusal::Value { value };
    let values = pocket.job_values(tool).map_err(value)?;
    let job = PocketJob {
        region: &region,
        tool: values.tool,
        heights: heights_of(pocket.heights, laid.refs).map_err(value)?,
        step_down: values.step_down,
        stepover: pocket.stepover(tool).map_err(value)?,
        stock_to_leave: pocket.stock_to_leave,
        feeds: values.feeds,
        direction: pocket.direction,
        spindle: SpindleTurn::Clockwise,
    };
    let toolpath = job.toolpath().map_err(|refusal| CamRefusal::Pocket { pocket: refusal })?;
    Ok(PathOf { work: PathWork::Moves(toolpath), frame: setup.frame })
}

/// What a plane of a copy is laid in its setup from.
#[derive(Clone, Copy)]
struct LayAsk<'a> {
    /// The plane, in the frame of the copy.
    plane: Frame3,
    /// The setup as it stands.
    setup: SetupLaid,
    /// The part it lies on.
    part: &'a ImportedPart,
}

/// A plane of a copy laid in the XY plane of its setup.
#[derive(Clone, Copy)]
struct LaidPlane {
    /// The map from the plane, in the copy, to the XY plane of the setup at the level of the plane.
    map: Map2,
    /// What the heights are measured from.
    refs: HeightRefs,
}

/// THE PLANE LAID IN ITS SETUP: carried from the copy into the world by where the copy stands, square to the Z of the
/// setup, mapped onto the XY plane of the setup - the one laying of a 2D operation's plane, for a chain of a copy and
/// the curves of a sketch alike.
fn laid_in_setup(ask: LayAsk<'_>) -> Result<LaidPlane, CamRefusal> {
    let LayAsk { plane, setup, part } = ask;
    // the plane carried into the world by where the copy stands, then into the axes of the setup
    let plane = plane.moved(part.placed).moved(setup.frame.inverse());
    // a 2D operation cuts at a level: its plane square to the Z of the setup, either way
    if plane.normal().get().z.abs() < 1.0 - tol::SAME_WAY {
        return Err(CamRefusal::ChainNotLevel);
    }
    let level = plane.origin.z;
    let setup_frame =
        Frame3::from_normal(Plane { origin: Point3 { x: 0.0, y: 0.0, z: level }, normal: Unit3::Z }, Angle::ZERO);
    let map = Map2::between(Frames { from: plane, to: setup_frame }).ok_or(CamRefusal::ChainNotLevel)?;
    Ok(LaidPlane { map, refs: HeightRefs { stock_top: setup.stock_top(), chain: level } })
}

/// The chain of a copy laid in its setup: of the copy the part holds now ([`laid_in_setup`]).
fn chain_in_setup(chain: &ChainTaken, setup: SetupLaid, part: &ImportedPart) -> Result<LaidChain, CamRefusal> {
    if chain.imports != part.imports {
        return Err(CamRefusal::ChainNotOfCopy);
    }
    let laid = laid_in_setup(LayAsk { plane: chain.plane, setup, part })?;
    Ok(LaidChain { map: laid.map, chain: chain.contour()?.transformed(laid.map), refs: laid.refs })
}

/// A chain laid in the XY plane of its setup.
struct LaidChain {
    /// The map from the plane of the chain, in the copy, to the XY plane of the setup at the level of the chain.
    map: Map2,
    /// The chain carried by it.
    chain: Contour<NameId>,
    /// What the heights are measured from.
    refs: HeightRefs,
}

/// What the heights of an operation are measured from, in the frame of the setup.
#[derive(Clone, Copy, Debug)]
struct HeightRefs {
    /// The top of the stock.
    stock_top: f64,
    /// The plane of the chain.
    chain: f64,
}

/// The four heights resolved, each its reference plus its offset, checked in their order by the toolpath.
fn heights_of(heights: OpHeights, refs: HeightRefs) -> Result<Heights, qymcad_toolpath::InputRefusal> {
    let at = |height: HeightAt| {
        let base = match height.from {
            HeightFrom::StockTop => refs.stock_top,
            HeightFrom::Chain => refs.chain,
            HeightFrom::Zero => 0.0,
        };
        base + height.offset.mm
    };
    Heights::new(HeightsSpec {
        clearance: at(heights.clearance),
        retract: at(heights.retract),
        top: at(heights.top),
        bottom: at(heights.bottom),
    })
}

/// THE PATH OF AN ENGRAVING: its plane laid in the setup ([`laid_in_setup`]), its runs carried by the same map, the
/// centre of the cutter run on them by the 2D profile - no side, direct leads, along the run - its heights resolved as
/// a contour's are, the plane of the curves its chain.
///
/// # Errors
///
/// [`CamRefusal::ChainNotLevel`], [`CamRefusal::CurvesBroken`], [`CamRefusal::Value`] for a value or the order of the
/// heights refused, [`CamRefusal::Path`] for the refusal of the strategy.
/// What the path of an engraving is computed from.
#[derive(Clone, Copy)]
struct EngraveInput<'a> {
    /// The record.
    engrave: &'a crate::EngraveRecord,
    /// The tool it cuts with.
    tool: &'a CamTool,
    /// The setup as it stands.
    setup: SetupLaid,
    /// The part its curves lie on.
    part: &'a ImportedPart,
}

fn engrave_path(input: EngraveInput<'_>) -> Result<PathOf, CamRefusal> {
    let EngraveInput { engrave, tool, setup, part } = input;
    let laid = laid_in_setup(LayAsk { plane: engrave.curves.plane, setup, part })?;
    let runs: Vec<Contour<u32>> = engrave.curves.contours()?.into_iter().map(|run| run.transformed(laid.map)).collect();
    let value = |value| CamRefusal::Value { value };
    let values = engrave.job_values(tool).map_err(value)?;
    let direct = qymcad_toolpath::Lead::Direct;
    let job = ProfileJob {
        chains: &runs,
        side: Side::On,
        tool: values.tool,
        heights: heights_of(engrave.heights, laid.refs).map_err(value)?,
        step_down: values.step_down,
        stock_to_leave: Length::mm(0.0),
        feeds: values.feeds,
        leads: qymcad_toolpath::Leads { lead_in: direct, lead_out: direct },
        direction: qymcad_toolpath::Direction::Climb,
        spindle: SpindleTurn::Clockwise,
    };
    let toolpath = job.toolpath().map_err(|path| CamRefusal::Path { path })?;
    Ok(PathOf { work: PathWork::Moves(toolpath), frame: setup.frame })
}
