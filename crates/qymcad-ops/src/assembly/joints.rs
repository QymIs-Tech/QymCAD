//! Joints and the connectors they stand on: a joint added (on connectors that exist or are made for it), changed
//! (kind, side, roles, hold, scope, the anchor or the secondary axis of one end), deleted with the connectors made for
//! it; a connector made, changed and deleted on its own.
//!
//! A joint's name is made once as a joint and an ordinal; its words follow the joint's kind as it stands. Whatever
//! changes what a joint's frames are (its kind, its roles, an anchor, an axis) decides its side again from where the
//! bodies are seen, since the side chosen belongs to the frames it was chosen for: replacing a face turned a body by
//! exactly 180.000 deg while the old answer was kept. A joint held as built takes its arrangement again from where
//! the bodies stand when its kind or what one of its connectors stands on changes, so the change moves no body;
//! swapping its roles inverts the arrangement, which is the same arrangement seen from the other end.
//!
//! A joint is made, changed and deleted only in the active context: both ends inside the assembly worked in, and in
//! two different components standing directly in it. A joint between two parts of one subassembly belongs to that
//! subassembly and is made from inside it; ghosts of other subassemblies are seen to be referred to, not joined.

use qymcad_doc::Nest;
use std::sync::Arc;

use qymcad_doc::{
    AnchorShape, AnyId, ComponentKind, ComponentRec, ConnectorAnchor, ConnectorLife, ConnectorRec, DocView, Edit,
    Grounding, Id, JointHold, JointRec, JointSlot, JointSlots, NameKind, Refusal, SecondaryAxis, SlotRec, SlotRole,
    Value, XyzValues,
};
use qymcad_phrase::{Arg, Phrase, key};

use super::lead::driving_joint;
use super::side::{Ends, SideReading};
use super::tree::component;
use super::{at_record, whole};
use crate::naming::auto_name;
use crate::{
    Applied, ApplyCtx, ChangeConnector, ChangeJoint, ConnectorChange, ConnectorPick, ContextPath, JointChange,
    JointEnd, NewConnector, NewJoint, slot_takes,
};

/// The joint, or the refusal that it is gone.
pub(super) fn joint(view: DocView<'_>, id: Id<JointRec>) -> Result<&JointRec, Refusal> {
    view.joint(id).ok_or_else(|| Refusal::gone(AnyId::Joint(id)))
}

/// The connector, or the refusal that it is gone.
fn connector(view: DocView<'_>, id: Id<ConnectorRec>) -> Result<&ConnectorRec, Refusal> {
    view.connector(id).ok_or_else(|| Refusal::gone(AnyId::Connector(id)))
}

/// Why `owner` may not stand on `anchor`: the body is gone, or it belongs to a part outside `owner`. A connector of a
/// subassembly may stand on a body of a part inside it, which is how a joint moves the subassembly as one.
pub(super) fn anchor(view: DocView<'_>, owner: Id<ComponentRec>, anchor: &ConnectorAnchor) -> Result<(), Refusal> {
    let Some(part) = part_under(view, anchor)? else { return Ok(()) };
    if view.components().within(Nest { inner: part, outer: owner }) {
        Ok(())
    } else {
        Err(at_record(Phrase::new(key!("connector-anchor-outside-owner")), AnyId::Component(owner)))
    }
}

/// The part whose body `anchor` stands on; `None` for the origin or a base plane of the owner, which stand on no body.
///
/// # Errors
///
/// The body's node is gone.
pub fn part_under(view: DocView<'_>, anchor: &ConnectorAnchor) -> Result<Option<Id<ComponentRec>>, Refusal> {
    let body = match anchor {
        ConnectorAnchor::Origin | ConnectorAnchor::BasePlane(_) => return Ok(None),
        ConnectorAnchor::FaceCentre { body, .. }
        | ConnectorAnchor::EdgeMiddle { body, .. }
        | ConnectorAnchor::Vertex { body, .. } => body,
    };
    Ok(Some(view.node(body.node).ok_or_else(|| Refusal::gone(AnyId::Node(body.node)))?.part))
}

