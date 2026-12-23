//! An engraving and a V-carving of the Machining's section as a request names them: the curves picked of a sketch or
//! on a copy ([`crate::taken`]), the depth below them, the cutter's diameter and the step in their fields. The one job
//! owned here: a request read into the engraving or the V-carving it asks - the one reading of the operation of the
//! section and of the preview of the tool.

use qymcad_cam::{CamTool, EngraveRecord, HeightAt, HeightFrom, OperationKind};
use qymcad_doc::Refusal;
use qymcad_math::Length;
use qymcad_tool::SectionRequest;

use crate::chain::ChainRead;
use crate::cuts::{CutSaid, DEPTH, DIAMETER, OperationAsked, STEP};
use crate::named::OperationSort;
use crate::section::typed;
use crate::taken::{CurvesAsk, curves_asked, one_taken};

/// The cuts of a sketch by the point of a cutter: along its curves, or carving the regions they close.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum LineSort {
    /// The centre of the cutter along the curves at one depth.
    Engrave,
    /// The regions carved by the flanks of a cone, each place as deep as its stroke is wide.
    VCarve,
}

impl LineSort {
    /// Every sort, in the order of the bar.
    pub(crate) const ALL: [LineSort; 2] = [LineSort::Engrave, LineSort::VCarve];

    /// The sort of the operations it makes.
    pub(crate) fn operation(self) -> OperationSort {
        match self {
            LineSort::Engrave => OperationSort::Engrave,
            LineSort::VCarve => OperationSort::VCarve,
        }
    }

    /// The depth a fresh one goes to below its curves, mm: the depth of an engraving, the deepest of a V-carving.
    pub(crate) fn first_depth(self) -> f64 {
        match self {
            LineSort::Engrave => qymcad_cam::FIRST_DEPTH,
            LineSort::VCarve => qymcad_cam::FIRST_CARVE_DEPTH,
        }
    }

    /// The cutter a fresh one cuts with: the engraver, or the V-bit.
    pub(crate) fn fresh_tool(self) -> CamTool {
        match self {
            LineSort::Engrave => CamTool::fresh_engraver(),
            LineSort::VCarve => CamTool::fresh_v_bit(),
        }
    }

    /// Its record, if `kind` is an operation of this sort.
    pub(crate) fn record_of(self, kind: &OperationKind) -> Option<&EngraveRecord> {
        match (self, kind) {
            (LineSort::Engrave, OperationKind::Engrave(record)) | (LineSort::VCarve, OperationKind::VCarve(record)) => {
                Some(record)
            }
            (LineSort::Engrave | LineSort::VCarve, _) => None,
        }
    }
}

/// THE ENGRAVING OR THE V-CARVING `request` ASKS of `sort`: the curves its picks make ([`curves_asked`]) - any of a
/// sketch for an engraving, those that close regions for a V-carving - cut in the setup chosen, the cutter of the
/// diameter typed (an engraver of 1 mm, a V-bit of 6 mm untyped), down from the plane of the curves by the depth typed
/// (0.5 mm, at most 3 mm untyped), in steps of the step typed (the whole depth untyped).
///
/// # Errors
///
/// The picks make no curves, the part is in no setup, a value is a formula over names.
pub(crate) fn line_asked(
    request: &SectionRequest,
    read: ChainRead<'_>,
    sort: LineSort,
) -> Result<OperationAsked, Refusal> {
    let ask = match sort {
        LineSort::Engrave => CurvesAsk::LINE,
        LineSort::VCarve => CurvesAsk::CARVE,
    };
    let curves = one_taken(curves_asked(request, read, ask)?)?.curves;
    let setup = crate::op_setup::of_parts(request, read.section, &[curves.part])?;
    let number = |field| typed(request, field, &CutSaid::NotNumber);
    let mut record = match sort {
        LineSort::Engrave => EngraveRecord::of(curves),
        LineSort::VCarve => EngraveRecord::carving(curves),
    };
    let tool = match crate::tools::chosen(request, read)? {
        Some(tool) => tool,
        None => sort.fresh_tool().typed(number(DIAMETER)?.map(Length::mm)),
    };
    let depth = number(DEPTH)?.unwrap_or(sort.first_depth());
    record.heights.bottom = HeightAt { from: HeightFrom::Chain, offset: Length::mm(-depth) };
    record.step_down = number(STEP)?.map_or(Length::mm(depth), Length::mm);
    record.between = crate::op_between::BETWEEN.asked(request);
    let kind = match sort {
        LineSort::Engrave => OperationKind::Engrave(record),
        LineSort::VCarve => OperationKind::VCarve(record),
    };
    Ok(OperationAsked {
        setup,
        tool,
        kind,
        coolant: crate::op_coolant::COOLANT.asked(request),
        turn: crate::op_spindle::SPINDLE_TURN.asked(request),
        zero: qymcad_cam::OpZero::AsSetup,
        part_at: None,
        beside: Vec::new(),
        neighbours: Vec::new(),
        bottom: None,
        said: Vec::new(),
    })
}
