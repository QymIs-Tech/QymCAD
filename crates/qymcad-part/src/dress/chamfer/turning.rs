//! THE EDGES OF A CHAMFER TURNED ONE BY ONE: the slot of the edges whose first leg lies on the other face of their
//! pair, the button that sends the clicks to it, and the arrow of the first leg of each edge clicked to flip it. The
//! one job owned here: which edges of a chamfer are turned.

use qymcad_doc::TopoKind;
use qymcad_phrase::key;
use qymcad_pick::WantKind;
use qymcad_tool::{Condition, HitAnswer, Need, PressKey, Shown, SlotKey, ToolState};

use super::super::kit::{self, MANY, SlotDraft};
use crate::PartFault;
use crate::common::element_of;

/// THE EDGES TURNED ONE BY ONE: the slot of the edges whose first leg lies on the other face of their pair, and the
/// button that sends the clicks to it - each edge clicked while it stands pressed is turned, clicked again let go, as a
/// person flips the bevel of one edge; pressed again the clicks pick edges again.
pub(super) struct Turning {
    pub(super) slot: SlotKey,
    pub(super) press: PressKey,
    /// The arrow of the first leg of each edge, clicked to flip that edge.
    arrow: qymcad_tool::HandleKey,
}

impl Turning {
    pub(super) fn new() -> Result<Turning, PartFault> {
        Ok(Turning {
            slot: SlotKey::new("turned-edges")?,
            press: PressKey::new("turn-edge")?,
            arrow: qymcad_tool::HandleKey::new("first-leg")?,
        })
    }

    /// The arrow of the first leg of each edge of the preview, clicked to flip that edge.
    pub(super) fn handle(&self) -> qymcad_tool::HandleSpec {
        qymcad_tool::HandleSpec::of_command(&self.arrow, qymcad_tool::HandleKind::Arrow, qymcad_tool::Drives::FlipsLeg)
    }

    /// The arrow of the first leg of `edge` clicked: the edge turned, or let go where it was turned; the body is the
    /// one the edges picked lie on. `None` for any other handle or a body not known.
    pub(super) fn clicked(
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
        let body = state.values(edges).iter().find_map(crate::common::body_of)?;
        let value =
            qymcad_tool::SlotValue::Item(qymcad_select::Picked::element(qymcad_select::SubRef::edge(body, edge)));
        let mut next = state.clone();
        next.toggle(&self.slot, value);
        Some(next)
    }

    /// The slot of the edges turned, offered off the symmetric chamfer only; a click fills it only while the button
    /// stands pressed.
    pub(super) fn slot(&self, asymmetric: &Shown) -> qymcad_tool::SlotSpec {
        let mut slot = kit::slot(SlotDraft {
            key: self.slot.clone(),
            ask: key!("hint-chamfer-turn"),
            readout: key!("opt-selected-n"),
            kinds: vec![WantKind::SharpEdge],
            takes: MANY,
            need: Need::Optional,
            shown: asymmetric.clone(),
        });
        slot.picks = Shown::When(Condition::Any(Vec::new()));
        slot
    }

    /// The button "Flip an edge", offered off the symmetric chamfer only.
    pub(super) fn press(&self, asymmetric: &Shown) -> qymcad_tool::PressSpec {
        let mut pressing = kit::press(&self.press, key!("cmd-turn-edge"));
        pressing.shown = asymmetric.clone();
        pressing
    }

    /// The click `answer` on an edge, while the button stands pressed, turning it or letting it go; any other click as
    /// it is.
    pub(super) fn hit(&self, state: &ToolState, answer: HitAnswer) -> HitAnswer {
        let (HitAnswer::Fill(put) | HitAnswer::Toggle(put)) = &answer else { return answer };
        if !element_of(&put.value).is_some_and(|e| e.sub.kind() == TopoKind::Edge) {
            return answer;
        }
        let value = put.value;
        let mut next = state.clone();
        next.toggle(&self.slot, value);
        HitAnswer::Replace(Box::new(next))
    }

    /// The click `answer` that lets a picked edge go: its flip goes with it, so no edge the chamfer no longer cuts
    /// stays flipped in the record; any other click as it is.
    pub(super) fn let_go(&self, state: &ToolState, answer: HitAnswer) -> HitAnswer {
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
