//! WHAT A BLEND TAKES BEYOND ITS PICKS: the edges of the tangent chain of the edges a fillet or a chamfer holds, asked
//! of the kernel and lit before Enter apart from the picks. The one job owned here: the list a blend tool's derive lays
//! in `Derived::taken`.

use qymcad_doc::{Cardinality, TopoKind, TopoQuery, TopoRef};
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
    let Some(source) = held.iter().find_map(crate::common::element_body) else { return Vec::new() };
    let picked: Vec<qymcad_doc::NameId> =
        kit::picks_of(held, TopoKind::Edge, source, read).into_iter().map(|pick| pick.name).collect();
    let faces = kit::picks_of(held, TopoKind::Face, source, read);
    let mut asked = picked.clone();
    if !faces.is_empty() {
        let of_faces = TopoRef {
            query: TopoQuery::Adjacent { faces: Box::new(TopoQuery::Picks(faces)) },
            expect: Cardinality::AtLeastOne,
        };
        for name in read.facts.names_now(source, &of_faces).unwrap_or_default() {
            if !asked.contains(&name) {
                asked.push(name);
            }
        }
    }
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
