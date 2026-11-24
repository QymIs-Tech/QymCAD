//! WHAT A BLEND TAKES BEYOND ITS PICKS: the edges of the tangent chain of the edges a fillet or a chamfer holds, asked
//! of the kernel and lit before Enter apart from the picks. The one job owned here: the list a blend tool's derive lays
//! in `Derived::taken`.

use qymcad_doc::TopoKind;
use qymcad_tool::{SlotKey, SwitchKey, ToolRead, ToolState};

use super::kit;

/// THE EDGES THE BLEND OF THE EDGES HELD TAKES BEYOND THEM, as the kernel lays their chain (the switch along tangent
/// edges ticked or not), lit before Enter apart from the picks: the edges of the faces picked and the edges picked,
/// asked of the body they stand on. Nothing while the kernel is held by a job; the next derive asks again.
pub(super) fn chain_taken(
    state: &ToolState,
    slot: &SlotKey,
    tangent: &SwitchKey,
    read: &ToolRead<'_>,
) -> Vec<qymcad_select::Picked> {
    let held = state.values(slot);
    // a seam the menu of a pick gave: the edges its description names now beyond those the slot holds
    if let Some(query) = state.slots.get(slot).and_then(qymcad_tool::SlotFill::query) {
        let Some(source) = held.iter().find_map(crate::common::body_of) else { return Vec::new() };
        return named_now(source, query.clone(), read)
            .into_iter()
            .filter(|edge| !held.contains(&qymcad_tool::SlotValue::Item(*edge)))
            .collect();
    }
    let Some(source) = held.iter().find_map(crate::common::element_body) else { return Vec::new() };
    let picked: Vec<qymcad_doc::NameId> =
        kit::picks_of(held, TopoKind::Edge, source, read).into_iter().map(|pick| pick.name).collect();
    let asked: Vec<qymcad_doc::NameId> = kit::edges_now(held, source, read).into_iter().map(|pick| pick.name).collect();
    if asked.is_empty() {
        return Vec::new();
    }
    let ask =
        qymcad_ops::BlendChainAsk { body: source, edges: &asked, reach: super::edges::reach_of(state.lit(tangent)) };
    let qymcad_ops::ChainFacts::Takes(taken) = read.facts.blend_chain(ask) else { return Vec::new() };
    taken
        .into_iter()
        .filter(|name| !picked.contains(name))
        .map(|name| qymcad_select::Picked {
            item: qymcad_doc::ItemRef::Body(source),
            sub: Some(qymcad_select::SubRef::edge(source, name)),
        })
        .collect()
}

/// THE EDGES `query` NAMES ON `source` as the body stands now, lit as picks of it: the set a rule over the body or a
/// description of the menu of a pick takes. None where the body is not built.
pub(super) fn named_now(
    source: qymcad_doc::BodyRef,
    query: qymcad_doc::TopoQuery,
    read: &ToolRead<'_>,
) -> Vec<qymcad_select::Picked> {
    let set = qymcad_doc::TopoRef { query, expect: qymcad_doc::Cardinality::AtLeastOne };
    read.facts
        .names_now(source, &set)
        .unwrap_or_default()
        .into_iter()
        .map(|name| qymcad_select::Picked {
            item: qymcad_doc::ItemRef::Body(source),
            sub: Some(qymcad_select::SubRef::edge(source, name)),
        })
        .collect()
}
