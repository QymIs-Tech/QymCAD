//! THE NUMBERS OF EACH VALUE OF A SLOT OF A BLEND: a field that gives every value of a slot its own number - the radius
//! of each vertex or edge of a fillet, the leg of each edge of a chamfer - the numbers read back for the node, and
//! given back to the field on a reopen. Edges given one number are one set of the node (`sets_of_equal`), as the
//! sets of edges sharing one size of a pro-CAD's blend; the first set's number is the field's, every other set's is
//! given to each value of the slot it names.

use qymcad_doc::{FeatureCode, FeatureField, NameId, Picked, TopoKind, TopoQuery, TopoRef};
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
    /// Whether each value takes its own number, or each set of values.
    pub(super) grouping: qymcad_tool::Grouping,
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
        grouping: draft.grouping,
        slot: draft.slot,
        value: OpField::Feature { kind: draft.kind, field: draft.first },
    });
    field
}

/// A record of a blend and the set of the box its value stands in: what the records are ordered by, so the first
/// record is the first set - the field's.
pub(super) struct InSet<T> {
    /// The set of the box.
    pub(super) set: u32,
    /// The record.
    pub(super) record: T,
}

/// Where the numbers of the values of a slot are read: the slot, its per-item field and the kind of element taken.
pub(super) struct ItemRead<'a> {
    pub(super) slot: &'a SlotKey,
    pub(super) field: &'a FieldKey,
    pub(super) kind: TopoKind,
    /// Whether the field holds a number per value or per set of values.
    pub(super) by: qymcad_tool::Grouping,
}

/// A value of a slot taken as an element, the number it holds, and the number its field keeps it under - its place,
/// or the number of its set ([`ToolState::item_number`]).
pub(super) struct ItemValue {
    pub(super) pick: Picked,
    pub(super) value: qymcad_doc::Value,
    pub(super) number: u32,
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
        // a field given per set holds the number of the value's set
        let numbered = inputs.state().item_number(at.slot, at.by, item);
        let value = inputs.item_value(at.field, numbered).ok_or_else(|| Wanted::Field(at.field.clone()))?;
        out.push(ItemValue { pick, value, number: numbered });
    }
    Ok(out)
}

/// The numbers of the values of a slot given back to its per-item field `field` on a reopen: the first is the field's
/// own, read with its name; every other value is given its own, so a value typed apart stays apart, written in the
/// quantity `shown` the field is shown in (a share in per cent).
pub(super) fn put_item_values<'v>(
    state: &mut ToolState,
    field: &FieldKey,
    values: impl Iterator<Item = &'v qymcad_doc::Value>,
    shown: Option<qymcad_value::Quantity>,
) {
    for (item, value) in (0u32..).zip(values) {
        if item > 0 {
            let entry = FieldEntry::of_input_shown(value.input(), FieldOrigin::Reopened, shown);
            state.per_item.insert(ItemField { field: field.clone(), item }, entry);
        }
    }
}

/// The picks a set of edges names one by one: an edge picked, edges picked, or a union of them; none for a set
/// described otherwise (the edges of a face).
fn picks_named(edges: &TopoRef) -> Option<Vec<Picked>> {
    edges.query.is_pick_list().then(|| edges.query.picked())
}

/// The face a set of a face's edges is laid from: the edges of a face picked, those picked apart taken away.
fn face_of_set(edges: &TopoRef) -> Option<NameId> {
    let TopoQuery::Minus { from, .. } = &edges.query else { return None };
    let TopoQuery::Adjacent { faces } = &**from else { return None };
    let TopoQuery::Pick(face) = &**faces else { return None };
    Some(face.name)
}