/// Why `owner` may not take `secondary` as the secondary axis of a connector: its geometry is refused as an anchor,
/// or it is a point, which gives no direction.
fn secondary(view: DocView<'_>, owner: Id<ComponentRec>, secondary: &SecondaryAxis) -> Result<(), Refusal> {
    match secondary {
        SecondaryAxis::Derived => Ok(()),
        SecondaryAxis::Along(along) => {
            anchor(view, owner, along)?;
            match along.shape() {
                AnchorShape::Point => {
                    Err(at_record(Phrase::new(key!("connector-axis-no-direction")), AnyId::Component(owner)))
                }
                AnchorShape::Plane | AnchorShape::Axis => Ok(()),
            }
        }
    }
}

/// Why a connector may not be made: its component is gone, or what it stands on is refused.
pub(super) fn check_connector(view: DocView<'_>, new: &NewConnector) -> Result<(), Refusal> {
    component(view, new.owner)?;
    anchor(view, new.owner, &new.anchor)?;
    secondary(view, new.owner, &new.secondary)
}

/// The component a connector pick stands on, or why the pick is refused: a connector made for one joint or mate is
/// taken by it, but by `changed` itself, the record a change of which picks it again.
pub(super) fn pick_owner(
    view: DocView<'_>,
    pick: &ConnectorPick,
    changed: Option<AnyId>,
) -> Result<Id<ComponentRec>, Refusal> {
    match pick {
        ConnectorPick::Existing(id) => {
            let record = connector(view, *id)?;
            let others = view.standing_on(record.id).into_iter().any(|holder| Some(holder) != changed);
            let taken = record.life == ConnectorLife::OfJoint && others;
            if taken {
                return Err(at_record(Phrase::new(key!("joint-connector-taken")), AnyId::Connector(*id)));
            }
            Ok(record.owner)
        }
        ConnectorPick::New(new) => {
            check_connector(view, new)?;
            Ok(new.owner)
        }
    }
}

/// Why an end of a joint of `owner` may not stand on `anchor`: it belongs to a part a joint moves inside the owner (the
/// part itself or an assembly between it and the owner). Such an anchor travels with that part, and the joint on it is
/// never solved: the released program measured 60 mm of drift per solve, without end, and refused the click of a
/// joint's end at once, before the geometry was read. A mate's or a standalone connector's pick is not refused, as
/// released. The same verdict is given to a joint the document already holds when its parts are solved
/// (`qymcad_rebuild`'s assembly problem): an end whose part a slider laid later moves is left out of the solve and
/// named. What moves is read off every joint of the document, as the lead of a drag reads it.
///
/// # Errors
///
/// `j-anchor-on-moving-part-refused` at `owner` for an anchor on a moving part; the refusal that the anchor's node is
/// gone when it is.
pub fn on_still_geometry(view: DocView<'_>, owner: Id<ComponentRec>, anchor: &ConnectorAnchor) -> Result<(), Refusal> {
    let Some(part) = part_under(view, anchor)? else { return Ok(()) };
    let inside = view.components().ancestry(part);
    let moving = inside.iter().take_while(|at| **at != owner).any(|at| driving_joint(view, *at).is_some());
    if moving {
        Err(at_record(Phrase::new(key!("j-anchor-on-moving-part-refused")), AnyId::Component(owner)))
    } else {
        Ok(())
    }
}

/// THE COMPONENT WORKED IN: the last of the context path, the root at the root. What a joint, a part made, a sketch
/// laid and every panel of the window read as where the person works.
#[must_use]
pub fn component_worked_in(view: DocView<'_>, context: &ContextPath) -> Id<ComponentRec> {
    context.active().unwrap_or_else(|| view.components().root())
}

/// The assembly worked in: the component at the end of the path (the root when the path is empty), when it is an
/// assembly. A new part, a pattern, a mirrored copy and a joint all stand in it.
#[must_use]
pub fn assembly_worked_in(view: DocView<'_>, context: &ContextPath) -> Option<Id<ComponentRec>> {
    let component = component_worked_in(view, context);
    view.component(component).filter(|c| c.kind == ComponentKind::Assembly).map(|c| c.id)
}

