//! THE NUMBERS THE FIELDS OF THE TOOL IN HAND SHOW, in the decimals the settings show their quantity in: a number a
//! tool put in a field (measured, read off the geometry, worked out, reopened, dragged) reads as a number typed is
//! shown, while the number the field holds stays whole, so nothing is rounded twice and a field taken back as it reads
//! changes nothing. The one place every number a tool writes passes before a field is drawn. A field the person typed
//! keeps the text typed. A number dragged by a handle is rounded as a number besides (`Shown` of the drag): what a
//! drag lays is what the person sees, its rounding kept for the next frame.

use std::num::FpCategory;

use qymcad_doc::ValueInput;
use qymcad_value::{Formula, NumberStyle, Quantity, shown_per_stored, shown_value};

use super::step::value_spec_of;
use super::{HeldTool, HostView};
use crate::{FieldEntry, FieldInput, FieldKey, FieldOrigin};

/// Every number a tool put in a field of `held`, its own and the ones given per item, written in the decimals of the
/// settings.
pub(super) fn numbers_as_shown(held: &mut HeldTool, view: &HostView<'_>) {
    let numbers = view.read().settings.numbers;
    let quantity = |held: &HeldTool, field: &FieldKey| value_spec_of(held, field, view).map(|spec| spec.quantity);
    let fields: Vec<FieldKey> = held.state.fields.keys().cloned().collect();
    for field in fields {
        let Some(quantity) = quantity(held, &field) else { continue };
        if let Some(entry) = held.state.fields.get_mut(&field) {
            as_shown(entry, numbers, quantity);
        }
    }
    let items: Vec<crate::ItemField> = held.state.per_item.keys().cloned().collect();
    for item in items {
        let Some(quantity) = quantity(held, &item.field) else { continue };
        if let Some(entry) = held.state.per_item.get_mut(&item) {
            as_shown(entry, numbers, quantity);
        }
    }
}

/// The text of `entry` a number of `quantity` in the decimals of `numbers`, in the unit the field is shown in; a field
/// typed or kept from the last use (the person's own), or holding a formula or nothing, as it is. A number the
/// decimals would show as 0 (a tolerance smaller than their step) keeps its own digits: a field reading 0 while it
/// holds more would lie.
fn as_shown(entry: &mut FieldEntry, numbers: NumberStyle, quantity: Quantity) {
    if matches!(entry.origin, FieldOrigin::Typed | FieldOrigin::Kept) {
        return;
    }
    let FieldInput::Parsed(ValueInput::Literal(number)) = &entry.input else { return };
    let rounded = shown_value(&numbers, quantity, *number);
    let zero = |value: f64| value.classify() == FpCategory::Zero;
    let shown = if zero(rounded) && !zero(*number) { *number } else { rounded };
    if let Some(formula) = Formula::literal(shown * shown_per_stored(quantity)) {
        formula.text().clone_into(&mut entry.text);
    }
}
