//! THE TRAVEL HEIGHTS OF AN OPERATION in the section "Heights" of its box: the clearance the cutter travels at between
//! chains and holes, and the retract it comes down to at a rapid and feeds from (the plane R of a drilling), both over
//! the top of the stock. The one job owned here: the two fields, the heights a request types read into the operation,
//! the numbers shown while untyped, and the fields set when an operation is reopened - written once for every tool
//! that makes an operation.

use qymcad_cam::{OperationKind, TravelHeights};
use qymcad_doc::{Refusal, ValueInput};
use qymcad_math::Length;
use qymcad_phrase::{Phrase, Said, Tone, key};
use qymcad_tool::kit::{KitFault, builtin};
use qymcad_tool::{
    Condition, FieldAnchor, FieldDefault, FieldKey, FieldSet, FieldSpec, FieldValue, Naming, SectionRequest, Shown,
    SlotKey, ToolSpec, ToolState,
};
use qymcad_value::Quantity;

use crate::cuts::{CutSaid, OperationAsked};
use crate::section::{told, typed};
use crate::tool_parts::{bounded_spec, with_number};

/// The field of the clearance height.
pub(crate) const CLEARANCE: &str = "clearance-height";
/// The field of the retract height.
pub(crate) const RETRACT: &str = "retract-height";

/// The highest a travel height is typed over the stock, mm: past the 600 of the Z travel of a large router.
const MOST_HEIGHT: f64 = 1000.0;
/// What the contract of a tool types into the clearance: another number than the 10 of a fresh operation.
const TYPICAL_CLEARANCE: f64 = 15.0;
/// What the contract of a tool types into the retract: another number than the 5 of a cut and the 2 of a drilling.
const TYPICAL_RETRACT: f64 = 3.0;

/// A field of a travel height: its code and its caption.
struct HeightField {
    code: &'static str,
    caption: qymcad_phrase::Key,
}

/// The two fields in the order of the box.
const FIELDS: [HeightField; 2] = [
    HeightField { code: CLEARANCE, caption: key!("cam-clearance-height") },
    HeightField { code: RETRACT, caption: key!("cam-retract-height") },
];

/// Why the heights typed are not taken.
#[derive(Clone, Copy, Debug)]
enum HeightsSaid {
    /// The retract stands above the clearance: the cutter would travel lower than it feeds from.
    RetractAboveClearance,
}

impl Said for HeightsSaid {
    fn phrase(&self) -> Phrase {
        match self {
            HeightsSaid::RetractAboveClearance => Phrase::new(key!("cam-retract-above-clearance")),
        }
    }

    fn tone(&self) -> Tone {
        match self {
            HeightsSaid::RetractAboveClearance => Tone::Refusal,
        }
    }
}

/// THE TWO FIELDS PUT INTO THE BOX OF `spec`, shown once `slot` is filled, each showing what the operation has until
/// typed ([`offered`]).
///
/// # Errors
///
/// A code of a field is no code.
pub(crate) fn put_on(spec: &mut ToolSpec, slot: &SlotKey) -> Result<(), KitFault> {
    for field in &FIELDS {
        spec.fields.push(FieldSpec {
            key: FieldKey::new(field.code)?,
            caption: builtin(field.caption),
            value: FieldValue::Own(bounded_spec(Quantity::Length, MOST_HEIGHT)),
            default: FieldDefault::Derived,
            anchor: FieldAnchor::InBox,
            naming: Naming::Plain,
            shown: Shown::When(Condition::Filled(slot.clone())),
        });
    }
    Ok(())
}

/// Whether `key` is one of the two fields: what the section "Heights" holds.
pub(crate) fn holds(key: &FieldKey) -> bool {
    matches!(key.as_str(), CLEARANCE | RETRACT)
}

/// `state` with the travel heights of `kind` in their fields: what the reopening of an operation opens on.
pub(crate) fn reopened(state: ToolState, kind: &OperationKind) -> ToolState {
    let travel = kind.travel();
    with_number(with_number(state, CLEARANCE, travel.clearance.mm), RETRACT, travel.retract.mm)
}

/// The travel heights of `kind` as its fields show them while untyped.
pub(crate) fn offered(kind: &OperationKind) -> impl Iterator<Item = FieldSet> {
    let travel = kind.travel();
    let set = |code: &str, height: Length| {
        FieldKey::new(code).ok().map(|field| FieldSet { field, input: ValueInput::Literal(height.mm) })
    };
    [set(CLEARANCE, travel.clearance), set(RETRACT, travel.retract)].into_iter().flatten()
}

/// What the contract of a tool types into the field `key`, if it is one of the two.
pub(crate) fn typical(key: &FieldKey) -> Option<f64> {
    match key.as_str() {
        CLEARANCE => Some(TYPICAL_CLEARANCE),
        RETRACT => Some(TYPICAL_RETRACT),
        _ => None,
    }
}

/// `asked` WITH THE TRAVEL HEIGHTS `request` TYPES, each untyped one as the operation has it.
///
/// # Errors
///
/// A height is typed as a formula over names, or the retract stands above the clearance.
pub(crate) fn raised(asked: OperationAsked, request: &SectionRequest) -> Result<OperationAsked, Refusal> {
    let own = asked.kind.travel();
    let clearance = typed(request, CLEARANCE, &CutSaid::NotNumber)?.map_or(own.clearance, Length::mm);
    let retract = typed(request, RETRACT, &CutSaid::NotNumber)?.map_or(own.retract, Length::mm);
    if retract.mm > clearance.mm {
        return Err(told(&HeightsSaid::RetractAboveClearance));
    }
    let mut kind = asked.kind;
    kind.set_travel(TravelHeights { clearance, retract });
    Ok(OperationAsked { kind, ..asked })
}
