//! THE NUMBERS OF EACH VALUE OF A SLOT OF A BLEND: a field that gives every value of a slot its own number - the radius
//! of each vertex or edge of a fillet, the leg of each edge of a chamfer - the numbers read back for the node, and
//! given back to the field on a reopen.

use qymcad_doc::{FeatureCode, FeatureField, Picked, TopoKind};
use qymcad_tool::{
    Condition, FieldDefault, FieldEntry, FieldKey, FieldOrigin, FieldValue, ItemField, OpField, PerItemField, Shown,
    SlotKey, ToolRead, ToolState, Wanted, usual,
};

use super::kit::{self, FieldDraft};

/// A number given to each value of a slot of a blend: its key, its caption, the kind of node, the field of the node the
/// first value's number is (the k-th value's is the same field with k), the slot, when it is shown and what it opens at.
pub(super) struct PerItemDraft {
    pub(super) key: FieldKey,
    pub(super) caption: qymcad_phrase::Key,
    pub(super) kind: FeatureCode,
    pub(super) first: FeatureField,
    pub(super) slot: SlotKey,
    pub(super) shown: Condition,
    pub(super) default: FieldDefault,
}

/// THE NUMBER OF EACH VALUE OF A SLOT: one number for every value, each value given its own when one is typed at it -
/// the radius of each vertex picked, the radius of each edge picked, the leg of each edge of a chamfer picked.
pub(super) fn per_item_field(draft: PerItemDraft) -> qymcad_tool::FieldSpec {
    let mut field = kit::field(FieldDraft {
        key: draft.key,
        caption: draft.caption,
        kind: draft.kind,
        field: draft.first,
        // the draft's own opening below stands for this one
        default: 0.0,
        at: draft.slot.clone(),
        shown: Shown::When(draft.shown),
    });
    field.default = draft.default;
    field.value = FieldValue::PerItem(PerItemField {
        slot: draft.slot,
        value: OpField::Feature { kind: draft.kind, field: draft.first },
    });
    field
}

/// Where the numbers of the values of a slot are read: the slot, its per-item field and the kind of element taken.
pub(super) struct ItemRead<'a> {
    pub(super) slot: &'a SlotKey,
    pub(super) field: &'a FieldKey,
    pub(super) kind: TopoKind,
}

/// A value of a slot taken as an element and the number it holds.
pub(super) struct ItemValue {
    pub(super) pick: Picked,
    pub(super) value: qymcad_doc::Value,
}

/// The values of the slot of `at` that are elements of its kind on `source`, in the order of the slot, each with the
/// number its per-item field holds for it (its own, or the field's).
pub(super) fn item_values(
    inputs: usual::Inputs<'_>,
    read: &ToolRead<'_>,
    source: qymcad_doc::BodyRef,
    at: &ItemRead<'_>,
) -> Result<Vec<ItemValue>, Wanted> {
    let mut out = Vec::new();
    for (item, value) in (0u32..).zip(inputs.items(at.slot)) {
        let Some(pick) = kit::picks_of(std::slice::from_ref(value), at.kind, source, read).first().copied() else {
            continue;
        };
        let value = inputs.item_value(at.field, item).ok_or_else(|| Wanted::Field(at.field.clone()))?;
        out.push(ItemValue { pick, value });
    }
    Ok(out)
}

/// The numbers of the values of a slot given back to its per-item field `field` on a reopen: the first is the field's
/// own, read with its name; every other value is given its own, so a value typed apart stays apart.
pub(super) fn put_item_values<'v>(
    state: &mut ToolState,
    field: &FieldKey,
    values: impl Iterator<Item = &'v qymcad_doc::Value>,
) {
    for (item, value) in (0u32..).zip(values) {
        if item > 0 {
            let entry = FieldEntry::of_input(value.input(), FieldOrigin::Reopened);
            state.per_item.insert(ItemField { field: field.clone(), item }, entry);
        }
    }
}
