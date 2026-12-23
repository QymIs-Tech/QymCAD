//! How a pocket takes its material, as its tool shows it: by rings or adaptive, chosen in the section of its passes,
//! the field of the stepover named the load while adaptive is chosen. The one job owned here: that choice, its row,
//! what a request asks by it and a pocket reopened put back in it.

use qymcad_cam::OperationKind;
use qymcad_phrase::{Phrase, key};
use qymcad_tool::kit::KitFault;
use qymcad_tool::{
    BoxRow, FieldKey, ModeCase, ModeIs, OptionOf, OptionWords, Outcome, SectionRequest, ToolSpec, ToolState,
};
use qymcad_toolpath::ClearBy;

use crate::card_fields::{Choosable, Offered};
use crate::cuts::{CutSort, STEPOVER};
use crate::op_choice::OpChoice;

/// THE WAY A POCKET TAKES ITS MATERIAL: by rings until adaptive is chosen.
pub(crate) const CLEARING: OpChoice<ClearBy> = OpChoice {
    group: "clearing",
    caption: key!("cam-clearing"),
    all: &[
        Offered::new(ClearBy::Rings, Choosable { code: "rings", word: key!("cam-clearing-rings") }),
        Offered::new(ClearBy::Adaptive, Choosable { code: "adaptive", word: key!("cam-clearing-adaptive") }),
    ],
    usual: ClearBy::Rings,
};

/// The choice put on the spec of a tool of a cut of `sort`: a pocket's alone.
///
/// # Errors
///
/// A code is no code.
pub(crate) fn put_on(spec: &mut ToolSpec, sort: CutSort) -> Result<(), KitFault> {
    match sort {
        CutSort::Pocket => spec.modes.push(CLEARING.spec()?),
        CutSort::Contour | CutSort::Flats | CutSort::Face | CutSort::Slot => {}
    }
    Ok(())
}

/// The row of the choice in the box of the tool of `spec`; `None` for a tool that has no such choice.
pub(crate) fn row(spec: &ToolSpec) -> Option<BoxRow> {
    CLEARING.row(spec)
}

/// What is chosen, as a request carries it.
pub(crate) fn chosen(state: &ToolState) -> Option<ModeIs> {
    CLEARING.chosen(state)
}

/// What the contract of a tool of a cut of `sort` chooses, each making what `made` says.
///
/// # Errors
///
/// A code is no code.
pub(crate) fn cases(sort: CutSort, made: &Outcome) -> Result<Vec<ModeCase>, KitFault> {
    match sort {
        CutSort::Pocket => CLEARING.cases(made),
        CutSort::Contour | CutSort::Flats | CutSort::Face | CutSort::Slot => Ok(Vec::new()),
    }
}

/// What `request` asks.
pub(crate) fn asked(request: &SectionRequest) -> ClearBy {
    CLEARING.asked(request)
}

/// What the field of the stepover is called while adaptive is chosen in `state`: the load.
pub(crate) fn words(state: &ToolState) -> Option<OptionWords> {
    let adaptive = CLEARING.is(ClearBy::Adaptive).ok()?;
    let of = OptionOf::Field(FieldKey::new(STEPOVER).ok()?);
    adaptive.holds(state).then(|| OptionWords { of, word: Phrase::new(key!("cam-clearing-load")), hint: None })
}

/// `state` with the choice of the pocket `kind` put back; another operation leaves it as it is.
pub(crate) fn reopened(state: ToolState, kind: &OperationKind) -> ToolState {
    match kind {
        OperationKind::Pocket(record) => CLEARING.put(state, record.clearing),
        OperationKind::Surface(_)
        | OperationKind::Contour(_)
        | OperationKind::Flats(_)
        | OperationKind::Face(_)
        | OperationKind::Slot(_)
        | OperationKind::Drill(_)
        | OperationKind::Bore(_)
        | OperationKind::Thread(_)
        | OperationKind::Engrave(_)
        | OperationKind::VCarve(_)
        | OperationKind::Chamfer(_) => state,
    }
}
