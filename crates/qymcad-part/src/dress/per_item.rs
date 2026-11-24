//! THE NUMBERS OF EACH VALUE OF A SLOT OF A BLEND: a field that gives every value of a slot its own number - the radius
//! of each vertex or edge of a fillet, the leg of each edge of a chamfer - the numbers read back for the node, and
//! given back to the field on a reopen. Edges given one number are one set of the node (`sets_of_equal`), as the sets of
//! edges sharing one size of a pro-CAD's blend; a set's number is given back to every value of the slot it names.

use qymcad_doc::{FeatureCode, FeatureField, Picked, TopoKind, TopoQuery, TopoRef};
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

/// The picks a set of edges names one by one: an edge picked, or edges picked; none for a set described otherwise
/// (the edges of a face).
fn picks_named(edges: &TopoRef) -> Option<Vec<Picked>> {
    match &edges.query {
        TopoQuery::Pick(pick) => Some(vec![*pick]),
        TopoQuery::Picks(picks) => Some(picks.clone()),
        TopoQuery::OfNode { .. }
        | TopoQuery::FromSource { .. }
        | TopoQuery::Oriented { .. }
        | TopoQuery::Extreme { .. }
        | TopoQuery::Largest
        | TopoQuery::Whole
        | TopoQuery::Leaning { .. }
        | TopoQuery::Adjacent { .. }
        | TopoQuery::TangentChain { .. }
        | TopoQuery::Between { .. }
        | TopoQuery::Union { .. }
        | TopoQuery::Filter { .. }
        | TopoQuery::Minus { .. } => None,
    }
}

/// THE SETS OF A BLEND OF ONE NUMBER: the sets `sets`, each an edge or the edges of a face with its number, joined
/// where they name edges picked one by one and hold the same number (`same`) - one set of the node, its edges picked,
/// as the sets of edges sharing one size of a pro-CAD's blend; the edges of a face stay a set of their own.
pub(super) fn sets_of_equal<T>(
    sets: Vec<T>,
    same: impl Fn(&T, &T) -> bool,
    edges: impl Fn(&mut T) -> &mut TopoRef,
) -> Vec<T> {
    let mut out: Vec<T> = Vec::with_capacity(sets.len());
    for mut set in sets {
        let Some(picks) = picks_named(edges(&mut set)) else {
            out.push(set);
            continue;
        };
        let mut joined = None;
        for (at, held) in out.iter_mut().enumerate() {
            if same(held, &set) && picks_named(edges(held)).is_some() {
                joined = Some(at);
                break;
            }
        }
        match joined.and_then(|at| out.get_mut(at)) {
            Some(held) => {
                let target = edges(held);
                let mut all = picks_named(target).unwrap_or_default();
                all.extend(picks);
                *target = TopoRef::picks(all);
            }
            None => out.push(set),
        }
    }
    out
}

/// A set of a blend and its number, given back on a reopen: the edges it names and the number.
pub(super) struct SetNumber<'v> {
    /// The edges of the set.
    pub(super) edges: &'v TopoRef,
    /// Its number.
    pub(super) value: &'v qymcad_doc::Value,
}

/// THE NUMBERS OF THE SETS OF A BLEND GIVEN BACK TO THE VALUES OF `slot`: each value takes the number of the set naming
/// its pick - the edge among the set's picks, or the face whose edges the set is - as its own, so a set of several
/// edges gives its one number to each of them.
pub(super) fn put_set_values(state: &mut ToolState, field: &FieldKey, slot: &SlotKey, sets: &[SetNumber<'_>]) {
    let values = state.values(slot).to_vec();
    for (item, value) in (0u32..).zip(values) {
        let Some(element) = crate::common::element_of(&value) else { continue };
        let name = element.sub.name();
        let holds = |set: &&SetNumber<'_>| match &set.edges.query {
            TopoQuery::Pick(one) => one.name == name,
            TopoQuery::Picks(many) => many.iter().any(|one| one.name == name),
            TopoQuery::Minus { from, .. } => {
                matches!(&**from, TopoQuery::Adjacent { faces } if matches!(&**faces, TopoQuery::Pick(face) if face.name == name))
            }
            TopoQuery::OfNode { .. }
            | TopoQuery::FromSource { .. }
            | TopoQuery::Oriented { .. }
            | TopoQuery::Extreme { .. }
            | TopoQuery::Largest
            | TopoQuery::Whole
            | TopoQuery::Leaning { .. }
            | TopoQuery::Adjacent { .. }
            | TopoQuery::TangentChain { .. }
            | TopoQuery::Between { .. }
            | TopoQuery::Union { .. }
            | TopoQuery::Filter { .. } => false,
        };
        if let Some(set) = sets.iter().find(holds) {
            let entry = FieldEntry::of_input(set.value.input(), FieldOrigin::Reopened);
            state.per_item.insert(ItemField { field: field.clone(), item }, entry);
        }
    }
}
