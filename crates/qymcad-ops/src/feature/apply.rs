//! The writes of the feature requests: a node put into the timeline with its spec, and the operation of a node
//! replaced with the same spec type, so reopening a node reads back exactly what was applied. The requests about a
//! body are written in `body`.

use std::collections::BTreeSet;

use qymcad_doc::{
    AnyId, BodyRef, Combine, Edit, FeatureField, FeatureKind, Node, NodePlace, NodeState, Refusal, Target, ValueKey,
};
use qymcad_value::Ident;

use super::table::At;
use super::{Above, Stand, behaviour, body, counted, datum, fields_of, node_name};
use crate::{Applied, ApplyCtx, ChangeFeature, FeatureOp, NewFeature};

/// Writes a feature request. Called by [`crate::run`] after the check.
///
/// # Errors
///
/// The refusal of the timeline's write guard (a place that would put the node before what it reads), of the component
/// tree, or of the value door a move writes through.
pub(crate) fn apply_feature(op: &FeatureOp, edit: &mut Edit<'_>, ctx: &ApplyCtx<'_>) -> Result<Applied, Refusal> {
    match op {
        FeatureOp::Create(new) => create(edit, ctx, new),
        FeatureOp::Change(change) => change_kind(edit, ctx, change),
        FeatureOp::NewDatum(new) => datum::make(edit, new, ctx.facts),
        FeatureOp::ChangeDatum(change) => datum::change(edit, change, ctx.facts),
        FeatureOp::DatumWhereItStands(node) => {
            let change = super::datum_where_it_stands(edit.view().as_view(), ctx.facts, *node)?;
            datum::change(edit, &change, ctx.facts)
        }
        FeatureOp::MoveBody(moved) => body::move_body(edit, moved),
        FeatureOp::PieceToPart(piece) => body::piece_to_part(edit, piece),
        FeatureOp::DeleteBody(made) => body::delete_body(edit, *made),
        FeatureOp::AcceptFoundByPlace(accept) => body::accept_found(edit, accept),
        FeatureOp::SetBodyLook(look) => body::set_look(edit, look),
    }
}

/// Puts a node of the spec into the timeline at its place, named by its kind and the next ordinal, with the counts the
/// program fills ([`counted`]).
fn create(edit: &mut Edit<'_>, ctx: &ApplyCtx<'_>, new: &NewFeature) -> Result<Applied, Refusal> {
    let view = edit.view().as_view();
    let stand = Stand { part: new.part, at: At::New, above: Above::Place(new.place) };
    let kind = counted(&ctx.check_on(view), &new.spec, stand)?;
    let write = super::copies::BooleanWrite { view, facts: ctx.facts, part: new.part, kind, before: None };
    let kind = super::copies::held_where_seen(write)?;
    let name = node_name(view, &kind);
    let carried = carried_on(ctx, &kind, new);
    // a sketch read from below that cannot come up as it lies is fixed where it stands, its plane where this goes
    let to_fix = super::sketch_fixed::to_fix(view, ctx.facts, &kind, new.part, new.place)?;
    let fixed = super::sketch_fixed::fix(edit, &to_fix, new.place)?;
    let node = Node { id: edit.new_id(), name, kind, part: new.part, state: NodeState::Active, dropped: Vec::new() };
    let id = edit.timeline().insert(node, fixed.place)?;
    if let Some(body) = carried {
        edit.timeline().hand_on(body, id)?;
    }
    let mut made = vec![AnyId::Node(id)];
    made.extend(fixed.made);
    let after = crate::assembly::HoldAfter { part: new.part, written: Some(id), dropped: Vec::new() };
    made.extend(crate::assembly::hold_edge_refs(edit, &after)?);
    Ok(Applied { made, removed: fixed.removed })
}

/// The body of the part a node put in takes over: the part's body where it is put in, where the node's tool lands on
/// the body of its part ([`Target::PartBody`]), which it does not name, so the node below that worked on that body
/// works on the new node's ([`qymcad_doc::TimelineEdit::hand_on`]). At the bar, the body the part leaves there; after a
/// node, the body the part leaves after it; first in the timeline, none.
fn carried_on(ctx: &ApplyCtx<'_>, kind: &FeatureKind, new: &NewFeature) -> Option<BodyRef> {
    let lands_on_part = matches!(
        behaviour(kind).combine(),
        Some(Combine::Add(Target::PartBody) | Combine::Cut(Target::PartBody) | Combine::Intersect(Target::PartBody))
    );
    if !lands_on_part {
        return None;
    }
    match new.place {
        NodePlace::AtBar => ctx.facts.part_body(new.part),
        NodePlace::After(node) => ctx.facts.part_body_after(new.part, node),
        NodePlace::AtStart => None,
    }
}

/// Replaces the operation of a node with the spec, with the counts the program fills ([`counted`]). A name given to a
/// number the new operation no longer holds (the second side of an extent switched to one side) is taken off, so no
/// name is left naming a value that is gone.
fn change_kind(edit: &mut Edit<'_>, ctx: &ApplyCtx<'_>, change: &ChangeFeature) -> Result<Applied, Refusal> {
    let view = edit.view().as_view();
    let Some(part) = view.node(change.node).map(|node| node.part) else {
        return Err(Refusal::gone(AnyId::Node(change.node)));
    };
    let stand = Stand { part, at: At::Node(change.node), above: Above::Node(change.node) };
    let kind = counted(&ctx.check_on(view), &change.spec, stand)?;
    let before = view.node(change.node).map(|node| &node.kind);
    let kind =
        super::copies::held_where_seen(super::copies::BooleanWrite { view, facts: ctx.facts, part, kind, before })?;
    // the faces and the tool bodies of other parts the change lets go, whose references go unless something else reads
    // them
    let now_read = crate::assembly::geometry_read(&kind);
    let was_read: Vec<qymcad_doc::ExternalSource> = view
        .node(change.node)
        .map(|node| crate::assembly::geometry_read(&node.kind))
        .unwrap_or_default()
        .into_iter()
        .filter(|source| !now_read.contains(source))
        .collect();
    let kept: BTreeSet<FeatureField> = fields_of(&kind).into_iter().map(|d| d.field).collect();
    let dropped: Vec<Ident> = edit
        .view()
        .names()
        .all()
        .filter(|named| {
            matches!(named.key, ValueKey::Feature(value) if value.node == change.node && !kept.contains(&value.field))
        })
        .map(|named| named.name.clone())
        .collect();
    edit.timeline().replace_kind(change.node, kind)?;
    let names = edit.names();
    for name in &dropped {
        names.take(name);
    }
    let after = crate::assembly::HoldAfter { part, written: Some(change.node), dropped: was_read };
    let made = crate::assembly::hold_edge_refs(edit, &after)?;
    Ok(Applied { made, removed: Vec::new() })
}
