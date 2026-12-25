//! WHERE A REFUSAL OF THE OPERATION LANDS IN THE TOOL: the field, the slot or the group of modes whose input or stored
//! value it names, else the tool as a whole. A refusal placed at no field is said and marks nothing, so every number a
//! person types is found here by the code or the key its operation refuses it at.

use qymcad_doc::{DocView, InputSlot, Refusal, RefusalPlace};
use qymcad_ops::{
    DIMENSION_CODE, FIRST_LEG_CODE, FeatureOp, FieldTable, OpRequest, SECOND_LEG_CODE, SketchSize, comp_pattern_code,
    datum_label,
};

use super::{drafted_kind, heart, value_key};
use crate::{FieldSpec, InputRef, OpField, ToolSpec, ToolState};

/// Whether a draft makes or changes a datum: a refusal of one of its numbers not made yet names the field by its
/// caption ([`datum_label`]).
fn drafts_datum(draft: Option<&OpRequest>) -> Drafted {
    match draft.map(heart) {
        Some(OpRequest::Feature(FeatureOp::NewDatum(_) | FeatureOp::ChangeDatum(_))) => Drafted::Datum,
        Some(_) | None => Drafted::Other,
    }
}

/// What a draft makes, as far as the caption of a refused number goes.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Drafted {
    /// A datum made or changed.
    Datum,
    /// Anything else.
    Other,
}

/// A tool whose request was refused.
#[derive(Clone, Copy)]
pub struct RefusedTool<'a> {
    /// Its declaration.
    pub spec: &'a ToolSpec,
    /// How it stands.
    pub state: &'a ToolState,
    /// The request refused; `None` where it is not known any more.
    pub draft: Option<&'a OpRequest>,
    /// The document it was asked of.
    pub doc: &'a DocView<'a>,
}

/// Where a refusal of the operation lands in the tool: the field or slot or mode group whose code the refused input
/// names (for a node or a body move not made yet, a field is also named by its caption in the kind's field table, for
/// a datum not made yet by [`datum_label`]), the field whose stored value the refusal names by the one rule from a
/// field and the record edited to a key ([`value_key`]), else the tool as a whole.
#[must_use]
pub fn refusal_place(tool: &RefusedTool<'_>, refusal: &Refusal) -> InputRef {
    let RefusedTool { spec, state, draft, doc } = *tool;
    match &refusal.at {
        RefusalPlace::Input(input) => input_place(spec, state, draft, input),
        RefusalPlace::Value(key) => {
            let stores = |field: &FieldSpec| {
                field.value.op().and_then(|op| value_key(op, &state.editing, doc)).is_some_and(|stored| stored == *key)
            };
            shown_first(spec, state, stores).map_or(InputRef::Whole, |f| InputRef::Field(f.key.clone()))
        }
        RefusalPlace::Record(_) | RefusalPlace::Whole => InputRef::Whole,
    }
}

/// The place of a refusal of an input the refusal names by its code: the field, then the slot, then the mode group
/// whose code it is (for a node or a body move not made yet, a field is also named by its caption in the kind's field
/// table, for a datum not made yet by [`datum_label`]), else the tool as a whole.
fn input_place(spec: &ToolSpec, state: &ToolState, draft: Option<&OpRequest>, input: &InputSlot) -> InputRef {
    let labelled = |field: &FieldSpec| match field.value.op() {
        Some(OpField::Feature { kind: _, field }) => drafted_kind(draft)
            .and_then(|kind| kind.decl(*field))
            .is_some_and(|decl| decl.label.as_str() == input.code.as_str()),
        Some(OpField::Datum(number)) => {
            drafts_datum(draft) == Drafted::Datum && datum_label(*number).as_str() == input.code.as_str()
        }
        Some(OpField::CompPattern(number)) => comp_pattern_code(*number) == input.code.as_str(),
        // the check of a dimension names its number by one code, whichever field of the tool it was typed into
        Some(OpField::Dimension(_)) => input.code.as_str() == DIMENSION_CODE,
        // one number for both legs of a bevel is refused as either of them
        Some(OpField::SketchSize(SketchSize::ChamferEqualLegs)) => {
            [FIRST_LEG_CODE, SECOND_LEG_CODE].contains(&input.code.as_str())
        }
        Some(_) | None => false,
    };
    if let Some(field) = shown_first(spec, state, |f| f.key.answers(input) || labelled(f)) {
        return InputRef::Field(field.key.clone());
    }
    if let Some(slot) = spec.slots.iter().find(|s| s.key.answers(input)) {
        return InputRef::Slot(slot.key.clone());
    }
    spec.modes.iter().find(|m| m.key.answers(input)).map_or(InputRef::Whole, |m| InputRef::Mode(m.key.clone()))
}

/// THE FIELD A REFUSAL LANDS AT, A SHOWN ONE FIRST: two fields of one tool may store one value of the record, one shown
/// in each mode (the second leg of a chamfer and its angle), and a refusal of the value lands at the field the person
/// typed it into, the one shown. A field no shown one answers for is found among the hidden.
fn shown_first<'a>(spec: &'a ToolSpec, state: &ToolState, fits: impl Fn(&FieldSpec) -> bool) -> Option<&'a FieldSpec> {
    let shown = spec.fields.iter().filter(|f| f.shown.holds(state)).find(|f| fits(f));
    shown.or_else(|| spec.fields.iter().find(|f| fits(f)))
}