/// Whether the set `edges` names the element `name`: among its picks, or the face it is laid from.
fn set_names(edges: &TopoRef, name: NameId) -> bool {
    picks_named(edges).is_some_and(|picks| picks.iter().any(|one| one.name == name)) || face_of_set(edges) == Some(name)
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
/// edges gives its one number to each of them. A value of the first set is given none of its own: it follows the field,
/// which the reopen fills with the first set's number, read with its name, so typing at the field changes the whole
/// first set. Each number is written in the quantity `shown` the field is shown in (a share in per cent).
pub(super) fn put_set_values(
    state: &mut ToolState,
    field: &FieldKey,
    slot: &SlotKey,
    sets: &[SetNumber<'_>],
    shown: Option<qymcad_value::Quantity>,
) {
    let values = state.values(slot).to_vec();
    for (item, value) in (0u32..).zip(values) {
        let Some(element) = crate::common::element_of(&value) else { continue };
        let name = element.sub.name();
        // the sets are apart by name: a value of the first set is found in no other
        let Some(set) = sets.iter().skip(1).find(|set| set_names(set.edges, name)) else { continue };
        let entry = FieldEntry::of_input_shown(set.value.input(), FieldOrigin::Reopened, shown);
        state.per_item.insert(ItemField { field: field.clone(), item }, entry);
    }
}

/// THE GROUPS OF `items` BY EQUALITY: each item the number of the first item equal to it among the groups met so far,
/// numbered in the order the groups first come - the sets of the box a blend's records of one size make.
pub(super) fn groups_of<T: PartialEq>(items: &[T]) -> Vec<u32> {
    let mut firsts: Vec<&T> = Vec::new();
    let mut out = Vec::with_capacity(items.len());
    for item in items {
        let at = firsts.iter().position(|first| **first == *item).unwrap_or_else(|| {
            firsts.push(item);
            firsts.len() - 1
        });
        out.push(qymcad_value::count32(at));
    }
    out
}

/// THE SETS OF A BLEND GIVEN BACK AS THE SETS OF `slot` ([`qymcad_tool::SlotSets`]) on a reopen: each value of the slot
/// into the box set (`groups`, one per record) of the record of `records` naming its pick, a value no record names into
/// the first. The box sets that hold a value.
pub(super) fn lay_sets(state: &mut ToolState, slot: &SlotKey, records: &[&TopoRef], groups: &[u32]) -> Vec<u32> {
    let mut held = qymcad_tool::SlotSets::default();
    let mut holding: Vec<u32> = Vec::new();
    for value in state.values(slot).to_vec() {
        let Some(element) = crate::common::element_of(&value) else { continue };
        let name = element.sub.name();
        let at = records.iter().position(|edges| set_names(edges, name));
        let set = at.and_then(|at| groups.get(at)).copied().unwrap_or(0);
        held.put(value, set);
        if !holding.contains(&set) {
            holding.push(set);
        }
    }
    state.sets.insert(slot.clone(), held);
    holding
}

/// THE RECORDS OF A SET THE MENU OF A PICK FILLED GIVE WAY TO ITS DESCRIPTION: the one record naming only edges of a
/// set described (by the names of its values in `slot`) comes back naming the set by its description, so the set
/// follows the part; a set its edges give records of their own sizes (the legs of a bevel per edge) keeps them, which
/// a description cannot carry; the others stay as they are. Done before the records of one size join,
/// so a set picked and a set described of one size stay two.
pub(super) fn by_description<T>(
    records: Vec<T>,
    inputs: usual::Inputs<'_>,
    slot: &SlotKey,
    edge: impl Fn(&mut T) -> &mut TopoRef,
) -> Vec<T> {
    let state = inputs.state();
    let Some(fill) = state.slots.get(slot) else { return records };
    let Some(sets) = state.sets.get(slot) else { return records };
    let mut out = records;
    for one in fill.sets_described() {
        let names: Vec<NameId> = fill
            .values()
            .iter()
            .filter(|value| sets.set_of(value) == one.set)
            .filter_map(crate::common::element_of)
            .map(|element| element.sub.name())
            .collect();
        let mut kept = Vec::with_capacity(out.len());
        let mut theirs = Vec::new();
        for mut record in out {
            let of_set = picks_named(edge(&mut record))
                .is_some_and(|picks| !picks.is_empty() && picks.iter().all(|pick| names.contains(&pick.name)));
            if of_set {
                theirs.push(record);
            } else {
                kept.push(record);
            }
        }
        // one record of the set names it by its description; records of its edges each with sizes of their own (the
        // legs of a bevel given per edge) stay as they are, which a description cannot carry
        if theirs.len() == 1
            && let Some(mut record) = theirs.pop()
        {
            *edge(&mut record) =
                TopoRef { query: kit::as_edges(&one.query), expect: qymcad_doc::Cardinality::AtLeastOne };
            kept.push(record);
        }
        kept.append(&mut theirs);
        out = kept;
    }
    out
}

/// Whether `record` names a set by its description: neither edges picked nor the edges of a face (a seam the menu of a
/// pick gave).
fn described(record: &TopoRef) -> bool {
    picks_named(record).is_none() && face_of_set(record).is_none()
}

/// The box set of each record read back (`groups`, by its number), a record naming its edges by a description given a
/// set of its own: a set picked and a set described of one size are two sets of the box.
pub(super) fn groups_apart(records: &[&TopoRef], groups: Vec<u32>) -> Vec<u32> {
    let mut next = groups.iter().max().map_or(0, |most| most + 1);
    let mut out = groups;
    for at in 0..records.len() {
        if records.get(at).is_some_and(|record| described(record))
            && let Some(group) = out.get_mut(at)
        {
            *group = next;
            next += 1;
        }
    }
    out
}

/// THE SETS OF A BLEND LAID BACK ON A REOPEN, the described among them: each value into its box set ([`lay_sets`]),
/// each set recorded by a description marked so ([`describe_sets`]); the box sets that hold a value, a described set
/// among them, its edges laid by the reopen.
pub(super) fn lay_sets_described(state: &mut ToolState, slot: &SlotKey, laid: SetsLaid<'_>) -> Vec<u32> {
    let mut holding = lay_sets(state, slot, laid.records, laid.groups);
    describe_sets(state, slot, laid);
    for at in 0..laid.records.len() {
        let Some(record) = laid.records.get(at) else { continue };
        let Some(group) = laid.groups.get(at) else { continue };
        if described(record) && !holding.contains(group) {
            holding.push(*group);
        }
    }
    holding
}

/// THE SETS RECORDED BY A DESCRIPTION put back as described sets of the slot `slot`: a record naming neither edges
/// picked nor the edges of a face (a seam the menu of a pick gave) describes its box set (`groups`, one per record);
/// the reopen puts the edges it names now into that set ([`super::kit`]'s `sets_named`).
pub(super) fn describe_sets(state: &mut ToolState, slot: &SlotKey, laid: SetsLaid<'_>) {
    for at in 0..laid.records.len() {
        let Some(record) = laid.records.get(at) else { continue };
        let Some(group) = laid.groups.get(at) else { continue };
        if !described(record) {
            continue;
        }
        // a slot every set of which is described holds the body until the reopen names their edges
        let fill = state
            .slots
            .entry(slot.clone())
            .or_insert_with(|| qymcad_tool::SlotFill::of(vec![crate::common::body_value(laid.source)]));
        fill.describe_set(*group, record.query.clone());
    }
}

/// The records of the sets of a blend read back, the box set of each, and the body they are of.
#[derive(Clone, Copy)]
pub(super) struct SetsLaid<'a> {
    pub(super) records: &'a [&'a TopoRef],
    pub(super) groups: &'a [u32],
    pub(super) source: qymcad_doc::BodyRef,
}

/// The number of each box set (`groups`, one per record; `numbers`, one per record) put back to the field `field` given
/// per set: the first set's is the field's, which the reopen fills by its name; each later set holding a value
/// (`holding`) keeps its own.
pub(super) fn put_set_numbers(
    state: &mut ToolState,
    field: &FieldKey,
    groups: &[u32],
    numbers: &[&qymcad_doc::Value],
    holding: &[u32],
) {
    for (group, number) in groups.iter().zip(numbers) {
        if *group > 0 && holding.contains(group) {
            let entry = FieldEntry::of_input(number.input(), FieldOrigin::Reopened);
            state.per_item.insert(ItemField { field: field.clone(), item: *group }, entry);
        }
    }
}
