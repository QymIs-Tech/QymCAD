//! The component tree: new parts and assemblies, clones, moves into another assembly, the order among siblings,
//! groups, placements typed or pulled, grounding, visibility, names, and a part mirrored into a new part.
//!
//! The tree's own guard ([`qymcad_doc::ComponentEdit`]) keeps one root, no loop and no component inside a part; the
//! checks here say the same refusals before anything is written, so the field, the pick and Apply refuse alike. A
//! component moved into another assembly or grouped keeps the place it is seen at in the world; a clone stands beside
//! its original, clear of other bodies.

use qymcad_doc::Nest;
use qymcad_doc::apart::apart_by;
use std::collections::BTreeSet;

use qymcad_doc::{
    AnyId, AxisOnBody, BodyRef, BodySlot, CompPatternAxis, CompPatternLayout, CompPatternRec, CompRow, ComponentKind,
    ComponentMove, ComponentRec, ConnectorAnchor, ConnectorFacing, ConnectorRec, ContextVisibility, DocView, Edit,
    FeatureKind, Grafted, Grounding, Id, InstanceFeature, MateKind, MirrorPartFeature, Name, NameKind, NameTable, Node,
    NodePlace, NodeState, Origin, Refusal, RefusalPlace, SecondaryAxis, StructureRefusal, TangentMate, TangentSurface,
    Value, ValueInput, Visibility, WidthMate, XyzValues, clone_subtree, graft,
};
use qymcad_math::{Angle, Frame3, Placement, Plane, Point3, Unit3, Vec3, tol};
use qymcad_phrase::{Arg, Phrase, key};

use super::{at_record, kept_in, seen_world, whole};
use crate::naming::auto_name;
use crate::{
    AnchorAsk, Applied, ApplyCtx, CloneComponent, DerivedFacts, GroupInto, MirrorPartSpec, NewComponent,
    PlaceComponent, PullMechanism, RenameRec, ReorderComponent, Reparent, SetGrounding, SetVisibility, SiblingPlace,
    VisibilityTarget,
};

mod cloned;
mod matched;
mod mirror;
pub(super) use matched::{Pair, copy_guard, match_source, not_inside_one_copy};
pub use mirror::{MirrorImage, mirror_image};
pub(super) use mirror::{Unlaid, check_mirror, match_mirror, mirror, mirror_pairs, parts_with_body};

/// Where a copy of a component goes: what it copies, the assembly it stands in, its name, its place among the
/// assembly's children and where it stands there.
pub(in crate::assembly) struct CopyAt {
    /// The component copied.
    pub(in crate::assembly) source: Id<ComponentRec>,
    /// The assembly the copy stands in.
    pub(in crate::assembly) into: Id<ComponentRec>,
    /// Its name.
    pub(in crate::assembly) name: Name,
    /// Its place among the children of `into`.
    pub(in crate::assembly) order: u32,
    /// Where it stands in `into`.
    pub(in crate::assembly) placement: Placement,
}

/// THE COPY OF A COMPONENT OF ITS OWN: its subtree copied with its sketches and features ([`clone_subtree`]) into
/// `at.into`, named, ordered and placed - what a pattern of parts of their own lays, and a mirror of a part of its
/// own copies before reflecting it. `names` are the names of the last rebuild the copy's references carry.
///
/// # Errors
///
/// The refusals of the copy and of its graft.
pub(in crate::assembly) fn part_copied(edit: &mut Edit<'_>, names: &NameTable, at: CopyAt) -> Result<Grafted, Refusal> {
    let piece = clone_subtree(&edit.view().as_view(), at.source, names, &edit.base().evaluation)?;
    let grafted = graft(edit, piece, at.into, Origin::ThisDocument)?;
    let mut components = edit.components();
    components.set_name(grafted.root, at.name)?;
    components.set_order(grafted.root, at.order)?;
    components.set_placement(grafted.root, at.placement)?;
    Ok(grafted)
}

