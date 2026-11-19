//! The patterns of a body. The linear one (`linear`): copies along up to three directions, each along an axis of the
//! part or along an edge of the body, with its count and its pitch at the geometry, the second direction switched on
//! in the bar and the third once the second is on. The circular one (`circular`): copies about the part's Z axis, a
//! datum axis, or an axis taken off the body (an edge, a round face, two vertices), a count and the angle they fill.
//! Both unite the copies with the body - or, with features picked as rows of the tree (a hole, a cut, a boss), repeat
//! what those features did to the body in place of the whole body. The one job owned here: what the two pattern tools
//! share - a field of a pattern's node, the slot of the features and what a pattern copies, the outcomes of their
//! contracts.

mod circular;
mod linear;

use qymcad_doc::{AnyId, BodyRef, FeatureCode, FeatureField, Id, ItemRef, Node, Value, ValueInput};
use qymcad_math::{Point3, tol};
use qymcad_phrase::Key;
use qymcad_tool::{
    Condition, FieldAnchor, FieldDefault, FieldKey, FieldSpec, FieldValue, HitAnswer, NameReach, Naming, Need, OpField,
    Outcome, PiecesOutcome, RowKind, Shown, SlotFill, SlotKey, SlotSpec, SlotValue, Takes, ToolRead, ToolState,
};

pub(super) use circular::circular;
pub(super) use linear::linear;

use super::{block, body_of, from_origin};
use crate::common::{SlotWords, builtin, part_worked, slot};

/// `shown` and `more` together.
fn and(shown: &Shown, more: Condition) -> Shown {
    match shown {
        Shown::Always => Shown::When(more),
        Shown::When(condition) => Shown::When(Condition::All(vec![condition.clone(), more])),
    }
}

/// A field of a pattern, a number of its node.
fn pattern_field(key: FieldKey, caption: Key, number: OpNumber) -> FieldSpec {
    FieldSpec {
        key,
        caption: builtin(caption),
        value: FieldValue::Op(OpField::Feature { kind: number.kind, field: number.field }),
        default: FieldDefault::Number(number.default),
        anchor: FieldAnchor::InBox,
        naming: Naming::Nameable(NameReach::Number),
        shown: number.shown,
    }
}

/// A number of a pattern's node, as its field declares it.
struct OpNumber {
    kind: FeatureCode,
    field: FeatureField,
    default: f64,
    shown: Shown,
}

/// Whether a value is a plain zero: a formula is a step someone wrote.
fn is_zero(value: &Value) -> bool {
    matches!(value.input(), ValueInput::Literal(number) if number.abs() <= tol::VALUE)
}

/// Whether a count is a plain one: a direction left unused.
fn is_one(value: &Value) -> bool {
    matches!(value.input(), ValueInput::Literal(number) if (number - 1.0).abs() <= tol::VALUE)
}

/// One body of the contracts, by its volume and its far corner from the origin.
fn row_body(volume: f64, far: Point3) -> Outcome {
    block(volume, from_origin(far))
}

/// Separate pieces of the contracts.
fn pieces(count: u32, volume: f64) -> Outcome {
    Outcome::Pieces(PiecesOutcome { pieces: count, volume })
}

/// THE SLOT OF THE FEATURES A PATTERN REPEATS: rows of the tree, as many as the person picks, none needed - a pattern
/// with none copies its body whole. A row selected before the tool is taken lands in it.
fn features_slot(key: SlotKey) -> SlotSpec {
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
struct Copied {
    /// The body copied, or the body the copies of the features are laid on.
    source: BodyRef,
    /// The features repeated; empty copies the body whole.
    features: Vec<Id<Node>>,
}

/// What the slots of `state` say a pattern copies; `None` while no body is held.
fn copied(state: &ToolState, slots: CopiedSlots<'_>) -> Option<Copied> {
    let source = state.values(slots.body).first().and_then(body_of)?;
    Some(Copied { source, features: state.values(slots.features).iter().filter_map(feature_of).collect() })
}

/// `state` with the body slot given the body of the part worked in while features are held and no body is: the features
/// made that body, and their copies are laid on it.
fn body_of_features(mut state: ToolState, slots: CopiedSlots<'_>, read: &ToolRead<'_>) -> ToolState {
    let CopiedSlots { body, features } = slots;
    let held = state.values(features).iter().any(|value| feature_of(value).is_some());
    if held
        && state.values(body).is_empty()
        && let Some(part_body) = read.facts.part_body(part_worked(read))
    {
        state.slots.insert(body.clone(), SlotFill { values: vec![super::body_value(part_body)] });
    }
    state
}

/// The slots a pattern holds what it copies in.
#[derive(Clone, Copy)]
struct CopiedSlots<'a> {
    /// The body.
    body: &'a SlotKey,
    /// The features.
    features: &'a SlotKey,
}

/// The answer to a row of a feature clicked for a pattern: put in, or let go when clicked again, and the body of the
/// part given to the body slot while none is held - the host's own toggle done here, as the body is settled with it.
/// `None` for any other answer.
fn feature_hit(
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
fn feature_rows(features: &[Id<Node>]) -> Vec<SlotValue> {
    features
        .iter()
        .map(|node| SlotValue::Item(qymcad_select::Picked::whole(ItemRef::Record(AnyId::Node(*node)))))
        .collect()
}