/// THE ASSEMBLY AT A COMPONENT: the component itself when it is an assembly, else the assembly holding the part.
/// `None` when the component is gone or is a part standing in nothing. A part inserted from the library and a component
/// pasted go there.
#[must_use]
pub fn assembly_at(view: DocView<'_>, component: Id<ComponentRec>) -> Option<Id<ComponentRec>> {
    let record = view.component(component)?;
    match record.kind {
        ComponentKind::Assembly => Some(component),
        ComponentKind::Part => record.parent,
    }
}

/// THE COMPONENT A BODY IS SELECTED AS in the assembly worked in, `owner` the component the body stands for (the part
/// whose timeline made it, or the copy a pattern of components or a mirror laid it for): the one standing directly in
/// the assembly that holds the owner ([`level_in`]), as the released program selected the part a click in an assembly
/// landed on. `None` in a part. Reported behaviour: a click on a copy of a pattern of components selected the assembly
/// itself, whose timeline holds the pattern, and every copy was taken as one.
#[must_use]
pub fn owner_at_level(view: DocView<'_>, context: &ContextPath, owner: Id<ComponentRec>) -> Option<Id<ComponentRec>> {
    let home = assembly_worked_in(view, context)?;
    Some(level_in(view, LevelAsk { home, owner }))
}

/// Why a joint may not stand on the owner from the home: the component is outside the assembly worked in.
fn in_context(view: DocView<'_>, ask: LevelAsk) -> Result<(), Refusal> {
    let LevelAsk { home, owner } = ask;
    if view.components().within(Nest { inner: owner, outer: home }) {
        Ok(())
    } else {
        Err(at_record(Phrase::new(key!("joint-outside-active-assembly")), AnyId::Component(owner)))
    }
}

/// A component and the assembly it is joined from ([`level_in`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LevelAsk {
    /// The assembly worked in.
    pub home: Id<ComponentRec>,
    /// The component a pick stands on, anywhere below the assembly (or outside it).
    pub owner: Id<ComponentRec>,
}

/// The component standing directly in the assembly that holds the owner: the level a joint, a mate or a grounding of
/// the assembly joins at, not a leaf part inside one of its subassemblies. The owner itself when it stands directly in
/// the assembly, is the assembly, or stands outside it. The check of a joint and the tool that makes it read the same
/// level.
#[must_use]
pub fn level_in(view: DocView<'_>, ask: LevelAsk) -> Id<ComponentRec> {
    let LevelAsk { home, owner } = ask;
    let ancestry = view.components().ancestry(owner);
    ancestry
        .iter()
        .position(|c| *c == home)
        .and_then(|at| at.checked_sub(1))
        .and_then(|below| ancestry.get(below))
        .copied()
        .unwrap_or(owner)
}

/// Why a joint may not be added: a connector is refused, an end stands outside the active context, both ends are one
/// connector, both stand on one component or one stands inside the other, both stand in one component of the context
/// (a joint of that subassembly, made from inside it), or the arrangement held as built is not finite.
pub(super) fn check_add(view: DocView<'_>, context: &ContextPath, joint: &NewJoint) -> Result<(), Refusal> {
    let first = pick_owner(view, &joint.first, None)?;
    let second = pick_owner(view, &joint.second, None)?;
    for end in [&joint.first, &joint.second] {
        if let ConnectorPick::New(new) = end {
            on_still_geometry(view, new.owner, &new.anchor)?;
        }
    }
    let home = component_worked_in(view, context);
    in_context(view, LevelAsk { home, owner: first })?;
    in_context(view, LevelAsk { home, owner: second })?;
    if let ConnectorPick::Existing(a) = &joint.first
        && let ConnectorPick::Existing(b) = &joint.second
        && a == b
    {
        return Err(at_record(Phrase::new(key!("joint-one-connector")), AnyId::Connector(*a)));
    }
    if first == second {
        return Err(at_record(Phrase::new(key!("joint-same-part")), AnyId::Component(first)));
    }
    super::tree::not_inside_one_copy(view, &[first, second])?;
    let tree = view.components();
    if tree.within(Nest { inner: first, outer: second }) || tree.within(Nest { inner: second, outer: first }) {
        return Err(at_record(Phrase::new(key!("joint-owner-inside-other")), AnyId::Component(second)));
    }
    let level = level_in(view, LevelAsk { home, owner: first });
    if level == level_in(view, LevelAsk { home, owner: second }) {
        return Err(at_record(Phrase::new(key!("joint-same-subassembly")), AnyId::Component(level)));
    }
    hold_finite(&joint.hold)
}

