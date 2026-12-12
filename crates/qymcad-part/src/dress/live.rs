//! The picks of a node reopened that stand now. The one job owned here: a pick read back from a node is kept only
//! where the body it names holds it as last built.

use qymcad_select::Picked;
use qymcad_tool::{SlotValue, ToolRead, ToolState};

/// THE PICKS OF A NODE REOPENED THAT STAND NOW: a face, an edge or a vertex read back from the node is kept only where
/// its body as last built holds an element of that name, as the released reopen kept only the live ids
/// (`live_picks`: a face gone after an edit is not picked again); a body not built yet keeps every pick as stored.
pub(super) fn live_only(state: &mut ToolState, read: &ToolRead<'_>) {
    for fill in state.slots.values_mut() {
        fill.retain(|value| match value {
            SlotValue::Item(Picked { item: _, sub: Some(sub) }) => {
                // an element of what a workbench lays is no element of the Part's: let go
                sub.body().is_some_and(|body| {
                    read.facts.body_facts(body).is_none() || read.facts.seen_place(body, sub.name()).is_some()
                })
            }
            SlotValue::Item(_)
            | SlotValue::Plane(_)
            | SlotValue::Axis(_)
            | SlotValue::Space(_)
            | SlotValue::Sheet(_) => true,
        });
    }
}
