//! The requests about a body rather than a node: moved by the gizmo or a number typed at it, a piece made a part of
//! its own, deleted, the names its node held found by place accepted, its look.
//!
//! A body is no record: it is the node that makes it and the slot of that node ([`BodyRef`]). Each request here
//! reaches the node, so a body moved twice is moved by one node, and a body deleted takes its node by the one delete
//! policy, except a piece of a split, which the split leaves out (the other pieces stay).

use qymcad_doc::{
    AnyId, Axis3, BodyRef, BodySlot, ComponentKind, ComponentRec, DocView, Edit, Evaluation, FeatureField, FeatureKind,
    FeatureValue, Grounding, Id, MoveBy, MoveFeature, MoveKeeps, Name, NameKind, NameMove, Node, NodePlace, NodeState,
    PieceFeature, Record, RefSet, Refusal, RefusalCode, RefusalPlace, StructureRefusal, TopoMap, Value, ValueInput,
    ValueKey, Visibility, XyzValues, evaluate, set_value,
};
use qymcad_math::{Angle, Placement, Rotation3, Vec3, XyzTurns, tol};
use qymcad_phrase::{Notice, Phrase, key};

use super::copies::move_numbers;
use super::table::{At, Read, value_refused};
use super::{evaluated, node_name};
use crate::naming::auto_name;
use crate::operation::said;
use crate::{AcceptNodeFound, Applied, BodyLook, GivenName, LookColour, MoveBody, PieceToPart, Specs};

/// The node that makes a body, or the refusal that it is gone.
fn maker(view: DocView<'_>, body: BodyRef) -> Result<&Node, Refusal> {
    view.node(body.node).ok_or_else(|| Refusal::gone(AnyId::Node(body.node)))
}

/// The check of a move of a body: the body is there, in the part the move is asked in, and the step is a move the
/// fields take.
pub(super) fn move_refusal(view: DocView<'_>, moved: &MoveBody) -> Option<Refusal> {
    let node = match maker(view, moved.body) {
        Ok(node) => node,
        Err(refusal) => return Some(refusal),
    };
    let Some(part) = view.component(moved.part) else {
        return Some(Refusal::gone(AnyId::Component(moved.part)));
    };
    if part.kind != ComponentKind::Part {
        return Some(said(Phrase::new(key!("feature-needs-part")), RefusalPlace::Whole));
    }
    if node.part != moved.part {
        return Some(said(Phrase::new(key!("feature-body-of-other-part")), RefusalPlace::Whole));
    }
    evaluated(Read::new(view, At::New, moved.part), &move_numbers(&moved.step)).err()
}

/// The check of a piece made a part: the piece is there and built above the rollback bar (the node that reads it is
/// put in at the bar), the new part stands in an assembly, a name typed for it is not blank, and both the part the
/// piece comes from and that assembly have a place in the world, so the new part can stand where the piece stood.
pub(super) fn piece_refusal(view: DocView<'_>, piece: &PieceToPart) -> Option<Refusal> {
    if let GivenName::Typed(text) = &piece.name
        && text.trim().is_empty()
    {
        return Some(said(Phrase::new(key!("name-empty")), RefusalPlace::Whole));
    }
    let node = match maker(view, piece.piece) {
        Ok(node) => node,
        Err(refusal) => return Some(refusal),
    };
    // the piece is a body built: its maker stands above the bar of its part
    if view.timeline().past_bar(node.id) {
        return Some(Refusal::structure(StructureRefusal::OrderBreaksInputs, AnyId::Node(node.id)));
    }
    let Some(parent) = view.component(piece.parent) else {
        return Some(Refusal::gone(AnyId::Component(piece.parent)));
    };
    if parent.kind != ComponentKind::Assembly {
        return Some(Refusal::structure(StructureRefusal::PartTarget, AnyId::Component(piece.parent)));
    }
    new_place(view, StandIn { from: node.part, parent: piece.parent }).err()
}

