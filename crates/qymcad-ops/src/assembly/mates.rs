//! The mates that are not a pair of connectors (a group held where it stands, a tab midway between two walls, two
//! surfaces touching) and the relations between joint slots (a gear, a rack and pinion, a screw, linked travels).
//!
//! A relation ties two freedoms that exist: each slot it names must move as its kind says
//! ([`qymcad_doc::RelationKind::motions`]), read through the one table of which slots a joint kind moves
//! ([`slot_motion`]). It ties motion, not readings: gears standing anywhere must not jump when the relation is made, so
//! the offset between the two freedoms is captured once, here, from the readings the last solve left. Holding `second =
//! k x first` without it turned a body by an arbitrary angle the moment the relation appeared.

use core::f64::consts::TAU;
use std::collections::BTreeSet;
use std::sync::Arc;

use qymcad_doc::{
    AnyId, ComponentRec, ConnectorAnchor, ConnectorLife, ConnectorRec, DocView, Edit, Evaluation, Id, JointKind,
    MateKind, MateRec, NameKind, RatioMeaning, Refusal, RefusalPlace, RelationJoints, RelationKind, RelationMotion,
    RelationRec, RelationSense, RelationSlot, TangentMate, TangentSurface, Value, ValueInput, ValueKey, ValueRefusal,
    WidthMate,
};
use qymcad_phrase::{Phrase, key};

use super::joints::{anchor, joint, pick_owner, picked};
use super::tree::{component, movable};
use super::{at_record, whole};
use crate::naming::auto_name;
use crate::remove::{deletion, remove_all};
use crate::{
    Applied, ApplyCtx, Cascade, ChangeMate, ChangeRelation, CheckCtx, ConnectorPick, MateSpec, NewRelation, WidthPicks,
    frees_as, relation_spec,
};

/// The mate, or the refusal that it is gone.
pub(super) fn mate(view: DocView<'_>, id: Id<MateRec>) -> Result<&MateRec, Refusal> {
    view.mate(id).ok_or_else(|| Refusal::gone(AnyId::Mate(id)))
}

/// The relation, or the refusal that it is gone.
pub(super) fn relation(view: DocView<'_>, id: Id<RelationRec>) -> Result<&RelationRec, Refusal> {
    view.relation(id).ok_or_else(|| Refusal::gone(AnyId::Relation(id)))
}

/// The members of a group, each once, in the order given.
fn distinct(members: &[Id<ComponentRec>]) -> Vec<Id<ComponentRec>> {
    let mut met = BTreeSet::new();
    members.iter().copied().filter(|m| met.insert(*m)).collect()
}

/// Why a mate may not be added: a group of fewer than two components or with one gone or the root; a width whose
/// walls and tab are not three distinct connectors that exist or may be made; a tangency not between two faces of two
/// components.
pub(super) fn check_mate(view: DocView<'_>, kind: &MateSpec) -> Result<(), Refusal> {
    check_spec(view, kind, None)
}

/// Why a mate may not be changed to hold `change.kind`: it is gone, the new holding is of another kind than the mate,
/// or it is refused as a new mate's would be ([`check_mate`]), the connectors made for the mate itself free to be
/// taken again.
pub(super) fn check_change_mate(view: DocView<'_>, change: &ChangeMate) -> Result<(), Refusal> {
    let held = mate(view, change.mate)?;
    let same = matches!(
        (&held.kind, &change.kind),
        (MateKind::Group { .. }, MateSpec::Group { .. })
            | (MateKind::Width(_), MateSpec::Width(_))
            | (MateKind::Tangent(_), MateSpec::Tangent(_))
    );
    if !same {
        return Err(at_record(Phrase::new(key!("mate-change-other-kind")), AnyId::Mate(change.mate)));
    }
    check_spec(view, &change.kind, Some(AnyId::Mate(change.mate)))
}

/// The fewest parts a group mate holds one to another: one part has nothing to be held to. The one rule of it: the
/// group tool waits for this many and says so, and the operation refuses fewer.
pub const GROUP_FEWEST: usize = 2;

