//! WHAT A CHANGE OF THE PLAN ITSELF ASKS of the section: a name given, a row or a setup carried to another place, a
//! manual step changed. The one job owned here: a request on the rows of the plan read into the ask of the data.

use qymcad_cam::{CamSection, ManualChangeAsk, MoveAsk, OperationId, PlanRow, RenameAsk, Renamed, SetupId};
use qymcad_doc::Refusal;
use qymcad_tool::SectionRequest;

use crate::named::{SectionRecord, named, named_in};

/// The field of the name of a request that gives a record another.
pub(crate) const NAME: &str = "name";

/// The setup or the operation `request` names, named by its text.
pub(crate) fn renamed(request: &SectionRequest) -> Result<RenameAsk, Refusal> {
    let of = match named::<SetupId>(request) {
        Ok(setup) => Renamed::Setup(setup),
        Err(_) => Renamed::Operation(named(request)?),
    };
    let typed = request.words.iter().find(|set| set.field.as_str() == NAME);
    Ok(RenameAsk { of, name: typed.map(|set| set.text.clone()).unwrap_or_default() })
}

/// The record `request` names - a row of the plan, a setup - carried before or after the one it was let go on.
pub(crate) fn record_carried<Id: SectionRecord>(request: &SectionRequest) -> Result<MoveAsk<Id>, Refusal> {
    let place = crate::named::place_asked(request)?;
    Ok(MoveAsk { id: named(request)?, onto: named_in(request, crate::named::ONTO)?, place })
}

/// The manual step `request` names made as it asks.
pub(crate) fn step_changed(request: &SectionRequest, held: &CamSection) -> Result<ManualChangeAsk, Refusal> {
    let id: OperationId = named(request)?;
    let step = crate::manuals::asked(request, held, held.row(id).and_then(PlanRow::manual))?;
    Ok(ManualChangeAsk { id, step })
}