/// Refuses an arrangement held as built with a number that is not finite.
fn hold_finite(hold: &JointHold) -> Result<(), Refusal> {
    match hold {
        JointHold::Align => Ok(()),
        JointHold::AsBuilt { relative } if relative.rows().values.iter().all(|v| v.is_finite()) => Ok(()),
        JointHold::AsBuilt { .. } => Err(whole(Phrase::new(key!("joint-as-built-not-finite")))),
    }
}

/// The three slots of a new joint: free, unbounded. A joint never invents a value until one is given.
fn free_slots() -> JointSlots {
    JointSlots { first: SlotRec::free(), second: SlotRec::free(), third: SlotRec::free() }
}

/// Makes a connector with its offsets and turn at zero and the life the request gives it.
fn insert_connector(edit: &mut Edit<'_>, new: &NewConnector) -> Result<Id<ConnectorRec>, Refusal> {
    let name = auto_name(edit.view().as_view(), NameKind::Connector);
    let zero = || Value::literal(0.0);
    let record = ConnectorRec {
        id: edit.new_id(),
        name,
        life: new.life,
        owner: new.owner,
        anchor: new.anchor.clone(),
        point: new.point,
        facing: new.facing,
        offset: XyzValues { x: zero(), y: zero(), z: zero() },
        turn: zero(),
        secondary: new.secondary.clone(),
    };
    Ok(edit.connectors().insert(record)?)
}

/// The connector a pick names, made when it is new, with the life the request gives it: a tool making a connector
/// for this joint alone asks [`ConnectorLife::OfJoint`], so it goes with the joint and the document does not fill
/// with debris nobody made; one that is to stay for later joints asks [`ConnectorLife::Standalone`].
pub(super) fn picked(
    edit: &mut Edit<'_>,
    pick: &ConnectorPick,
    made: &mut Vec<AnyId>,
) -> Result<Id<ConnectorRec>, Refusal> {
    match pick {
        ConnectorPick::Existing(id) => Ok(*id),
        ConnectorPick::New(new) => {
            let id = insert_connector(edit, new)?;
            made.push(AnyId::Connector(id));
            Ok(id)
        }
    }
}

/// Adds a joint: its connectors (made when new), free slots, and the side decided once from where the bodies are
/// seen.
pub(super) fn add(edit: &mut Edit<'_>, ctx: &ApplyCtx<'_>, joint: &NewJoint) -> Result<Applied, Refusal> {
    let mut made = Vec::new();
    let first = picked(edit, &joint.first, &mut made)?;
    let second = picked(edit, &joint.second, &mut made)?;
    let base = Arc::clone(&edit.base().doc);
    let evaluation = Arc::clone(&edit.base().evaluation);
    let view = edit.view().as_view();
    let reading = SideReading { view, base: base.view(), facts: ctx.facts, evaluation: &evaluation };
    let side = reading.side(Ends { first, second }, &joint.hold);
    let name = auto_name(view, NameKind::Joint);
    let to_ground = first_grounding(view, ctx.context, first);
    let record = JointRec {
        id: edit.new_id(),
        name,
        kind: joint.kind,
        first,
        second,
        slots: free_slots(),
        side,
        scope: joint.scope,
        hold: joint.hold,
        slide: joint.slide,
    };
    let id = edit.joints().insert(record)?;
    made.push(AnyId::Joint(id));
    if let Some(level) = to_ground {
        edit.components().set_grounding(level, Grounding::Grounded)?;
    }
    Ok(Applied { made, removed: Vec::new() })
}

/// THE FIRST JOINT OF AN ASSEMBLY WITH NOTHING GROUNDED GROUNDS ITS FIRST END: the component standing in the assembly
/// worked in that holds the first connector. With nothing grounded the solve has nothing to hold still, and the parts
/// a person just placed would move away from where they stand. `None` when a component of the assembly is grounded.
fn first_grounding(view: DocView<'_>, context: &ContextPath, first: Id<ConnectorRec>) -> Option<Id<ComponentRec>> {
    let home = component_worked_in(view, context);
    if view.components().children(home).any(|c| c.grounding == Grounding::Grounded) {
        return None;
    }
    let owner = view.connector(first)?.owner;
    Some(level_in(view, LevelAsk { home, owner }))
}

