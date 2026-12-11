//! THE EDGES OF A BLEND OF TWO LEGS TURNED ONE BY ONE - a chamfer of two distances or of a distance and an angle, a
//! fillet of two legs: the slot of the edges whose first leg lies on the other face of their pair, and the arrow of the
//! first leg of each edge clicked to flip it - shown whether the kernel built the blend or refused it. The one job
//! owned here: which edges of a blend are turned.

use qymcad_doc::TopoKind;
use qymcad_phrase::key;
use qymcad_pick::WantKind;
use qymcad_tool::{Condition, HitAnswer, Need, Shown, SlotKey, SlotValue, ToolState};

use super::kit::{self, MANY, SlotDraft};
use crate::PartFault;

/// THE EDGES TURNED ONE BY ONE: the slot of the edges whose first leg lies on the other face of their pair - the arrow
/// of an edge clicked turns it, clicked again lets it go, as a person flips the bevel of one edge.
pub(in crate::dress) struct Turning {
    pub(in crate::dress) slot: SlotKey,
    /// The arrow of the first leg of each edge, clicked to flip that edge.
    arrow: qymcad_tool::HandleKey,
}

impl Turning {
    pub(in crate::dress) fn new() -> Result<Turning, PartFault> {
        Ok(Turning { slot: SlotKey::new("turned-edges")?, arrow: qymcad_tool::HandleKey::new("first-leg")? })
    }

    /// The key of the arrow of the first leg of each edge.
    pub(in crate::dress) fn arrow(&self) -> qymcad_tool::HandleKey {
        self.arrow.clone()
    }

    /// The arrow of the first leg of each edge of the preview, clicked to flip that edge.
    pub(in crate::dress) fn handle(&self) -> qymcad_tool::HandleSpec {
        qymcad_tool::HandleSpec::of_command(&self.arrow, qymcad_tool::HandleKind::Arrow, qymcad_tool::Drives::FlipsLeg)
    }

    /// The arrow of the first leg of `edge` clicked: the edge turned, or let go where it was turned; the body is the
    /// one the edges picked lie on. `None` for any other handle or a body not known.
    pub(in crate::dress) fn clicked(
        &self,
        state: &ToolState,
        edges: &SlotKey,
        click: &qymcad_tool::HandleClick,
    ) -> Option<ToolState> {
        let qymcad_tool::HandleItem::Edge { edge } = click.item else { return None };
        if click.handle != self.arrow {
            return None;
        }
        // the body the build reads the edges on, whole where the edges are taken by rule
        let body = state.values(edges).iter().find_map(SlotValue::body)?;
        let value = crate::common::element_value(body, TopoKind::Edge, edge);
        let mut next = state.clone();
        next.toggle(&self.slot, value);
        Some(next)
    }

    /// The edges turned, as the record keeps them: each edge of `source` the slot holds.
    pub(in crate::dress) fn recorded(
        &self,
        inputs: qymcad_tool::usual::Inputs<'_>,
        source: qymcad_doc::BodyRef,
        read: &qymcad_tool::ToolRead<'_>,
    ) -> Vec<qymcad_doc::TopoRef> {
        kit::picks_of(inputs.items(&self.slot), TopoKind::Edge, source, read)
            .into_iter()
            .map(qymcad_doc::TopoRef::one)
            .collect()
    }

    /// The edges turned of a record put back into the slot on a reopen.
    pub(in crate::dress) fn read_back(
        &self,
        state: &mut ToolState,
        source: qymcad_doc::BodyRef,
        turned: &[qymcad_doc::TopoRef],
    ) {
        for edge in turned {
            crate::common::put_ref(state, &self.slot, source, edge, TopoKind::Edge);
        }
    }

    /// The slot of the edges turned, offered while the blend has two legs only; a click in the view never fills it -
    /// the arrow of an edge does.
    pub(in crate::dress) fn slot(&self, two_legs: &Shown) -> qymcad_tool::SlotSpec {
        let mut slot = kit::slot(SlotDraft {
            key: self.slot.clone(),
            ask: key!("hint-chamfer-turn"),
            readout: key!("opt-selected-n"),
            kinds: vec![WantKind::SharpEdge],
            takes: MANY,
            need: Need::Optional,
            shown: two_legs.clone(),
        });
        slot.picks = Shown::When(Condition::Any(Vec::new()));
        slot
    }

    /// The click `answer` that lets a picked edge go: its flip goes with it, so no edge the chamfer no longer cuts
    /// stays flipped in the record; any other click as it is.
    pub(in crate::dress) fn let_go(&self, state: &ToolState, answer: HitAnswer) -> HitAnswer {
        let HitAnswer::Toggle(put) = &answer else { return answer };
        if !state.values(&put.slot).contains(&put.value) || !state.values(&self.slot).contains(&put.value) {
            return answer;
        }
        let mut next = state.clone();
        next.toggle(&put.slot, put.value);
        next.toggle(&self.slot, put.value);
        HitAnswer::Replace(Box::new(next))
    }
}
