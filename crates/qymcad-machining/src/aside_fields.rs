//! The passes aside of a contour, as its tool shows them: one pass along the walls, or passes from the edge of the
//! stock in, chosen in the section of its passes, with the stepover between them while they are chosen. The one job
//! owned here: that choice, its row and its field, what a request asks by them, a contour reopened put back in them,
//! and the word of the thin walls one pass leaves.

use qymcad_cam::{CamSection, OperationDraft, OperationKind, PocketRecord};
use qymcad_doc::Refusal;
use qymcad_math::Length;
use qymcad_notice::Notice;
use qymcad_phrase::{Arg, Phrase, Tone, key};
use qymcad_tool::kit::KitFault;
use qymcad_tool::{
    BoxRow, FieldDefault, FieldKey, ModeCase, ModeIs, Outcome, SectionRequest, SlotKey, ToolSpec, ToolState,
};
use qymcad_value::Quantity;

use crate::card_fields::{Choosable, Offered};
use crate::cuts::{CutSort, STEPOVER, length_typed};
use crate::op_choice::OpChoice;
use crate::tool_parts::{BoxField, bounded_spec, kept, put_field};

/// How far aside a contour is cut.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum AsideBy {
    /// One pass along the walls, a kerf wide.
    OnePass,
    /// Passes from the edge of the stock in to the walls.
    StockEdge,
}

/// THE PASSES ASIDE OF A CONTOUR: one until those from the edge of the stock are chosen.
const ASIDE: OpChoice<AsideBy> = OpChoice {
    group: "aside",
    caption: key!("cam-aside"),
    all: &[
        Offered::new(AsideBy::OnePass, Choosable { code: "one", word: key!("cam-aside-one") }),
        Offered::new(AsideBy::StockEdge, Choosable { code: "stock-edge", word: key!("cam-aside-stock-edge") }),
    ],
    usual: AsideBy::OnePass,
};

/// The widest stepover typed, mm: past the radius of any cutter, which refuses a wider one than its own.
const WIDEST: f64 = 1000.0;

/// The choice and the field of the stepover put on the spec of a tool of a cut of `sort`, a contour's alone, the field
/// shown once something is picked in `curves` and the passes are chosen.
///
/// # Errors
///
/// A code is no code.
pub(crate) fn put_on(spec: &mut ToolSpec, curves: &SlotKey, sort: CutSort) -> Result<(), KitFault> {
    match sort {
        CutSort::Contour => {
            spec.modes.push(ASIDE.spec()?);
            let field = BoxField {
                code: STEPOVER,
                caption: key!("cam-stepover"),
                value: bounded_spec(Quantity::Length, WIDEST),
                default: FieldDefault::Derived,
                when: Some(ASIDE.is(AsideBy::StockEdge)?),
            };
            put_field(spec, curves, field)
        }
        CutSort::Pocket | CutSort::Flats | CutSort::Face | CutSort::Slot => Ok(()),
    }
}

/// The row of the choice in the box of the tool of `spec`; `None` for a tool that has no such choice.
pub(crate) fn row(spec: &ToolSpec) -> Option<BoxRow> {
    ASIDE.row(spec)
}

/// What is chosen, as a request carries it.
pub(crate) fn chosen(state: &ToolState) -> Option<ModeIs> {
    ASIDE.chosen(state)
}

/// What the contract of a tool of a cut of `sort` chooses, each making what `made` says.
///
/// # Errors
///
/// A code is no code.
pub(crate) fn cases(sort: CutSort, made: &Outcome) -> Result<Vec<ModeCase>, KitFault> {
    match sort {
        CutSort::Contour => ASIDE.cases(made),
        CutSort::Pocket | CutSort::Flats | CutSort::Face | CutSort::Slot => Ok(Vec::new()),
    }
}

/// How far apart the passes aside `request` asks stand, `offered` until typed; `None` for one pass along the walls.
///
/// # Errors
///
/// The value is a formula over names.
pub(crate) fn asked(request: &SectionRequest, offered: Length) -> Result<Option<Length>, Refusal> {
    match ASIDE.asked(request) {
        AsideBy::OnePass => Ok(None),
        AsideBy::StockEdge => Ok(Some(length_typed(request, STEPOVER)?.unwrap_or(offered))),
    }
}

/// `state` with the passes aside of the contour `kind` put back; another operation leaves it as it is.
pub(crate) fn reopened(mut state: ToolState, kind: &OperationKind) -> ToolState {
    match kind {
        OperationKind::Contour(record) => {
            let Some(stepover) = record.aside else { return ASIDE.put(state, AsideBy::OnePass) };
            if let Ok(field) = FieldKey::new(STEPOVER) {
                state.fields.insert(field, kept(stepover.mm));
            }
            ASIDE.put(state, AsideBy::StockEdge)
        }
        OperationKind::Surface(_)
        | OperationKind::Pocket(_)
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

/// WHAT IS SAID OF THE STOCK ROUND THE CONTOUR `op` BEFORE IT IS CUT in `section`: how thick the thin walls are that
/// one pass leaves of it ([`qymcad_cam::thin_walls_left`]) and what takes them off. `None` where it leaves none, for
/// another operation, and for one refused, which says why itself.
pub(crate) fn walls_said(op: &OperationDraft, section: &CamSection) -> Option<Notice> {
    let thick = crate::path_view::thin_walls(op, section).ok().flatten()?;
    let phrase = Phrase::new(key!("cam-aside-thin-walls"))
        .with("thick", Arg::length(thick.mm))
        .with("choice", Arg::Phrase(Box::new(Phrase::new(key!("cam-aside-stock-edge")))));
    Some(Notice { tone: Tone::Warning, phrase })
}

/// The stepover offered to a contour cut by the cutter of `tool`: that of a pocket.
pub(crate) fn usual_stepover(tool: &qymcad_cam::CamTool) -> Length {
    PocketRecord::usual_stepover(tool)
}