/// The connector at one end of a joint.
fn end_of(record: &JointRec, end: JointEnd) -> Id<ConnectorRec> {
    match end {
        JointEnd::First => record.first,
        JointEnd::Second => record.second,
    }
}

/// Why a joint may not be touched from the active context: it is gone, or an end stands outside the assembly worked
/// in.
pub(super) fn check_in_context(view: DocView<'_>, context: &ContextPath, id: Id<JointRec>) -> Result<(), Refusal> {
    let record = joint(view, id)?;
    let home = component_worked_in(view, context);
    in_context(view, LevelAsk { home, owner: connector(view, record.first)?.owner })?;
    in_context(view, LevelAsk { home, owner: connector(view, record.second)?.owner })
}

/// Why a joint may not be changed: it is gone or outside the active context, the new anchor or axis of an end is
/// refused, or an arrangement held as built is not finite.
pub(super) fn check_change(view: DocView<'_>, context: &ContextPath, change: &ChangeJoint) -> Result<(), Refusal> {
    check_in_context(view, context, change.joint)?;
    let record = joint(view, change.joint)?;
    match &change.change {
        JointChange::Kind(_)
        | JointChange::Side(_)
        | JointChange::SwapRoles
        | JointChange::Scope(_)
        | JointChange::Slide(_) => Ok(()),
        JointChange::Hold(hold) => hold_finite(hold),
        JointChange::Anchor { end, anchor: on } => {
            let owner = reowned(view, record, *end, on)?;
            anchor(view, owner, on)?;
            on_still_geometry(view, owner, on)
        }
        JointChange::Axis { end, secondary: along } => {
            let owner = connector(view, end_of(record, *end))?.owner;
            secondary(view, owner, along)
        }
    }
}

/// THE OWNER AN END OF A JOINT STANDS ON once it takes the anchor `on`: the owner it has, when `on` lies on it or is
/// its origin or base plane; else the component holding `on` at the level of that owner (a part beside it in the same
/// assembly), so a joint whose anchor's body is gone is mended by pointing at live geometry of another part, as the
/// released program mended it. Refused when the end would land on the part of the other end, when the connector holds
/// other joints or mates too (they would move with it), and when nothing at that level holds `on`.
fn reowned(
    view: DocView<'_>,
    record: &JointRec,
    end: JointEnd,
    on: &ConnectorAnchor,
) -> Result<Id<ComponentRec>, Refusal> {
    let id = end_of(record, end);
    let owner = connector(view, id)?.owner;
    let Some(part) = part_under(view, on)? else { return Ok(owner) };
    let chain = view.components().ancestry(part);
    if chain.contains(&owner) {
        return Ok(owner);
    }
    let level = view.component(owner).and_then(|c| c.parent);
    let outside = || at_record(Phrase::new(key!("connector-anchor-outside-owner")), AnyId::Component(owner));
    let new = chain
        .into_iter()
        .find(|component| view.component(*component).and_then(|c| c.parent) == level)
        .ok_or_else(outside)?;
    let other = match end {
        JointEnd::First => record.second,
        JointEnd::Second => record.first,
    };
    if connector(view, other)?.owner == new {
        return Err(at_record(Phrase::new(key!("joint-same-part")), AnyId::Joint(record.id)));
    }
    if view.standing_on(id).len() > 1 {
        return Err(outside());
    }
    Ok(new)
}

/// Whether deciding again takes a joint's arrangement held as built from where the bodies stand now.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Arrangement {
    /// Taken again: the frames it was taken between have changed, or the joint's kind has.
    Retaken,
    /// Kept as written: the person gave it, or it was carried over exactly.
    Kept,
}