/// THE NAME OF A COPY OF A COMPONENT - of a pattern, of a mirror: a source the person named gives its copies its name
/// numbered from 2 - "Fender 2",
/// "Fender 3" - each the first number no component of the document reads; a source of the program's own name gives
/// its copies the program's next name of their kind.
pub(in crate::assembly) fn copy_name(view: DocView<'_>, source: &ComponentRec) -> Name {
    let Name::Given(text) = &source.name else {
        return auto_name(
            view,
            if source.kind == ComponentKind::Assembly { NameKind::Assembly } else { NameKind::Part },
        );
    };
    let taken: BTreeSet<&str> = view
        .components()
        .store()
        .iter()
        .filter_map(|component| match &component.name {
            Name::Given(given) => Some(given.as_str()),
            Name::Auto(_) => None,
        })
        .collect();
    Name::Given(apart_by(text, &|name| taken.contains(name), &|k| format!("{text} {k}")))
}

/// The component, or the refusal that it is gone.
pub(super) fn component(view: DocView<'_>, id: Id<ComponentRec>) -> Result<&ComponentRec, Refusal> {
    view.component(id).ok_or_else(|| Refusal::gone(AnyId::Component(id)))
}

/// The component, unless it is gone or the root: the root is not moved, deleted, grouped or reparented.
pub(super) fn movable(view: DocView<'_>, id: Id<ComponentRec>) -> Result<&ComponentRec, Refusal> {
    let record = component(view, id)?;
    match record.parent {
        Some(_) => Ok(record),
        None => Err(Refusal::structure(StructureRefusal::Root, AnyId::Component(id))),
    }
}

/// The component, unless it is gone or a part: components stand only in assemblies.
pub(super) fn assembly(view: DocView<'_>, id: Id<ComponentRec>) -> Result<&ComponentRec, Refusal> {
    let record = component(view, id)?;
    match record.kind {
        ComponentKind::Assembly => Ok(record),
        ComponentKind::Part => Err(Refusal::structure(StructureRefusal::PartTarget, AnyId::Component(id))),
    }
}

/// Refuses a placement with a number that is not finite: it would put the component nowhere.
fn finite(placement: Placement, at: Id<ComponentRec>) -> Result<(), Refusal> {
    if placement.rows().values.iter().all(|v| v.is_finite()) {
        Ok(())
    } else {
        Err(at_record(Phrase::new(key!("component-placement-not-finite")), AnyId::Component(at)))
    }
}

/// The place after the last component standing in `parent`.
fn next_order(view: DocView<'_>, parent: Id<ComponentRec>) -> u32 {
    view.components().children(parent).map(|c| c.order).max().map_or(0, |last| last.saturating_add(1))
}

/// Why a new part or assembly may not stand where it is asked.
pub(super) fn check_new(view: DocView<'_>, new: &NewComponent) -> Result<(), Refusal> {
    assembly(view, new.parent)?;
    finite(new.placement, new.parent)
}

/// Makes a part or an assembly in its parent, after its siblings.
pub(super) fn new_component(edit: &mut Edit<'_>, new: &NewComponent, kind: ComponentKind) -> Result<Applied, Refusal> {
    let view = edit.view().as_view();
    let named = match kind {
        ComponentKind::Part => NameKind::Part,
        ComponentKind::Assembly => NameKind::Assembly,
    };
    let name = auto_name(view, named);
    let order = next_order(view, new.parent);
    let record = ComponentRec {
        id: edit.new_id(),
        name,
        kind,
        parent: Some(new.parent),
        order,
        placement: new.placement,
        visibility: Visibility::Shown,
        grounding: Grounding::Free,
        context_hidden: qymcad_doc::HiddenInContext::default(),
    };
    let id = edit.components().insert(record)?;
    Ok(Applied::made(AnyId::Component(id)))
}

/// The part a clone of `part` repeats: the part it repeats itself when it is a clone, so a clone of a clone repeats the
/// original, as the released clone did.
fn clone_origin(view: DocView<'_>, part: Id<ComponentRec>) -> Id<ComponentRec> {
    match view.timeline().instance_of(part).map(|node| &node.kind) {
        Some(FeatureKind::Instance(instance)) => instance.source,
        Some(_) | None => part,
    }
}

/// Why a component may not be cloned into an assembly: only a part is cloned, and only into an assembly.
pub(super) fn check_clone(view: DocView<'_>, clone: CloneComponent) -> Result<(), Refusal> {
    let source = movable(view, clone.source)?;
    if source.kind == ComponentKind::Assembly {
        return Err(at_record(Phrase::new(key!("component-clone-part-only")), AnyId::Component(clone.source)));
    }
    assembly(view, clone.into).map(drop)
}

