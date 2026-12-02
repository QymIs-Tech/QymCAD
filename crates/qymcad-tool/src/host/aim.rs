//! What the pick of the tool in hand aims at: the slot it fills next and the wish the picker filters by.

use qymcad_pick::Wants;

use super::{Aiming, Stage, ToolHost};
use crate::Wanted;

impl ToolHost {
    /// What the pick aims at: the waiting slot, else the first shown slot with room. `None` with nothing in hand or
    /// nothing to pick.
    #[must_use]
    pub fn aim(&self) -> Option<Aiming<'_>> {
        let held = self.held.as_ref()?;
        let spec = held.tool.spec();
        let waiting = match &held.stage {
            Stage::Waiting { wanted: Wanted::Slot(slot) } => spec.slot(slot),
            Stage::Waiting { wanted: Wanted::Field(_) }
            | Stage::Checking { .. }
            | Stage::Ready { .. }
            | Stage::Refused { .. }
            | Stage::Applying { .. } => None,
        };
        let open = || {
            spec.slots.iter().find(|slot| {
                slot.takes_clicks(&held.state) && crate::usual::has_room(slot, held.state.values(&slot.key).len())
            })
        };
        // A drawing tool with the box of a shape open takes a click on the sheet as the first click of the next
        // shape (the chain of lines goes on from its end): it aims at its first slot while its slots are hidden.
        let next_shape = || match spec.flow {
            crate::Flow::Drawing(_) => spec.slots.first(),
            crate::Flow::Command | crate::Flow::Action | crate::Flow::Drag => None,
        };
        waiting.or_else(open).or_else(next_shape).map(|slot| Aiming {
            slot: &slot.key,
            wants: &slot.wants,
            rows: &slot.rows,
        })
    }

    /// The wish the picker filters by: the kinds of the slot [`ToolHost::aim`] aims at, with the kinds of every other
    /// shown slot, so one click reaches whichever of them takes what is under it - the dimension tool, its
    /// line taken, takes a parallel line into its second slot and a click on the empty sheet into its place. With every
    /// shown slot full the wish is theirs all the same, the first one's scope leading: a click there is the tool's,
    /// a new pick replacing what a slot holds. Reported behaviour: the dimension tool given two points, the place of
    /// its label following the pointer, refused the click that put the label - the slots full, the picker asked with
    /// the wish of no tool, which takes no empty place of the sheet.
    #[must_use]
    pub fn wants(&self) -> Option<Wants> {
        let held = self.held.as_ref()?;
        // the gizmo a click took stands on the selection: the picker finds what a click with nothing in hand finds, a
        // face a face, so the next click selects it as it would
        if held.origin.taken_by_click() {
            return None;
        }
        let shown: Vec<&crate::SlotSpec> =
            held.tool.spec().slots.iter().filter(|slot| slot.takes_clicks(&held.state)).collect();
        let mut wants = match self.aim() {
            Some(aim) => aim.wants.clone(),
            None => shown.first()?.wants.clone(),
        };
        // a slot of one value already filled is shown still: a new pick replaces what it holds
        for slot in shown {
            for kind in &slot.wants.kinds {
                if !wants.kinds.contains(kind) {
                    wants.kinds.push(*kind);
                }
            }
        }
        Some(wants)
    }
}