/// Changes a joint. A change of kind drops the values of a slot the new kind does not have, takes an arrangement held
/// as built again and decides the side again; a change of
/// roles inverts the arrangement and decides the side again; a change of hold writes the hold given and decides the
/// side for it. A new anchor or axis of an end changes that connector, and every joint standing on it takes its
/// arrangement and its side again.
pub(super) fn change(edit: &mut Edit<'_>, ctx: &ApplyCtx<'_>, change: &ChangeJoint) -> Result<Applied, Refusal> {
    let id = change.joint;
    let arrangement = match &change.change {
        JointChange::Kind(kind) => {
            write(edit, id, |j| rekind(j, *kind))?;
            Arrangement::Retaken
        }
        JointChange::Side(side) => {
            write(edit, id, |j| j.side = *side)?;
            return Ok(Applied::in_place());
        }
        JointChange::SwapRoles => {
            write(edit, id, swap_roles)?;
            Arrangement::Kept
        }
        JointChange::Hold(hold) => {
            write(edit, id, |j| j.hold = *hold)?;
            Arrangement::Kept
        }
        JointChange::Scope(scope) => {
            write(edit, id, |j| j.scope = *scope)?;
            return Ok(Applied::in_place());
        }
        // the part slides along the axis chosen from where it stands: the arrangement is kept, the travel read anew
        JointChange::Slide(slide) => {
            write(edit, id, |j| j.slide = *slide)?;
            Arrangement::Kept
        }
        JointChange::Anchor { end, anchor: on } => {
            return move_anchor(edit, ctx, MovedEnd { joint: id, end: *end, on });
        }
        JointChange::Axis { end, secondary: along } => {
            let connector = end_of(joint(edit.view().as_view(), id)?, *end);
            return reshape(edit, ctx, connector, |c| c.secondary = along.clone());
        }
    };
    decide_again(edit, ctx, &[id], arrangement)?;
    Ok(Applied::in_place())
}

/// A joint of another kind: the drive and limits of a slot the new kind holds no value in, and the limits of a slot
/// that is no freedom of it, go with the change, in its step - the bar of the joint shows no field for them, so
/// nothing else could clear them.
fn rekind(j: &mut JointRec, kind: qymcad_doc::JointKind) {
    j.kind = kind;
    for slot in JointSlot::ALL {
        if !slot_takes(kind, slot, SlotRole::Drive) {
            *j.slots.get_mut(slot) = SlotRec::free();
        } else if !slot_takes(kind, slot, SlotRole::LimitMin) {
            j.slots.get_mut(slot).limits = SlotRec::free().limits;
        }
    }
}

/// A joint with its roles swapped: its ends trade places, and an arrangement held as built is inverted.
fn swap_roles(j: &mut JointRec) {
    core::mem::swap(&mut j.first, &mut j.second);
    if let JointHold::AsBuilt { relative } = j.hold {
        j.hold = JointHold::AsBuilt { relative: relative.inverse() };
    }
}

/// An end of a joint given a new anchor.
#[derive(Clone, Copy)]
struct MovedEnd<'a> {
    joint: Id<JointRec>,
    end: JointEnd,
    on: &'a ConnectorAnchor,
}

/// The connector at an end of a joint stood on its new anchor, owned by the part that holds it; a secondary axis on
/// the part the end leaves is that part's geometry, so the new part derives its own.
fn move_anchor(edit: &mut Edit<'_>, ctx: &ApplyCtx<'_>, moved: MovedEnd<'_>) -> Result<Applied, Refusal> {
    let MovedEnd { joint: id, end, on } = moved;
    let view = edit.view().as_view();
    let record = joint(view, id)?;
    let connector = end_of(record, end);
    let owner = reowned(view, record, end, on)?;
    reshape(edit, ctx, connector, |c| {
        if c.owner != owner {
            c.secondary = SecondaryAxis::Derived;
        }
        c.anchor = on.clone();
        c.owner = owner;
    })
}

/// Writes a joint through `f`.
fn write(edit: &mut Edit<'_>, id: Id<JointRec>, f: impl FnOnce(&mut JointRec)) -> Result<(), Refusal> {
    let mut joints = edit.joints();
    let record = joints.get_mut(id).ok_or_else(|| Refusal::gone(AnyId::Joint(id)))?;
    f(record);
    Ok(())
}