/// A CLONE OF A PART: the same part once more, not a copy of it, as the released "Make a clone" made it. A new part in
/// the assembly with one node repeating the original's body ([`InstanceFeature`]), so an edit of the original rebuilds
/// it, while it stands, moves and is mated as a part of its own; a clone of a clone repeats the original
/// ([`clone_origin`]). It stands beside the original, clear of other bodies
/// ([`crate::DerivedFacts::free_place_beside`]), taken into the frame of the assembly. Reported behaviour: a clone
/// stood exactly where its original stood, and a click on it took the original. A made name gets a made name of its
/// own; a typed name is kept.
pub(super) fn clone(edit: &mut Edit<'_>, ctx: &ApplyCtx<'_>, clone: CloneComponent) -> Result<Applied, Refusal> {
    let view = edit.view().as_view();
    let name = match &component(view, clone.source)?.name {
        Name::Auto(made) => auto_name(view, made.kind),
        given @ Name::Given(_) => given.clone(),
    };
    let origin = clone_origin(view, clone.source);
    let world = seen_world(view, ctx.facts, AnyId::Component(clone.source))?;
    let frame = seen_world(view, ctx.facts, AnyId::Component(clone.into))?;
    let placement = world.then(ctx.facts.free_place_beside(clone.source, &[])).then(frame.inverse());
    finite(placement, clone.source)?;
    let order = next_order(view, clone.into);
    let at = CopyAt { source: origin, into: clone.into, name, order, placement };
    // the part alone is what the clone made for the selection, as the released menu selected the clone's row
    Ok(Applied::made(AnyId::Component(clone_part(edit, at)?.part)))
}

/// THE PART THAT REPEATS ANOTHER: a new part at `at` with one node repeating the body of `at.source`
/// ([`InstanceFeature`]), so an edit of the source rebuilds it: a clone made from the menu, a part of a clone of a
/// sub-assembly.
fn clone_part(edit: &mut Edit<'_>, at: CopyAt) -> Result<Cloned, Refusal> {
    let kind = FeatureKind::Instance(InstanceFeature { source: at.source });
    let node_name = crate::feature::node_name(edit.view().as_view(), &kind);
    let part = ComponentRec {
        id: edit.new_id(),
        name: at.name,
        kind: ComponentKind::Part,
        parent: Some(at.into),
        order: at.order,
        placement: at.placement,
        visibility: Visibility::Shown,
        grounding: Grounding::Free,
        context_hidden: qymcad_doc::HiddenInContext::default(),
    };
    let part = edit.components().insert(part)?;
    let node = Node { id: edit.new_id(), name: node_name, kind, part, state: NodeState::Active, dropped: Vec::new() };
    let node = edit.timeline().insert(node, NodePlace::AtBar)?;
    Ok(Cloned { part, node })
}

/// A part repeating another, and the node that repeats its body.
#[derive(Clone, Copy)]
struct Cloned {
    part: Id<ComponentRec>,
    node: Id<Node>,
}

/// THE CLONE OF A SUB-ASSEMBLY: a new assembly at `at`, matched to its source from nothing
/// ([`matched::match_source`]) - each sub-assembly again an assembly, each part that builds a body a clone of it
/// ([`clone_part`], of the part it repeats when it is a clone itself) standing where it stands in the source, the
/// joints, mates and connectors between the parts and the patterns over them laid again - so an edit of a part of the
/// source rebuilds its clone in every copy, and the next runs keep it matching the source. Reported behaviour: a
/// pattern of a sub-assembly could not make clones of it, and its clones lost its joints and its patterns.
pub(in crate::assembly) fn assembly_cloned(
    edit: &mut Edit<'_>,
    at: CopyAt,
    facts: &dyn DerivedFacts,
) -> Result<Id<ComponentRec>, Refusal> {
    let source = movable(edit.view().as_view(), at.source)?.clone();
    let named = ComponentRec { name: at.name, order: at.order, placement: at.placement, ..source };
    let copy = matched::assembly_of(edit, &named, at.into)?;
    let _matched = match_source(edit, Pair { source: at.source, copy }, facts)?;
    Ok(copy)
}

