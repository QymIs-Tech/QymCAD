//! THE PATH OF A FACING: the whole top of the stock of its setup taken off, down to the level of a face picked or to
//! the top of a part. The one job owned here: a facing turned into its moves.

use qymcad_math::Span2;
use qymcad_toolpath::{FaceJob, RunOut, SpindleTurn};

use crate::path::{HeightRefs, PathOf, PathWork, heights_of, plane_laid};
use crate::{CamRefusal, CamTool, FaceRecord, FaceTo, ImportedPart, PartCopyId, PartExtent, SetupLaid};

/// What the path of a facing is computed from: the record, its tool, the setup whose stock it takes the top off, the
/// part it goes down to.
#[derive(Clone, Copy)]
pub(crate) struct FaceInput<'a> {
    /// The record.
    pub(crate) face: &'a FaceRecord,
    /// The tool.
    pub(crate) tool: &'a CamTool,
    /// The setup as it stands.
    pub(crate) setup: SetupLaid,
    /// The part its face lies on, or whose top it goes down to.
    pub(crate) part: &'a ImportedPart,
    /// The way the spindle turns as it cuts: climb and conventional are told from it.
    pub(crate) turn: SpindleTurn,
}

/// THE PATH OF A FACING: the whole top of the stock of its setup, as the spindle sees it, taken off down to what it
/// goes down to ([`FaceTo`]) in straight rows; its heights resolved as a contour's are, the chain the level of the face
/// or the top of the part.
///
/// # Errors
///
/// The refusal of the plane of the face picked, of the values of the record, or of the strategy.
pub(crate) fn face_path(input: FaceInput<'_>) -> Result<PathOf, CamRefusal> {
    let FaceInput { face, tool, setup, part, turn } = input;
    let refs = match &face.to {
        FaceTo::Plane(curves) => plane_laid(curves, setup, part)?.refs,
        FaceTo::TopOf(of) => top_refs_laid(part, *of, setup)?,
    };
    let value = |value| CamRefusal::Value { value };
    let values = face.job_values(tool).map_err(value)?;
    let stock = setup.block;
    let job = FaceJob {
        area: Span2 { min: stock.min.flat(), max: stock.max.flat() },
        tool: values.tool,
        heights: heights_of(face.heights, refs).map_err(value)?,
        step_down: values.step_down,
        stepover: face.stepover(tool).map_err(value)?,
        run_out: RunOut::new(face.run_out).map_err(value)?,
        feeds: values.feeds,
        rows: face.rows,
        spindle: turn,
        between: face.between,
    };
    let toolpath = job.toolpath().map_err(|refusal| CamRefusal::Facing { facing: refusal })?;
    Ok(PathOf { work: PathWork::Moves(toolpath), frame: setup.frame })
}

/// THE HEIGHTS A FACING DOWN TO THE TOP OF `part`, the copy of `of`, IN `setup` IS RESOLVED BY: the top of the stock,
/// the chain the top of the part's box.
///
/// # Errors
///
/// [`CamRefusal::PartUnmeasured`] for a part kept before parts were measured.
pub(crate) fn top_refs_laid(part: &ImportedPart, of: PartCopyId, setup: SetupLaid) -> Result<HeightRefs, CamRefusal> {
    Ok(HeightRefs { stock_top: setup.stock_top(), chain: levels_of(part, of, setup)?.top })
}

/// How high the box of a part stands in a setup, over its zero: the side the spindle meets first and the side on the
/// table. The box is measured where the part is laid: of a part tipped by right angles its top is the part's own, of
/// one tipped askew it stands over it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PartLevels {
    /// The highest corner of its box toward the spindle.
    pub top: f64,
    /// The lowest corner of its box.
    pub bottom: f64,
}

/// THE LEVELS OF `part`, the copy of `of`, AS `setup` SEES IT: the highest and the lowest corner of its box.
///
/// # Errors
///
/// [`CamRefusal::PartUnmeasured`] for a part kept before parts were measured.
pub(crate) fn levels_of(part: &ImportedPart, of: PartCopyId, setup: SetupLaid) -> Result<PartLevels, CamRefusal> {
    let PartExtent::Measured(span) = part.extent else { return Err(CamRefusal::PartUnmeasured { part: of }) };
    let levels = span.corners().map(|corner| setup.in_setup(corner).z);
    let top = levels.into_iter().fold(f64::NEG_INFINITY, f64::max);
    let bottom = levels.into_iter().fold(f64::INFINITY, f64::min);
    Ok(PartLevels { top, bottom })
}