/// What deleting the piece `body` comes to: the bodies its node leaves out, with it written among them, so the other
/// pieces stay where they are and the body before the node does not come back. Refused when the node that makes it is
/// gone; when it is the own body of a node that is no split (a body of a part goes by the earliest node of the chain
/// that made it, which the tree names); when the piece is not one a split makes or is deleted already; or when it is
/// the last piece a split leaves, which would leave the part no body. A further piece of a cut or of any node that
/// parts a body goes so: the own body stays beside it. Reported behaviour: a body a cut parted off could not be
/// deleted.
fn body_delete(view: DocView<'_>, body: BodyRef) -> Result<Vec<BodySlot>, Refusal> {
    let node = maker(view, body)?;
    let at = RefusalPlace::Record(AnyId::Node(body.node));
    if node.dropped.contains(&body.slot) {
        return Err(Refusal::gone(AnyId::Node(body.node)));
    }
    if let FeatureKind::SplitBody(split) = &node.kind {
        if body.slot.index >= split.pieces.pieces {
            return Err(Refusal::gone(AnyId::Node(body.node)));
        }
        let left = usize::try_from(split.pieces.pieces).unwrap_or(usize::MAX).saturating_sub(node.dropped.len());
        if left <= 1 {
            return Err(said(Phrase::new(key!("delete-piece-last")), at));
        }
    } else if body.slot == BodySlot::OWN {
        return Err(said(Phrase::new(key!("delete-piece-alone")), at));
    }
    let mut dropped = node.dropped.clone();
    dropped.push(body.slot);
    Ok(dropped)
}

/// The check of a delete of a body, by what the delete comes to ([`body_delete`]).
pub(super) fn delete_refusal(view: DocView<'_>, body: BodyRef) -> Option<Refusal> {
    body_delete(view, body).err()
}

/// The check of the names found by place accepted: the node is there and holds every name to be replaced.
pub(super) fn accept_refusal(view: DocView<'_>, accept: &AcceptNodeFound) -> Option<Refusal> {
    let Some(node) = view.node(accept.node) else {
        return Some(Refusal::gone(AnyId::Node(accept.node)));
    };
    let mut refs = RefSet::new();
    node.refs(&mut refs);
    accept
        .rebinds
        .iter()
        .any(|r| !refs.names().contains(&r.was))
        .then(|| said(Phrase::new(key!("accept-name-not-held")), RefusalPlace::Record(AnyId::Node(accept.node))))
}

/// The check of the look of a body: the body and its part are there.
pub(super) fn look_refusal(view: DocView<'_>, look: &BodyLook) -> Option<Refusal> {
    let node = match maker(view, look.body) {
        Ok(node) => node,
        Err(refusal) => return Some(refusal),
    };
    view.component(node.part).is_none().then(|| Refusal::gone(AnyId::Component(node.part)))
}

/// Moves a body: the step is added to the move node of the body, made at the rollback bar when there is none, so every
/// gizmo step and every number typed at the gizmo accumulates into one node.
pub(super) fn move_body(edit: &mut Edit<'_>, moved: &MoveBody) -> Result<Applied, Refusal> {
    let view = edit.view().as_view();
    if let Some(node) = move_node_of(view, moved.body) {
        accumulate(edit, node, &moved.step)?;
        return Ok(Applied::in_place());
    }
    let kind = FeatureKind::Move(MoveFeature { source: moved.body, by: moved.step.clone(), keeps: MoveKeeps::Moved });
    let name = node_name(view, &kind);
    let node = Node { id: edit.new_id(), name, kind, part: moved.part, state: NodeState::Active, dropped: Vec::new() };
    let id = edit.timeline().insert(node, NodePlace::AtBar)?;
    Ok(Applied::made(AnyId::Node(id)))
}

/// The move node of a body: the node itself when the body is the own body of a move (a copy moved included: stepping
/// it moves the copy), else the first move that moves the body itself - a copy made of the body leaves the body where
/// it was, so a step of the body never lands in the copy's node.
fn move_node_of(view: DocView<'_>, body: BodyRef) -> Option<Id<Node>> {
    let made = view.node(body.node)?;
    if body.slot == BodySlot::OWN && matches!(made.kind, FeatureKind::Move(_)) {
        return Some(made.id);
    }
    view.timeline()
        .in_order()
        .find(|n| matches!(&n.kind, FeatureKind::Move(m) if m.source == body && m.keeps == MoveKeeps::Moved))
        .map(|n| n.id)
}

/// The six numbers of a rigid move, as evaluated.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Six {
    /// The shift along X, Y and Z, in mm.
    shift: Vec3,
    /// The turns about X, Y and Z, in degrees.
    turn: Vec3,
}

