//! WHAT A COPY OF A BODY COPIES: the body, or the features picked as rows of the tree (a hole, a cut, a boss) whose
//! changes are repeated or reflected on it in place of the whole body. The one job owned here: the slot of the
//! features of a pattern or a mirror, what its slots say it copies, a row clicked into it, the rows put back on a
//! reopen.

use qymcad_doc::{AnyId, BodyRef, Id, ItemRef, Node};
use qymcad_tool::{HitAnswer, Need, RowKind, SlotFill, SlotKey, SlotSpec, SlotValue, Takes, ToolRead, ToolState};

use super::body_of;
use crate::common::{SlotWords, part_worked, slot};

/// THE SLOT OF THE FEATURES A PATTERN REPEATS OR A MIRROR REFLECTS: rows of the tree, as many as the person picks,
/// none needed - a pattern or a mirror with none copies its body whole. A row selected before the tool is taken lands in it.
pub(super) fn features_slot(key: SlotKey) -> SlotSpec {
    SlotSpec {
        rows: vec![RowKind::Node],
        takes: Takes::Many { max: None },
        need: Need::Optional,
        ..slot(
            key,
            SlotWords {
                ask: qymcad_phrase::key!("part-pick-features"),
                readout: qymcad_phrase::key!("opt-selected-n"),
            },
            Vec::new(),
        )
    }
}

/// What a pattern copies: the body, and the features it repeats on it in place of the body whole.
pub(super) struct Copied {
    /// The body copied, or the body the copies of the features are laid on.
    pub(super) source: BodyRef,
    /// The features repeated; empty copies the body whole.
    pub(super) features: Vec<Id<Node>>,
}

/// What the slots of `state` say a pattern copies; `None` while no body is held.
pub(super) fn copied(state: &ToolState, slots: CopiedSlots<'_>) -> Option<Copied> {
    let source = state.values(slots.body).first().and_then(body_of)?;
    Some(Copied { source, features: state.values(slots.features).iter().filter_map(feature_of).collect() })
}

/// `state` with the body slot given the body of the part worked in while features are held and no body is: the features
/// made that body, and their copies are laid on it.
pub(super) fn body_of_features(mut state: ToolState, slots: CopiedSlots<'_>, read: &ToolRead<'_>) -> ToolState {
    let CopiedSlots { body, features } = slots;
    let held = state.values(features).iter().any(|value| feature_of(value).is_some());
    if held
        && state.values(body).is_empty()
        && let Some(part_body) = read.facts.part_body(part_worked(read))
    {
        state.slots.insert(body.clone(), SlotFill::of(vec![super::body_value(part_body)]));
    }
    state
}

/// The slots a pattern holds what it copies in.
#[derive(Clone, Copy)]
pub(super) struct CopiedSlots<'a> {
    /// The body.
    pub(super) body: &'a SlotKey,
    /// The features.
    pub(super) features: &'a SlotKey,
}

/// The answer to a row of a feature clicked for a pattern: put in, or let go when clicked again, and the body of the
/// part given to the body slot while none is held - the host's own toggle done here, as the body is settled with it.
/// `None` for any other answer.
pub(super) fn feature_hit(
    answer: &HitAnswer,
    state: &ToolState,
    slots: CopiedSlots<'_>,
    read: &ToolRead<'_>,
) -> Option<HitAnswer> {
    let (HitAnswer::Fill(put) | HitAnswer::Toggle(put)) = answer else { return None };
    if put.slot != *slots.features {
        return None;
    }
    let mut next = state.clone();
    next.toggle(slots.features, put.value);
    Some(HitAnswer::Replace(Box::new(body_of_features(next, slots, read))))
}

/// The node a row of the tree names.
fn feature_of(value: &SlotValue) -> Option<Id<Node>> {
    let SlotValue::Item(qymcad_select::Picked { item: ItemRef::Record(AnyId::Node(node)), sub: None }) = value else {
        return None;
    };
    Some(*node)
}

/// The rows of `features` put back into a slot of a reopened pattern.
pub(super) fn feature_rows(features: &[Id<Node>]) -> Vec<SlotValue> {
    features
        .iter()
        .map(|node| SlotValue::Item(qymcad_select::Picked::whole(ItemRef::Record(AnyId::Node(*node)))))
        .collect()
}