/// Why a component may not move into another assembly: it is gone or the root, the target is gone or a part, the
/// target stands inside the component (a loop), or the component already stands there.
pub(super) fn check_reparent(view: DocView<'_>, reparent: Reparent) -> Result<(), Refusal> {
    let moved = movable(view, reparent.component)?;
    assembly(view, reparent.into)?;
    if view.components().within(Nest { inner: reparent.into, outer: reparent.component }) {
        return Err(Refusal::structure(StructureRefusal::Cycle, AnyId::Component(reparent.component)));
    }
    if moved.parent == Some(reparent.into) {
        return Err(at_record(Phrase::new(key!("component-already-there")), AnyId::Component(reparent.component)));
    }
    Ok(())
}

/// Moves a component into another assembly, after its new siblings, where it is seen in the world.
pub(super) fn reparent(edit: &mut Edit<'_>, ctx: &ApplyCtx<'_>, reparent: Reparent) -> Result<Applied, Refusal> {
    let change = ComponentMove { component: reparent.component, into: reparent.into };
    let view = edit.view().as_view();
    let placement = kept_in(view, ctx.facts, change)?;
    let order = next_order(view, reparent.into);
    let mut components = edit.components();
    components.reparent(change)?;
    components.set_placement(reparent.component, placement)?;
    components.set_order(reparent.component, order)?;
    Ok(Applied::in_place())
}

/// Why a component may not move among its siblings: it is gone or the root, or the sibling named is gone, is the
/// component itself, or stands in another assembly.
pub(super) fn check_reorder(view: DocView<'_>, reorder: ReorderComponent) -> Result<(), Refusal> {
    let moved = movable(view, reorder.component)?;
    match reorder.place {
        SiblingPlace::First => Ok(()),
        SiblingPlace::After(sibling) => {
            let other = component(view, sibling)?;
            if sibling == reorder.component {
                Err(at_record(Phrase::new(key!("component-after-itself")), AnyId::Component(sibling)))
            } else if other.parent == moved.parent {
                Ok(())
            } else {
                Err(at_record(Phrase::new(key!("component-not-sibling")), AnyId::Component(sibling)))
            }
        }
    }
}

/// Puts a component first among its siblings or right after one, numbering the siblings again from 0.
pub(super) fn reorder(edit: &mut Edit<'_>, reorder: ReorderComponent) -> Result<Applied, Refusal> {
    let view = edit.view().as_view();
    let parent = movable(view, reorder.component)?.parent;
    let mut order: Vec<Id<ComponentRec>> = parent
        .map(|p| view.components().children(p).map(|c| c.id).filter(|c| *c != reorder.component).collect())
        .unwrap_or_default();
    let at = match reorder.place {
        SiblingPlace::First => 0,
        SiblingPlace::After(sibling) => order.iter().position(|c| *c == sibling).map_or(order.len(), |i| i + 1),
    };
    order.insert(at, reorder.component);
    renumber(edit, &order)?;
    Ok(Applied::in_place())
}

/// Gives the components their places in the order listed.
fn renumber(edit: &mut Edit<'_>, order: &[Id<ComponentRec>]) -> Result<(), Refusal> {
    let mut components = edit.components();
    for (place, id) in order.iter().enumerate() {
        let place = qymcad_value::count32(place);
        if components.tree().get(*id).is_some_and(|c| c.order != place) {
            components.set_order(*id, place)?;
        }
    }
    Ok(())
}

/// Why components may not be grouped: fewer than two, one gone or the root, or they stand in different assemblies.
pub(super) fn check_group(view: DocView<'_>, group: &GroupInto) -> Result<(), Refusal> {
    let members: BTreeSet<Id<ComponentRec>> = group.members.iter().copied().collect();
    if members.len() < 2 {
        return Err(whole(Phrase::new(key!("group-too-few"))));
    }
    let mut parents = BTreeSet::new();
    for member in &members {
        parents.insert(movable(view, *member)?.parent);
    }
    if parents.len() > 1 {
        return Err(whole(Phrase::new(key!("group-parents-differ"))));
    }
    Ok(())
}