/// Adds `step` to the move node `node`: the step acts on the result of the moves before it (swapped, a drag after a
/// turn would move along the old axes). A number held by a formula keeps the formula and takes the change on top of it,
/// `(formula) + change`: left alone, the formula took the body back on the next rebuild. A step with no turn leaves the
/// turns as they are and adds the shift; a step that turns writes the turns of the composed rotation.
fn accumulate(edit: &mut Edit<'_>, node: Id<Node>, step: &MoveBy) -> Result<(), Refusal> {
    let view = edit.view().as_view();
    let evaluation = evaluate(view.doc(), &Specs);
    let Some(FeatureKind::Move(held)) = view.node(node).map(|n| n.kind.clone()) else {
        return Err(Refusal::gone(AnyId::Node(node)));
    };
    let old = Six { shift: stored(&evaluation, node, Shift)?, turn: stored(&evaluation, node, Turned)? };
    let by = Six { shift: typed(&evaluation, &step.shift)?, turn: typed(&evaluation, &step.turn)? };
    let new = if by.turn.length() <= tol::VALUE {
        Six { shift: old.shift + by.shift, turn: old.turn }
    } else {
        let placed = placement(old).then(placement(by));
        Six { shift: placed.shift, turn: turns_of(placed.rotation) }
    };
    write_xyz(edit, &Written { node, axes: Shift, held: &held.by.shift, old: old.shift, new: new.shift })?;
    write_xyz(edit, &Written { node, axes: Turned, held: &held.by.turn, old: old.turn, new: new.turn })
}

/// Which three numbers of a move.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Axes {
    /// The shift.
    Shift,
    /// The turns.
    Turned,
}

use Axes::{Shift, Turned};

impl Axes {
    /// The field of one of the three numbers.
    fn field(self, axis: Axis3) -> FeatureField {
        match self {
            Shift => FeatureField::Move(axis),
            Turned => FeatureField::Turn(axis),
        }
    }
}

/// Three stored numbers of a move node as the evaluation has them.
fn stored(evaluation: &Evaluation, node: Id<Node>, axes: Axes) -> Result<Vec3, Refusal> {
    let read = |axis| {
        let key = ValueKey::Feature(FeatureValue { node, field: axes.field(axis) });
        evaluation.number(&key).map_err(|fault| value_refused(fault.refusal(), RefusalPlace::Value(key)))
    };
    Ok(Vec3 { x: read(Axis3::X)?, y: read(Axis3::Y)?, z: read(Axis3::Z)? })
}

/// Three typed numbers of a step, as they evaluate.
fn typed(evaluation: &Evaluation, values: &XyzValues) -> Result<Vec3, Refusal> {
    let read = |value: &Value| {
        value
            .input()
            .number(evaluation)
            .map_err(|e| value_refused(qymcad_doc::ValueRefusal::Expr(e), RefusalPlace::Whole))
    };
    Ok(Vec3 { x: read(&values.x)?, y: read(&values.y)?, z: read(&values.z)? })
}

/// Three numbers of a move node to write.
struct Written<'h> {
    node: Id<Node>,
    axes: Axes,
    held: &'h XyzValues,
    old: Vec3,
    new: Vec3,
}

/// Writes the numbers of `written` that changed, through the value door.
fn write_xyz(edit: &mut Edit<'_>, written: &Written<'_>) -> Result<(), Refusal> {
    for axis in Axis3::ALL {
        let old = axis.of(written.old);
        let new = axis.of(written.new);
        if (new - old).abs() <= tol::VALUE {
            continue;
        }
        let key = ValueKey::Feature(FeatureValue { node: written.node, field: written.axes.field(axis) });
        set_value(edit, key, &with_change(written.held.along(axis), NumberMove { old, new }), &Specs)?;
    }
    Ok(())
}

/// A number moved from what it was to what it becomes.
#[derive(Clone, Copy, Debug)]
struct NumberMove {
    old: f64,
    new: f64,
}

/// What a value becomes when its number moves: a formula keeps itself and takes the change on top
/// ([`ValueInput::plus`]: `(w) + 5`, `(w) - 2.5`), a plain number becomes the new number.
fn with_change(held: &Value, moved: NumberMove) -> ValueInput {
    let NumberMove { old, new } = moved;
    let ValueInput::Formula(formula) = held.input() else {
        return ValueInput::Literal(new);
    };
    if formula.as_literal().is_some() {
        return ValueInput::Literal(new);
    }
    held.input().plus(new - old).unwrap_or(ValueInput::Literal(new))
}

/// The placement of six numbers: the turns about X, then Y, then Z through the part's origin, then the shift.
fn placement(six: Six) -> Placement {
    let turns =
        XyzTurns { x: Angle::degrees(six.turn.x), y: Angle::degrees(six.turn.y), z: Angle::degrees(six.turn.z) };
    Placement::of_turns_and_shift(turns, six.shift)
}

