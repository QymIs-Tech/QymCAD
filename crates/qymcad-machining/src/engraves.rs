//! An engraving of the Machining's section as a request names it: the curves picked of a sketch or on a copy
//! ([`crate::taken`]), the depth below them, the cutter's diameter and the step in their fields. The one job owned
//! here: a request read into the engraving it asks - the one reading of the operation of the section and of the
//! preview of the tool.

use qymcad_cam::{EngraveRecord, HeightAt, HeightFrom, OperationKind};
use qymcad_doc::Refusal;
use qymcad_math::Length;
use qymcad_tool::SectionRequest;

use crate::chain::ChainRead;
use crate::cuts::{CutSaid, DEPTH, DIAMETER, OperationAsked, STEP};
use crate::section::typed;
use crate::taken::{CurvesAsk, curves_asked, one_taken};

/// THE ENGRAVING `request` ASKS: the curves its picks make ([`curves_asked`]), cut in the setup chosen, the
/// cutter of the diameter typed (1 mm untyped), down from the plane of the curves by the depth typed (0.5 mm untyped),
/// in steps of the step typed (the whole depth untyped).
///
/// # Errors
///
/// The picks make no curves, the part is in no setup, a value is a formula over names.
pub(crate) fn engrave_asked(request: &SectionRequest, read: ChainRead<'_>) -> Result<OperationAsked, Refusal> {
    let curves = one_taken(curves_asked(request, read, CurvesAsk::LINE)?)?.curves;
    let setup = crate::op_setup::of_parts(request, read.section, &[curves.part])?;
    let number = |field| typed(request, field, &CutSaid::NotNumber);
    let mut record = EngraveRecord::of(curves);
    let tool = match crate::tools::chosen(request, read)? {
        Some(tool) => tool,
        None => qymcad_cam::CamTool::fresh_engraver().typed(number(DIAMETER)?.map(Length::mm)),
    };
    let depth = number(DEPTH)?.unwrap_or(qymcad_cam::FIRST_DEPTH);
    record.heights.bottom = HeightAt { from: HeightFrom::Chain, offset: Length::mm(-depth) };
    record.step_down = number(STEP)?.map_or(Length::mm(depth), Length::mm);
    Ok(OperationAsked {
        setup,
        tool,
        kind: OperationKind::Engrave(record),
        coolant: crate::op_coolant::COOLANT.asked(request),
        part_at: None,
        beside: Vec::new(),
        bottom: None,
        rates_said: Vec::new(),
    })
}