/// Makes a subassembly in the members' assembly, where the first of them stood among its siblings, and moves the
/// members into it. The subassembly stands at the identity, so nothing inside it moves in the world.
pub(super) fn group(edit: &mut Edit<'_>, group: &GroupInto) -> Result<Applied, Refusal> {
    let view = edit.view().as_view();
    let mut found: Vec<&ComponentRec> = Vec::new();
    for id in &group.members {
        let member = movable(view, *id)?;
        if !found.iter().any(|m| m.id == member.id) {
            found.push(member);
        }
    }
    found.sort_by(|a, b| a.order.cmp(&b.order).then(a.id.cmp(&b.id)));
    let first = found.first().ok_or_else(|| whole(Phrase::new(key!("group-too-few"))))?;
    let parent = first.parent.ok_or_else(|| Refusal::structure(StructureRefusal::Root, AnyId::Component(first.id)))?;
    let order = first.order;
    let name = group.name.clone();
    let members: Vec<Id<ComponentRec>> = found.iter().map(|m| m.id).collect();
    let record = ComponentRec {
        id: edit.new_id(),
        name,
        kind: ComponentKind::Assembly,
        parent: Some(parent),
        order,
        placement: Placement::IDENTITY,
        visibility: Visibility::Shown,
        grounding: Grounding::Free,
        context_hidden: qymcad_doc::HiddenInContext::default(),
    };
    let made = edit.components().insert(record)?;
    for member in &members {
        edit.components().reparent(ComponentMove { component: *member, into: made })?;
    }
    renumber(edit, &members)?;
    Ok(Applied::made(AnyId::Component(made)))
}

/// Why a component may not be placed: it is gone or the root, or the placement is not finite.
pub(super) fn check_place(view: DocView<'_>, place: &PlaceComponent) -> Result<(), Refusal> {
    movable(view, place.component)?;
    finite(place.placement, place.component)
}

/// Writes where a component stands in its parent.
pub(super) fn place(edit: &mut Edit<'_>, place: &PlaceComponent) -> Result<Applied, Refusal> {
    edit.components().set_placement(place.component, place.placement)?;
    Ok(Applied::in_place())
}

/// Why a component may not be fixed or freed: it is gone, or it is the root, which is the frame everything else
/// stands in and is never free.
pub(super) fn check_ground(view: DocView<'_>, ground: SetGrounding) -> Result<(), Refusal> {
    match ground.grounding {
        Grounding::Grounded => component(view, ground.component).map(drop),
        Grounding::Free => movable(view, ground.component).map(drop),
    }
}

/// Fixes or frees a component.
pub(super) fn ground(edit: &mut Edit<'_>, ground: SetGrounding) -> Result<Applied, Refusal> {
    edit.components().set_grounding(ground.component, ground.grounding)?;
    Ok(Applied::in_place())
}

/// Why a component or a body may not be shown or hidden: it is gone (a body with the node that makes it).
pub(super) fn check_visibility(view: DocView<'_>, visibility: SetVisibility) -> Result<(), Refusal> {
    match visibility.target {
        VisibilityTarget::One(id) => component(view, id).map(drop),
        VisibilityTarget::All => Ok(()),
        VisibilityTarget::Body(body) => {
            view.node(body.node).map(drop).ok_or_else(|| Refusal::gone(AnyId::Node(body.node)))
        }
        VisibilityTarget::InContext { part, other } => {
            around(view, ContextVisibility { part, other, visibility: visibility.visibility })
        }
    }
}

/// Why the component `other` asked may not be shown or hidden around `part` worked in context: either is gone, or
/// `part` is no part, or `other` is neither a component of the assembly `part` stands in beside it nor one brought into
/// its context - the components the tree lists around it.
fn around(view: DocView<'_>, asked: ContextVisibility) -> Result<(), Refusal> {
    let ContextVisibility { part, other, visibility: _ } = asked;
    component(view, part)?;
    component(view, other)?;
    // a component the tree lists around the part ([`qymcad_doc::ComponentTree::around`])
    if view.components().around(part).iter().any(|around| around.listed == other) {
        return Ok(());
    }
    let phrase = Phrase::new(key!("op-refused-not-around"));
    Err(crate::operation::said(phrase, RefusalPlace::Record(AnyId::Component(other))))
}