/// The turns about X, then Y, then Z, in degrees, that make `rotation`, by [`Rotation3::turns`].
fn turns_of(rotation: Rotation3) -> Vec3 {
    let turns = rotation.turns();
    Vec3 { x: turns.x.to_degrees(), y: turns.y.to_degrees(), z: turns.z.to_degrees() }
}

/// Makes a piece a part of its own, standing where the piece stood: a new part in the assembly asked, under the name
/// typed or the next made name of a part, holding one node that reads the piece, put in at the rollback bar as every
/// new node is, so it is built where the person stands in the timeline (the check refuses a piece built below the bar).
pub(super) fn piece_to_part(edit: &mut Edit<'_>, piece: &PieceToPart) -> Result<Applied, Refusal> {
    let view = edit.view().as_view();
    let from = maker(view, piece.piece)?.part;
    let placement = new_place(view, StandIn { from, parent: piece.parent })?;
    let order = qymcad_value::count32(view.components().children(piece.parent).count());
    let kind = FeatureKind::Piece(PieceFeature { source: piece.piece });
    let name = node_name(view, &kind);
    let part_name = match &piece.name {
        GivenName::Made => auto_name(view, NameKind::Part),
        GivenName::Typed(text) => Name::Given(text.clone()),
    };
    let part = ComponentRec {
        id: edit.new_id(),
        name: part_name,
        kind: ComponentKind::Part,
        parent: Some(piece.parent),
        order,
        placement,
        visibility: Visibility::Shown,
        grounding: Grounding::Free,
        context_hidden: qymcad_doc::HiddenInContext::default(),
    };
    let part = edit.components().insert(part)?;
    let node = Node { id: edit.new_id(), name, kind, part, state: NodeState::Active, dropped: Vec::new() };
    let node = edit.timeline().insert(node, NodePlace::AtBar)?;
    Ok(Applied { made: vec![AnyId::Component(part), AnyId::Node(node)], removed: Vec::new() })
}

/// A part to stand in an assembly where another part stands in the world.
#[derive(Clone, Copy, Debug)]
struct StandIn {
    /// The part whose place in the world is kept.
    from: Id<ComponentRec>,
    /// The assembly the new placement is written in.
    parent: Id<ComponentRec>,
}

/// The placement in the parent that stands a part where the part `from` stands in the world.
fn new_place(view: DocView<'_>, stand: StandIn) -> Result<Placement, Refusal> {
    let StandIn { from, parent } = stand;
    let world = |id| {
        qymcad_doc::component_world(&view, id, &qymcad_doc::Authored).map_err(|unplaced| Refusal {
            cause: RefusalCode::Said(Notice::of(&unplaced)),
            at: RefusalPlace::Record(AnyId::Component(id)),
        })
    };
    Ok(world(from)?.then(world(parent)?.inverse()))
}

/// Deletes a piece a node makes: the node writes it among the bodies it leaves out ([`body_delete`]).
pub(super) fn delete_body(edit: &mut Edit<'_>, body: BodyRef) -> Result<Applied, Refusal> {
    let dropped = body_delete(edit.view().as_view(), body)?;
    edit.timeline().set_dropped(body.node, dropped)?;
    Ok(Applied::in_place())
}

/// Accepts the names a node's references were found by place under: each name it held is replaced by the one found.
pub(super) fn accept_found(edit: &mut Edit<'_>, accept: &AcceptNodeFound) -> Result<Applied, Refusal> {
    let Some(mut renamed) = edit.view().node(accept.node).cloned() else {
        return Err(Refusal::gone(AnyId::Node(accept.node)));
    };
    let mut map = TopoMap::default();
    for rebind in &accept.rebinds {
        map.insert(NameMove { from: rebind.was, to: rebind.now });
    }
    renamed.rename_topology(&map);
    edit.timeline().replace_kind(accept.node, renamed.kind)?;
    Ok(Applied::in_place())
}

/// Writes the look of a body: its name, colour and visibility are its part's.
pub(super) fn set_look(edit: &mut Edit<'_>, look: &BodyLook) -> Result<Applied, Refusal> {
    let part = maker(edit.view().as_view(), look.body)?.part;
    match look.colour {
        LookColour::Kept => {}
        LookColour::Set(colour) => {
            let _was = edit.colours().parts.insert(part, colour);
        }
        LookColour::Palette => {
            let _was = edit.colours().parts.remove(&part);
        }
    }
    if let Some(visibility) = look.visibility {
        edit.components().set_visibility(part, visibility)?;
    }
    Ok(Applied::in_place())
}
