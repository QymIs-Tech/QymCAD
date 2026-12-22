//! THE PATH OF A FACING: the whole top of the stock of its setup taken off, down to the level of a face picked or to
//! the top of a part. The one job owned here: a facing turned into its moves.

use qymcad_math::Span2;
use qymcad_toolpath::{FaceJob, RunOut, SpindleTurn};

use crate::height_refs::{HeightRefs, heights_of};
use crate::path::{PathOf, PathWork, plane_laid};
use crate::{
    CamRefusal, CamSection, CamTool, FaceRecord, FaceTo, ImportedPart, OperationId, OperationKind, PartCopyId,
    PartExtent, SetupId, SetupLaid, ZeroHeight,
};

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
    let refs = face_refs(face, setup, part)?;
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

/// What the heights of the facing `face` are measured from: the plane of its face picked, or the top of its part.
fn face_refs(face: &FaceRecord, setup: SetupLaid, part: &ImportedPart) -> Result<HeightRefs, CamRefusal> {
    match &face.to {
        FaceTo::Plane(curves) => Ok(plane_laid(curves, setup, part)?.refs),
        FaceTo::TopOf(of) => top_refs_laid(part, *of, setup),
    }
}

/// Where in the plan of its setup an operation stands: what is cut before it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Before {
    /// Before the operation kept under this id: the worked operations of its setup above it are cut first.
    Op(OperationId),
    /// After every worked operation of the setup: where a new operation is added.
    End,
}

impl CamSection {
    /// THE SETUP `setup` AS AN OPERATION STANDING `before` FINDS IT: measured ([`CamSection::measured`]), its top
    /// faced down to the floor of every worked facing of the setup above it in the plan, each measured from the top
    /// those before it left. The one reading of the material left over a cut: its path, its preview and the
    /// simulation alike. A facing whose face or part is gone leaves the top as it is; an operation not worked in the
    /// setup finds every facing of it, as one added at the end.
    ///
    /// # Errors
    ///
    /// [`CamRefusal::NoSuchSetup`], the refusal of [`CamSection::measured`].
    pub fn measured_before(&self, setup: SetupId, before: Before) -> Result<SetupLaid, CamRefusal> {
        let mut laid = self.measured(self.setup(setup).ok_or(CamRefusal::NoSuchSetup { setup })?)?;
        for entry in self.worked_in(setup) {
            if before == Before::Op(entry.id) {
                break;
            }
            let OperationKind::Face(face) = &entry.op.kind else { continue };
            let Some(part) = self.part(face.to.part()) else { continue };
            let Ok(refs) = face_refs(face, laid, part) else { continue };
            laid = laid.faced_to(refs.level(face.heights.bottom));
        }
        Ok(laid)
    }

    /// THE SETUP `setup` AS THE PROGRAM OF AN OPERATION STANDING `before` READS IT: the material left
    /// ([`CamSection::measured_before`]), its zero moved onto the faced floor where the setup has its tools touched off
    /// there ([`SetupLaid::zero_touched`]). What the path of an operation is computed in, for the view and the program.
    ///
    /// # Errors
    ///
    /// Those of [`CamSection::measured_before`].
    pub fn measured_to_cut(&self, setup: SetupId, before: Before) -> Result<SetupLaid, CamRefusal> {
        Ok(self.measured_before(setup, before)?.zero_touched(self.zero_height_of(setup)?))
    }

    /// WHERE THE TOOL OF AN OPERATION STANDING `before` IN `setup` IS TOUCHED OFF ([`SetupLaid::touch`]).
    ///
    /// # Errors
    ///
    /// Those of [`CamSection::measured_before`].
    pub fn touched_off(&self, setup: SetupId, before: Before) -> Result<ZeroHeight, CamRefusal> {
        Ok(self.measured_before(setup, before)?.touch(self.zero_height_of(setup)?))
    }

    /// Where `setup` asks its tools touched off after a facing.
    fn zero_height_of(&self, setup: SetupId) -> Result<ZeroHeight, CamRefusal> {
        Ok(self.setup(setup).ok_or(CamRefusal::NoSuchSetup { setup })?.zero_height)
    }
}

/// THE HEIGHTS A FACING DOWN TO THE TOP OF `part`, the copy of `of`, IN `setup` IS RESOLVED BY: the top of the stock,
/// the chain the top of the part's box.
///
/// # Errors
///
/// [`CamRefusal::PartUnmeasured`] for a part kept before parts were measured.
pub(crate) fn top_refs_laid(part: &ImportedPart, of: PartCopyId, setup: SetupLaid) -> Result<HeightRefs, CamRefusal> {
    Ok(HeightRefs::of(setup, levels_of(part, of, setup)?.top))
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