/// Shows or hides one component, every component, one body, or one component around a part worked in context.
pub(super) fn visibility(edit: &mut Edit<'_>, visibility: SetVisibility) -> Result<Applied, Refusal> {
    let ids: Vec<Id<ComponentRec>> = match visibility.target {
        VisibilityTarget::One(id) => vec![id],
        VisibilityTarget::All => edit.view().components().store().ids().collect(),
        VisibilityTarget::Body(body) => {
            if edit.view().body_marks().visibility(body) != visibility.visibility {
                edit.body_marks().set_visibility(body, visibility.visibility);
            }
            return Ok(Applied::in_place());
        }
        VisibilityTarget::InContext { part, other } => {
            let change = ContextVisibility { part, other, visibility: visibility.visibility };
            edit.components().set_context_visibility(change)?;
            return Ok(Applied::in_place());
        }
    };
    let mut components = edit.components();
    for id in ids {
        if components.tree().get(id).is_some_and(|c| c.visibility != visibility.visibility) {
            components.set_visibility(id, visibility.visibility)?;
        }
    }
    Ok(Applied::in_place())
}

/// Why a component may not be renamed: it is gone, the name typed is blank, or another component of its assembly
/// shows it already.
pub(super) fn check_rename(view: DocView<'_>, rename: &RenameRec<ComponentRec>) -> Result<(), Refusal> {
    component(view, rename.id)?;
    match &rename.name {
        Name::Given(text) if text.trim().is_empty() => {
            Err(at_record(Phrase::new(key!("name-empty")), AnyId::Component(rename.id)))
        }
        Name::Given(text) if rename.beside.iter().any(|shown| shown == text.trim()) => Err(at_record(
            Phrase::new(key!("name-taken-here")).with("name", Arg::Text(text.trim().to_owned())),
            AnyId::Component(rename.id),
        )),
        Name::Given(_) | Name::Auto(_) => Ok(()),
    }
}

/// Renames a component.
pub(super) fn rename(edit: &mut Edit<'_>, rename: &RenameRec<ComponentRec>) -> Result<Applied, Refusal> {
    edit.components().set_name(rename.id, rename.name.clone())?;
    Ok(Applied::in_place())
}

/// Why the end of a pull may not be written: nothing moved, a component is gone, the root, named twice, or placed at
/// a number that is not finite.
pub(super) fn check_pull(view: DocView<'_>, pull: &PullMechanism) -> Result<(), Refusal> {
    if pull.poses.is_empty() {
        return Err(whole(Phrase::new(key!("pull-nothing-moved"))));
    }
    let mut met = BTreeSet::new();
    for pose in &pull.poses {
        movable(view, pose.component)?;
        finite(pose.placement, pose.component)?;
        if !met.insert(pose.component) {
            return Err(at_record(Phrase::new(key!("pull-component-twice")), AnyId::Component(pose.component)));
        }
    }
    Ok(())
}

/// EVERY COMPONENT WRITTEN WHERE THE LAST SOLVE LEFT IT, in the step that lets a drive or a relation go: the solve
/// returns a freedom nothing drives to the placement the document holds, and a part let go jumped back where it was
/// made (a revolute at 30 let go put the origin of its block from (-41.8, -38.0) back at (-60, 0); a gear deleted put
/// its driven wheel back at 0). One pull of every component the solve stands elsewhere than the document holds; `None`
/// when none does.
#[must_use]
pub fn stay_where_solved(doc: DocView<'_>, facts: &dyn DerivedFacts) -> Option<PullMechanism> {
    let poses: Vec<crate::PlacedComponent> = doc
        .components()
        .store()
        .iter()
        .filter_map(|component| {
            let solved = facts.solved_placement(component.id)?;
            let moved = !solved.same_as(component.placement, tol::SAME_POINT);
            moved.then_some(crate::PlacedComponent { component: component.id, placement: solved })
        })
        .collect();
    (!poses.is_empty()).then_some(PullMechanism { poses })
}

/// Writes the poses a pull ended at as the components' placements: the gesture lands as one step.
pub(super) fn pull(edit: &mut Edit<'_>, pull: &PullMechanism) -> Result<Applied, Refusal> {
    let mut components = edit.components();
    for pose in &pull.poses {
        components.set_placement(pose.component, pose.placement)?;
    }
    Ok(Applied::in_place())
}
