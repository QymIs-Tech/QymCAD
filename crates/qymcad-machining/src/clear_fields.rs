//! How a pocket takes its material and what of it, as its tool shows it: by rings or adaptive, all of it or what the
//! operations before left ([`CUTS`]), chosen in the section of its passes, the field of the stepover named the load
//! while adaptive is chosen. The one job owned here: those choices, their rows, what a request asks by them and a
//! pocket reopened put back in them.

use qymcad_cam::{OperationKind, PocketRecord};
use qymcad_phrase::{Phrase, key};
use qymcad_tool::kit::KitFault;
use qymcad_tool::{
    BoxRow, FieldKey, ModeCase, ModeIs, OptionOf, OptionWords, Outcome, SectionRequest, ToolSpec, ToolState,
};
use qymcad_toolpath::ClearBy;

use crate::card_fields::{Choosable, Offered};
use crate::cuts::{CutSort, STEPOVER};
use crate::op_choice::OpChoice;
use crate::op_cuts::CUTS;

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

/// The choices put on the spec of a tool of a cut of `sort`: a pocket's alone.
///
/// # Errors
///
/// A code is no code.
pub(crate) fn put_on(spec: &mut ToolSpec, sort: CutSort) -> Result<(), KitFault> {
    match sort {
        CutSort::Pocket => spec.modes.extend([CUTS.spec()?, CLEARING.spec()?]),
        CutSort::Contour | CutSort::Flats | CutSort::Face | CutSort::Slot => {}
    }
    Ok(())
}

/// The rows of the choices in the box of the tool of `spec`: what is cut, then how; none for a tool that has none.
pub(crate) fn rows(spec: &ToolSpec) -> impl Iterator<Item = BoxRow> {
    [CUTS.row(spec), CLEARING.row(spec)].into_iter().flatten()
}

/// What is chosen, as a request carries it.
pub(crate) fn chosen(state: &ToolState) -> impl Iterator<Item = ModeIs> {
    [CUTS.chosen(state), CLEARING.chosen(state)].into_iter().flatten()
}

/// What the contract of a tool of a cut of `sort` chooses, each making what `made` says.
///
/// # Errors
///
/// A code is no code.
pub(crate) fn cases(sort: CutSort, made: &Outcome) -> Result<Vec<ModeCase>, KitFault> {
    match sort {
        CutSort::Pocket => Ok([CUTS.cases(made)?, CLEARING.cases(made)?].concat()),
        CutSort::Contour | CutSort::Flats | CutSort::Face | CutSort::Slot => Ok(Vec::new()),
    }
}

/// `record` with what `request` asks.
pub(crate) fn of_pocket(request: &SectionRequest, record: PocketRecord) -> PocketRecord {
    PocketRecord { cuts: CUTS.asked(request), clearing: CLEARING.asked(request), ..record }
}

/// What the field of the stepover is called while adaptive is chosen in `state`: the load.
pub(crate) fn words(state: &ToolState) -> Option<OptionWords> {
    let adaptive = CLEARING.is(ClearBy::Adaptive).ok()?;
    let of = OptionOf::Field(FieldKey::new(STEPOVER).ok()?);
    adaptive.holds(state).then(|| OptionWords { of, word: Phrase::new(key!("cam-clearing-load")), hint: None })
}

/// `state` with the choices of the pocket `kind` put back; another operation leaves it as it is.
pub(crate) fn reopened(state: ToolState, kind: &OperationKind) -> ToolState {
    match kind {
        OperationKind::Pocket(record) => CUTS.put(CLEARING.put(state, record.clearing), record.cuts),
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