/// THE check of what a mate holds, made or changed; `changed` is the mate a change re-picks its connectors for.
fn check_spec(view: DocView<'_>, kind: &MateSpec, changed: Option<AnyId>) -> Result<(), Refusal> {
    match kind {
        MateSpec::Group { members } => {
            let members = distinct(members);
            if members.len() < GROUP_FEWEST {
                return Err(whole(Phrase::new(key!("j-group-need-two"))));
            }
            for member in &members {
                movable(view, *member)?;
            }
            super::tree::not_inside_one_copy(view, &members)
        }
        MateSpec::Width(picks) => {
            let WidthPicks { first_wall, second_wall, tab } = picks.as_ref();
            let mut owners = Vec::new();
            for pick in [first_wall, second_wall, tab] {
                owners.push(pick_owner(view, pick, changed)?);
            }
            super::tree::not_inside_one_copy(view, &owners)?;
            let same = |a: &ConnectorPick, b: &ConnectorPick| match (a, b) {
                (ConnectorPick::Existing(a), ConnectorPick::Existing(b)) => a == b,
                (ConnectorPick::New(a), ConnectorPick::New(b)) => a.owner == b.owner && a.anchor == b.anchor,
                (ConnectorPick::Existing(_), ConnectorPick::New(_))
                | (ConnectorPick::New(_), ConnectorPick::Existing(_)) => false,
            };
            if same(first_wall, second_wall) || same(first_wall, tab) || same(second_wall, tab) {
                return Err(whole(Phrase::new(key!("width-mate-not-distinct"))));
            }
            Ok(())
        }
        MateSpec::Tangent(TangentMate { first, second }) => {
            surface(view, first)?;
            surface(view, second)?;
            if first.owner == second.owner {
                return Err(at_record(Phrase::new(key!("joint-same-part")), AnyId::Component(first.owner)));
            }
            super::tree::not_inside_one_copy(view, &[first.owner, second.owner])
        }
    }
}

/// Why a surface of a tangency is refused: its component is gone, it is not a face, or the face is refused as an
/// anchor of that component.
fn surface(view: DocView<'_>, surface: &TangentSurface) -> Result<(), Refusal> {
    component(view, surface.owner)?;
    match &surface.surface {
        ConnectorAnchor::FaceCentre { .. } => anchor(view, surface.owner, &surface.surface),
        ConnectorAnchor::Origin
        | ConnectorAnchor::BasePlane(_)
        | ConnectorAnchor::EdgeMiddle { .. }
        | ConnectorAnchor::Vertex { .. } => {
            Err(at_record(Phrase::new(key!("tangent-mate-needs-faces")), AnyId::Component(surface.owner)))
        }
    }
}

/// What a mate holds, its connectors made first where its picks make them, in the order of its walls and tab: the one
/// translation of a mate made and of one changed. A group holds each member once.
fn mate_kind(edit: &mut Edit<'_>, kind: &MateSpec, made: &mut Vec<AnyId>) -> Result<MateKind, Refusal> {
    Ok(match kind {
        MateSpec::Group { members } => MateKind::Group { members: distinct(members) },
        MateSpec::Width(picks) => MateKind::Width(WidthMate {
            first_wall: picked(edit, &picks.first_wall, made)?,
            second_wall: picked(edit, &picks.second_wall, made)?,
            tab: picked(edit, &picks.tab, made)?,
        }),
        MateSpec::Tangent(tangent) => MateKind::Tangent(tangent.clone()),
    })
}

/// The connectors a mate stands on.
fn connectors_of(kind: &MateKind) -> Vec<Id<ConnectorRec>> {
    match kind {
        MateKind::Width(WidthMate { first_wall, second_wall, tab }) => vec![*first_wall, *second_wall, *tab],
        MateKind::Group { .. } | MateKind::Tangent(_) => Vec::new(),
    }
}

