//! The toolpath of an operation, computed from its record, the setup it is cut in and the part its chain lies on.
//! The one job owned here: the values of a record made the checked inputs of a strategy of `qymcad-toolpath` and the
//! strategy run, so every reader of a path - the preview of the tool, the path laid at rest, the program written -
//! gets the same moves for the same record. A path is no data of the document: it is computed again from what the
//! document keeps.

use qymcad_curve2::{Frames, Map2};
use qymcad_math::{Angle, Frame3, Length, Plane, Point3, Unit3, tol};
use qymcad_toolpath::{Heights, HeightsSpec, ProfileJob, Side, SpindleTurn, Toolpath};

use crate::{CamRefusal, ContourRecord, ContourSide, HeightAt, HeightFrom, ImportedPart, OpHeights, SetupLaid};

/// What a path is computed from: the operation, the setup it is cut in as measured, the part its chain lies on.
#[derive(Clone, Copy, Debug)]
pub struct PathInput<'a> {
    /// The record of the contour.
    pub contour: &'a ContourRecord,
    /// The setup as it stands: its stock and its zero.
    pub setup: SetupLaid,
    /// The part the chain lies on: where its copy stands in the world.
    pub part: &'a ImportedPart,
}

/// What a path was computed as: the moves in the frame of the setup - its zero the origin, the axes of the world, as
/// the machine reads them - and where that zero stands in the world.
#[derive(Clone, Debug, PartialEq)]
pub struct PathOf {
    /// The moves, in the frame of the setup.
    pub toolpath: Toolpath,
    /// The zero of the setup in the world: a point of a move stands at the zero plus its coordinates.
    pub zero: Point3,
}

/// What the path of any operation is computed from: the operation, its setup as measured, the part it cuts.
#[derive(Clone, Copy, Debug)]
pub struct OperationInput<'a> {
    /// The operation.
    pub op: &'a crate::CamOperation,
    /// Its setup as it stands.
    pub setup: SetupLaid,
    /// The part it cuts.
    pub part: &'a ImportedPart,
}

/// THE PATH OF AN OPERATION, whatever its kind: the one door the preview of its tool, the view at rest and the program
/// written read a path by, each kind computed by its strategy ([`contour_path`] for a contour).
///
/// # Errors
///
/// The refusal of the strategy of its kind.
pub fn operation_path(input: OperationInput<'_>) -> Result<PathOf, CamRefusal> {
    let OperationInput { op, setup, part } = input;
    match &op.kind {
        crate::OperationKind::Contour(contour) => contour_path(PathInput { contour, setup, part }),
    }
}

/// THE PATH OF A CONTOUR: its chain carried from the copy into the world by where the copy stands, laid on the XY plane
/// of the setup, its heights resolved against the top of the stock, the chain and the zero, the 2D profile run.
///
/// # Errors
///
/// [`CamRefusal::ChainNotOfCopy`] for a chain taken from an earlier copy of the part, [`CamRefusal::ChainNotLevel`] for
/// one not square to the axis of the setup, [`CamRefusal::ChainNotClosed`], [`CamRefusal::Value`] for a value or the
/// order of the heights refused, [`CamRefusal::Path`] for the refusal of the strategy.
pub fn contour_path(input: PathInput<'_>) -> Result<PathOf, CamRefusal> {
    let PathInput { contour, setup, part } = input;
    if contour.chain.imports != part.imports {
        return Err(CamRefusal::ChainNotOfCopy);
    }
    let zero = setup.zero;
    let plane = contour.chain.plane.moved(part.placed);
    // a 2D contour cuts at a level: the plane of its chain square to the Z of the setup, either way
    if plane.normal().get().z.abs() < 1.0 - tol::SAME_WAY {
        return Err(CamRefusal::ChainNotLevel);
    }
    let level = plane.origin.z - zero.z;
    let setup_frame = Frame3::from_normal(
        Plane { origin: Point3 { x: zero.x, y: zero.y, z: plane.origin.z }, normal: Unit3::Z },
        Angle::ZERO,
    );
    let map = Map2::between(Frames { from: plane, to: setup_frame }).ok_or(CamRefusal::ChainNotLevel)?;
    let chain = contour.chain.contour()?.transformed(map);
    let value = |value| CamRefusal::Value { value };
    let values = contour.job_values().map_err(value)?;
    let refs = HeightRefs { stock_top: setup.stock.max.z - zero.z, chain: level };
    let job = ProfileJob {
        chains: std::slice::from_ref(&chain),
        side: match contour.side {
            ContourSide::Outside => Side::Outside,
            ContourSide::Inside => Side::Inside,
        },
        tool: values.tool,
        heights: heights_of(contour.heights, refs).map_err(value)?,
        step_down: values.step_down,
        stock_to_leave: Length::mm(0.0),
        feeds: values.feeds,
        leads: values.leads,
        direction: contour.direction,
        spindle: SpindleTurn::Clockwise,
    };
    let toolpath = job.toolpath().map_err(|path| CamRefusal::Path { path })?;
    Ok(PathOf { toolpath, zero })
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
