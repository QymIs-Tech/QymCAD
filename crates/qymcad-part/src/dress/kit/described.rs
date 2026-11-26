//! The descriptions a reopened node recorded, laid back on its body as it stands: a description of the whole slot as
//! the edges it names now (one face of each feature for a rule kept to features), and each set described as the edges
//! its description names, in that set. The one job owned here: a description read back names what it names now.

use qymcad_doc::{BodyRef, Cardinality, TopoQuery, TopoRef};
use qymcad_select::SubRef;
use qymcad_tool::{SlotFill, SlotKey, SlotValue, ToolRead, ToolState};

use super::{as_edges, body_of, element_body};

/// A DESCRIPTION REOPENED ON ITS BODY STANDS FOR WHAT IT NAMES: each slot that holds a description and its body alone
/// holds, of a rule kept to features, one face of each feature as it stands now and no description - the rule keeps to
/// them as on a click, so a change of the rule or a switch takes; of any other description, the edges it names now
/// beside it, as the menu of a pick put them - so an edge clicked after lets the description go and keeps the seam's
/// edges by their names, as on the first take.
pub(super) fn described_named(state: &mut ToolState, read: &ToolRead<'_>) {
    sets_named(state, read);
    for fill in state.slots.values_mut() {
        let Some(query) = fill.query().cloned() else { continue };
        let Some(body) = fill.values().iter().find_map(body_of) else { continue };
        if let Some(scope) = super::super::rule::features_scope(&query) {
            let faces: Vec<SlotValue> = super::super::rule::feature_nodes(scope)
                .into_iter()
                .filter_map(|node| one_face_of(body, node, read))
                .collect();
            if !faces.is_empty() {
                *fill = SlotFill::of(faces);
            }
            continue;
        }
        let edges: Vec<SlotValue> =
            super::super::taken::named_now(body, query.clone(), read).into_iter().map(SlotValue::Item).collect();
        if !edges.is_empty() {
            *fill = SlotFill::described(edges, query);
        }
    }
}

/// A SET DESCRIBED REOPENED STANDS FOR WHAT ITS DESCRIPTION NAMES: the edges it names now put into the slot, each in
/// that set, the description kept beside them, so the operation records the set by it again and the set follows the
/// part.
fn sets_named(state: &mut ToolState, read: &ToolRead<'_>) {
    let slots: Vec<SlotKey> = state
        .slots
        .keys()
        .filter(|slot| state.slots.get(*slot).is_some_and(|fill| !fill.sets_described().is_empty()))
        .cloned()
        .collect();
    for slot in slots {
        let Some(fill) = state.slots.get(&slot) else { continue };
        let Some(body) = fill.values().iter().find_map(body_of) else { continue };
        let described = fill.sets_described().to_vec();
        // the body held until the edges are named goes: the slot holds edges
        let mut values: Vec<SlotValue> =
            fill.values().iter().filter(|value| element_body(value).is_some()).copied().collect();
        let mut placed: Vec<super::super::per_item::InSet<SlotValue>> = Vec::new();
        for one in &described {
            for edge in super::super::taken::named_now(body, as_edges(&one.query), read) {
                let value = SlotValue::Item(edge);
                if !values.contains(&value) {
                    values.push(value);
                }
                placed.push(super::super::per_item::InSet { set: one.set, record: value });
            }
        }
        let mut refilled = SlotFill::of(values);
        for one in described {
            refilled.describe_set(one.set, one.query);
        }
        let _was = state.slots.insert(slot.clone(), refilled);
        let sets = state.sets.entry(slot).or_default();
        for one in placed {
            sets.put(one.record, one.set);
        }
    }
}

/// One face of `body` the node `node` made, as it stands now, as a pick of it.
fn one_face_of(body: BodyRef, node: qymcad_doc::Id<qymcad_doc::Node>, read: &ToolRead<'_>) -> Option<SlotValue> {
    let every = TopoRef {
        query: TopoQuery::OfNode { node, roles: qymcad_doc::RoleFilter::Every },
        expect: Cardinality::AtLeastOne,
    };
    let face = read.facts.names_now(body, &every)?.into_iter().next()?;
    Some(SlotValue::Item(qymcad_select::Picked::element(SubRef::face(body, face))))
}