/// Decides the side of every joint of `ids` again from where the bodies are seen now, after taking the arrangement
/// of the ones held as built again when `arrangement` says so. An arrangement whose frames are not known yet (a
/// connector on geometry changed in the same step) is kept as it was.
fn decide_again(
    edit: &mut Edit<'_>,
    ctx: &ApplyCtx<'_>,
    ids: &[Id<JointRec>],
    arrangement: Arrangement,
) -> Result<(), Refusal> {
    let base = Arc::clone(&edit.base().doc);
    let evaluation = Arc::clone(&edit.base().evaluation);
    for id in ids {
        let view = edit.view().as_view();
        let reading = SideReading { view, base: base.view(), facts: ctx.facts, evaluation: &evaluation };
        let record = joint(view, *id)?;
        let ends = Ends { first: record.first, second: record.second };
        let hold = match (record.hold, arrangement) {
            (JointHold::AsBuilt { .. }, Arrangement::Retaken) => reading.as_built_now(ends).unwrap_or(record.hold),
            (JointHold::AsBuilt { .. } | JointHold::Align, Arrangement::Retaken | Arrangement::Kept) => record.hold,
        };
        let side = reading.side(ends, &hold);
        write(edit, *id, |j| {
            j.hold = hold;
            j.side = side;
        })?;
    }
    Ok(())
}

/// Changes what a connector stands on through `f`, and takes again the arrangement and the side of every joint
/// standing on it.
fn reshape(
    edit: &mut Edit<'_>,
    ctx: &ApplyCtx<'_>,
    id: Id<ConnectorRec>,
    f: impl FnOnce(&mut ConnectorRec),
) -> Result<Applied, Refusal> {
    {
        let mut connectors = edit.connectors();
        let record = connectors.get_mut(id).ok_or_else(|| Refusal::gone(AnyId::Connector(id)))?;
        f(record);
    }
    let users: Vec<Id<JointRec>> =
        edit.view().joints().iter().filter(|j| j.first == id || j.second == id).map(|j| j.id).collect();
    decide_again(edit, ctx, &users, Arrangement::Retaken)?;
    Ok(Applied::in_place())
}

/// Makes a connector on its own, with the life the request gives it.
pub(super) fn add_connector(edit: &mut Edit<'_>, new: &NewConnector) -> Result<Applied, Refusal> {
    let id = insert_connector(edit, new)?;
    Ok(Applied::made(AnyId::Connector(id)))
}

/// Why a connector may not be changed: it is gone, or what it would stand on is refused.
pub(super) fn check_change_connector(view: DocView<'_>, change: &ChangeConnector) -> Result<(), Refusal> {
    let owner = connector(view, change.connector)?.owner;
    match &change.change {
        ConnectorChange::Anchor(on) => {
            anchor(view, owner, on)?;
            // a connector a joint stands on, moved over to a part moving inside its owner, would drift the same as a
            // joint's end made there; one only mates stand on is taken, as released
            let joined = view.standing_on(change.connector).iter().any(|holder| matches!(holder, AnyId::Joint(_)));
            if joined { on_still_geometry(view, owner, on) } else { Ok(()) }
        }
        ConnectorChange::Secondary(along) => secondary(view, owner, along),
        ConnectorChange::Point(_) | ConnectorChange::Facing(_) => Ok(()),
    }
}

/// Changes a connector, and takes again the arrangement and the side of every joint standing on it.
pub(super) fn change_connector(
    edit: &mut Edit<'_>,
    ctx: &ApplyCtx<'_>,
    change: &ChangeConnector,
) -> Result<Applied, Refusal> {
    reshape(edit, ctx, change.connector, |c| match &change.change {
        ConnectorChange::Anchor(on) => c.anchor = on.clone(),
        ConnectorChange::Point(point) => c.point = *point,
        ConnectorChange::Facing(facing) => c.facing = *facing,
        ConnectorChange::Secondary(along) => c.secondary = along.clone(),
    })
}

/// Why a connector may not be deleted: it is gone, or joints or mates stand on it. Deleting the anchor a joint rests
/// on would break that joint behind the person's back; the users are the answer to why the delete is refused.
pub(super) fn check_delete_connector(view: DocView<'_>, id: Id<ConnectorRec>) -> Result<(), Refusal> {
    connector(view, id)?;
    // the connector is refused with how many rules hold it and what to do first: it is never taken along with them
    let users = view.standing_on(id);
    if users.is_empty() {
        return Ok(());
    }
    let held = Phrase::new(key!("j-conn-in-use")).with("n", Arg::count(users.len()));
    Err(at_record(held, AnyId::Connector(id)))
}
