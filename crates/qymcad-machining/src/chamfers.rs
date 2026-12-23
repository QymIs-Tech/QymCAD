//! A chamfer of the Machining's section as a request names it: the edges picked on a copy ([`crate::taken`]), the side
//! and the way of milling in their switches, the width of the chamfer, how far the point of the cone goes under it and
//! the cutter's diameter in their fields. The one job owned here: a request read into the chamfer it asks - the one
//! reading of the operation of the section and of the preview of the tool.

use qymcad_cam::{CamTool, ChamferRecord, OperationKind, PartCopyId};
use qymcad_doc::Refusal;
use qymcad_math::Length;
use qymcad_tool::SectionRequest;

use crate::chain::ChainRead;
use crate::cuts::{CutSaid, DIAMETER, OperationAsked};
use crate::section::typed;
use crate::taken::{CurvesAsk, curves_asked};

/// The field of the width of a chamfer across the top of its wall.
pub(crate) const WIDTH: &str = "chamfer-width";
/// The field of how far the point of the cone goes under the foot of the chamfer.
pub(crate) const TIP_OFFSET: &str = "tip-offset";

/// THE CHAMFER `request` ASKS: along the edges its picks make ([`curves_asked`]), of every part picked, cut in the
/// setup chosen, on the side of them chosen, climb or conventional by its switch, by the cone chosen
/// or the fresh chamfer mill of the diameter typed, as wide as typed (1 mm untyped), its point under it by the offset
/// typed (0.5 mm untyped).
///
/// # Errors
///
/// The picks make no chain, its part is in no setup, a value is a formula over names.
pub(crate) fn chamfer_asked(request: &SectionRequest, read: ChainRead<'_>) -> Result<OperationAsked, Refusal> {
    let taken = curves_asked(request, read, CurvesAsk::CHAMFER)?;
    let parts: Vec<PartCopyId> = taken.iter().map(|one| one.curves.part).collect();
    let setup = crate::op_setup::of_parts(request, read.section, &parts)?;
    let number = |field| typed(request, field, &CutSaid::NotNumber);
    let tool = match crate::tools::chosen(request, read)? {
        Some(tool) => tool,
        None => CamTool::fresh_chamfer().typed(number(DIAMETER)?.map(Length::mm)),
    };
    let mut record = ChamferRecord::of(taken.into_iter().map(|one| one.curves).collect());
    record.side = crate::cut_side::asked(request);
    record.direction = crate::wall_fields::direction_asked(request);
    record.width = number(WIDTH)?.map_or(record.width, Length::mm);
    record.tip_offset = number(TIP_OFFSET)?.map_or(record.tip_offset, Length::mm);
    Ok(OperationAsked {
        setup,
        tool,
        kind: OperationKind::Chamfer(record),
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