/// Changes what a mate holds. A connector made for it alone ([`ConnectorLife::OfJoint`]) that nothing stands on once
/// the mate holds the new ones goes, as it would go with the mate: a change of the walls leaves no debris behind.
pub(super) fn change_mate(edit: &mut Edit<'_>, change: &ChangeMate) -> Result<Applied, Refusal> {
    let before = connectors_of(&mate(edit.view().as_view(), change.mate)?.kind);
    let mut made = Vec::new();
    let kind = mate_kind(edit, &change.kind, &mut made)?;
    let after = connectors_of(&kind);
    {
        let mut mates = edit.mates();
        let Some(record) = mates.get_mut(change.mate) else { return Err(Refusal::gone(AnyId::Mate(change.mate))) };
        record.kind = kind;
    }
    let view = edit.view().as_view();
    let left: Vec<AnyId> = before
        .into_iter()
        .filter(|c| !after.contains(c))
        .filter(|c| view.connector(*c).is_some_and(|r| r.life == ConnectorLife::OfJoint))
        .filter(|c| view.standing_on(*c).is_empty())
        .map(AnyId::Connector)
        .collect();
    if left.is_empty() {
        return Ok(Applied { made, removed: Vec::new() });
    }
    let doomed = deletion(view, &left, Cascade::Alone);
    remove_all(edit, &doomed)?;
    Ok(Applied { made, removed: doomed.into_iter().collect() })
}

/// Adds a mate, the connectors its picks make first.
pub(super) fn add_mate(edit: &mut Edit<'_>, kind: &MateSpec) -> Result<Applied, Refusal> {
    let mut made = Vec::new();
    let kind = mate_kind(edit, kind, &mut made)?;
    let name = auto_name(edit.view().as_view(), NameKind::Mate);
    let record = MateRec { id: edit.new_id(), name, kind };
    let id = edit.mates().insert(record)?;
    made.push(AnyId::Mate(id));
    Ok(Applied { made, removed: Vec::new() })
}

/// What a relation ties: its kind and its two freedoms, for the one check of a relation made and changed.
#[derive(Clone, Copy)]
struct Ties {
    kind: RelationKind,
    first: RelationSlot,
    second: RelationSlot,
}

/// Why a relation may not tie what it is asked to: a joint is gone; both ends are one slot; the slots are not in one
/// joint for a screw or not in two for the other kinds; a slot is no freedom or does not move as the kind says.
fn check_ties(view: DocView<'_>, ties: Ties) -> Result<(), Refusal> {
    let motions = ties.kind.motions();
    slot_moves(view, ties.first, motions.first)?;
    slot_moves(view, ties.second, motions.second)?;
    if ties.first == ties.second {
        return Err(whole(Phrase::new(key!("relation-same-slot"))));
    }
    let one_joint = ties.first.joint == ties.second.joint;
    match ties.kind.joints() {
        RelationJoints::One if !one_joint => Err(whole(Phrase::new(key!("relation-needs-one-joint")))),
        RelationJoints::Two if one_joint => Err(whole(Phrase::new(key!("relation-needs-two-joints")))),
        RelationJoints::One | RelationJoints::Two => Ok(()),
    }
}

/// Why a relation may not be changed: it is gone, it would tie what a relation may not tie ([`check_ties`]), or its
/// ratio does not fall within the spec of its new kind (a ratio of a gear read as a travel per turn of a rack).
pub(super) fn check_change_relation(ctx: &CheckCtx<'_>, change: ChangeRelation) -> Result<(), Refusal> {
    let view = ctx.view;
    let held = relation(view, change.relation)?;
    check_ties(view, Ties { kind: change.kind, first: change.first, second: change.second })?;
    let at = RefusalPlace::Value(ValueKey::Relation(change.relation));
    judge_ratio(&ctx.evaluation(), change.kind, held.ratio.input(), at)
}

/// Whether a ratio evaluates within the spec of a relation of `kind` over the numbers of `evaluation`, the refusal
/// placed at `at`: THE check of the ratio of a relation made and of one changed to another kind.
fn judge_ratio(
    evaluation: &Evaluation,
    kind: RelationKind,
    input: &ValueInput,
    at: RefusalPlace,
) -> Result<(), Refusal> {
    input.judged(&relation_spec(kind), evaluation).map(drop).map_err(|why| why.placed(at))
}

/// Changes a relation: its kind, its freedoms and its sense written, its phase captured again from the readings of
/// its freedoms with its ratio as it stands, so the bodies stay where they stand.
pub(super) fn change_relation(
    edit: &mut Edit<'_>,
    ctx: &ApplyCtx<'_>,
    change: ChangeRelation,
) -> Result<Applied, Refusal> {
    let evaluation = Arc::clone(&edit.base().evaluation);
    let held = relation(edit.view().as_view(), change.relation)?;
    let number = ratio(held.ratio.input(), &evaluation)?;
    let ties = Ties { kind: change.kind, first: change.first, second: change.second };
    let phase = phase_of(ctx, ties, Turning { number, sense: change.sense });
    let mut relations = edit.relations();
    let Some(record) = relations.get_mut(change.relation) else {
        return Err(Refusal::gone(AnyId::Relation(change.relation)));
    };
    record.kind = change.kind;
    record.first = change.first;
    record.second = change.second;
    record.sense = change.sense;
    record.phase = phase;
    Ok(Applied::in_place())
}

/// The ratio of a relation and which way the second freedom runs.
#[derive(Clone, Copy)]
struct Turning {
    number: f64,
    sense: RelationSense,
}

/// The phase a relation holds the bodies where they stand by: `phase = second - k x first` from the readings the last
/// solve left, `k` the ratio in the units of the readings (radians and mm): a travel per revolution is per 2 pi of the
/// turn; a reversed sense runs the second the other way. With no reading (nothing solved yet) the phase is zero.
fn phase_of(ctx: &ApplyCtx<'_>, ties: Ties, turning: Turning) -> f64 {
    let per_reading = match ties.kind.ratio_meaning() {
        RatioMeaning::Plain => turning.number,
        RatioMeaning::PerTurn => turning.number / TAU,
    };
    let k = match turning.sense {
        RelationSense::Same => per_reading,
        RelationSense::Reversed => -per_reading,
    };
    let second = ctx.facts.slot_reading(ties.second);
    ctx.facts.slot_reading(ties.first).and_then(|first| second.map(|second| second - k * first)).unwrap_or(0.0)
}

/// Why a relation may not be added: it may not tie what it is asked to ([`check_ties`]), or the ratio does not
/// evaluate within its spec.
pub(super) fn check_relation(ctx: &CheckCtx<'_>, relation: &NewRelation) -> Result<(), Refusal> {
    check_ties(ctx.view, Ties { kind: relation.kind, first: relation.first, second: relation.second })?;
    judge_ratio(&ctx.evaluation(), relation.kind, &relation.ratio, RefusalPlace::Whole)
}

/// Why a slot may not be tied: its joint is gone, the joint is rigid (its slots are settings, not freedoms), or the
/// slot is no freedom of the kind moving as asked (the turn of a slider is none).
fn slot_moves(view: DocView<'_>, slot: RelationSlot, wanted: RelationMotion) -> Result<(), Refusal> {
    let kind = joint(view, slot.joint)?.kind;
    let at = AnyId::Joint(slot.joint);
    if kind == JointKind::Rigid {
        return Err(at_record(Phrase::new(key!("relation-slot-not-free")), at));
    }
    if frees_as(kind, slot.slot, wanted) {
        return Ok(());
    }
    match wanted {
        RelationMotion::Turn => Err(at_record(Phrase::new(key!("relation-needs-turn")), at)),
        RelationMotion::Travel => Err(at_record(Phrase::new(key!("relation-needs-travel")), at)),
    }
}

/// The number of a ratio over the numbers of `evaluation` ([`ValueInput::number`]).
fn ratio(input: &ValueInput, evaluation: &Evaluation) -> Result<f64, Refusal> {
    input.number(evaluation).map_err(|error| ValueRefusal::Expr(error).whole())
}

/// Adds a relation with its phase captured from the readings of its slots ([`phase_of`]), so the relation holds the
/// bodies where they stand.
pub(super) fn add_relation(
    edit: &mut Edit<'_>,
    ctx: &ApplyCtx<'_>,
    relation: &NewRelation,
) -> Result<Applied, Refusal> {
    let evaluation = Arc::clone(&edit.base().evaluation);
    let number = ratio(&relation.ratio, &evaluation)?;
    let ties = Ties { kind: relation.kind, first: relation.first, second: relation.second };
    let phase = phase_of(ctx, ties, Turning { number, sense: relation.sense });
    let name = auto_name(edit.view().as_view(), NameKind::Relation);
    let record = RelationRec {
        id: edit.new_id(),
        name,
        kind: relation.kind,
        first: relation.first,
        second: relation.second,
        ratio: Value::typed(relation.ratio.clone()),
        sense: relation.sense,
        phase,
    };
    let id = edit.relations().insert(record)?;
    Ok(Applied::made(AnyId::Relation(id)))
}
