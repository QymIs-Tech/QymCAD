//! THE REQUESTS OF A ROW OF THE TREE: the request that renames the record a row shows, the request that deletes the
//! records of the rows picked, and the request a row dropped on another makes. The one job owned here is which request
//! of which family a record of the tree is changed by, so the tree, its menu and its keys never pick a family each.
//!
//! Sketches dropped in the middle of a component's row go into that component.
//!
//! A drop is told apart by its zone on the target row: at the edges the rows dragged stand before or after it among
//! its siblings; in the middle they go into it when it is an assembly, and gather with it into a new subassembly when
//! it is a part (nothing goes inside a part; two things are joined only by a common parent). Nodes of the timeline
//! stand before or after another node; nothing goes into a node.

use qymcad_doc::Nest;
use std::collections::BTreeSet;

use qymcad_doc::{
    AnyId, BasePlane, BodyRef, ComponentKind, ComponentRec, DocView, FeatureKind, Id, ItemRef, Name, Node, NodePlace,
    SketchPlane, SketchRec, Visibility, display_name,
};
use qymcad_phrase::DisplayName;

use crate::{
    AssemblyOp, Batch, BatchStep, Cascade, ClipHow, DeleteComponent, DeleteNode, DeleteSketch, DocOp, FaceRef,
    FeatureOp, FreeContourOp, FreeDelete, GroupInto, OpRequest, PasteOp, PasteSketch, RenameBody, RenameRec, Reorder,
    ReorderComponent, Reparent, ReplaceSeat, SetVisibility, SiblingPlace, SketchOp, SketchSeat, StepDoes, TimelineOp,
    VisibilityTarget,
};

/// How the window names a record it shows: a typed name as typed, a made one in the person's words.
pub type ShownName<'a> = dyn Fn(&DisplayName) -> String + 'a;

/// THE REQUEST THAT RENAMES what a row of the tree shows: a component, a sketch, a node of the timeline (a datum among
/// them). The node of a sketch and the sketch are renamed together, as one step, so the timeline and the sketch never
/// go by two names. A component and a sketch carry the names `shown` gives the records beside them
/// ([`qymcad_doc::apart::beside`]), the window's words, so a name that reads as one of them is refused. `None` for a
/// record a row of the tree does not name.
#[must_use]
pub fn rename_request(view: DocView<'_>, id: AnyId, name: Name, shown: &ShownName<'_>) -> Option<OpRequest> {
    let beside = |of: AnyId| -> Vec<String> {
        qymcad_doc::apart::beside(view, of).into_iter().map(|other| shown(&display_name(&view, other))).collect()
    };
    match id {
        AnyId::Component(component) => {
            let rename = RenameRec { id: component, name, beside: beside(id) };
            Some(OpRequest::Assembly(AssemblyOp::Rename(rename)))
        }
        AnyId::Sketch(sketch) => {
            Some(OpRequest::Sketch(SketchOp::Rename(RenameRec { id: sketch, name, beside: beside(id) })))
        }
        AnyId::Node(node) => {
            let own =
                OpRequest::Timeline(TimelineOp::Rename(RenameRec { id: node, name: name.clone(), beside: Vec::new() }));
            if let FeatureKind::Sketch(sketch) = view.node(node)?.kind {
                let rename = RenameRec { id: sketch, name, beside: beside(AnyId::Sketch(sketch)) };
                let sketch = OpRequest::Sketch(SketchOp::Rename(rename));
                one_step(vec![own, sketch])
            } else {
                Some(own)
            }
        }
        AnyId::Param(_)
        | AnyId::SketchPoint(_)
        | AnyId::Entity(_)
        | AnyId::Constraint(_)
        | AnyId::Figure(_)
        | AnyId::Pattern(_)
        | AnyId::Text(_)
        | AnyId::Note(_)
        | AnyId::Projection(_)
        | AnyId::Offset(_)
        | AnyId::Contour(_)
        | AnyId::Plane(_)
        | AnyId::Point(_)
        | AnyId::Axis(_)
        | AnyId::Connector(_)
        | AnyId::Joint(_)
        | AnyId::Mate(_)
        | AnyId::Relation(_)
        | AnyId::CompPattern(_)
        | AnyId::ExternalRef(_)
        | AnyId::Source(_)
        | AnyId::FreeContour(_) => None,
    }
}

/// THE REQUEST THAT DELETES the records of the rows picked, each by the delete of its own family, as one step: a
/// component, a sketch (by its node or itself), a node, a joint, a mate, a relation, a connector, a pattern of
/// components, a free contour, a datum plane, axis or point (by the node that holds it); and a piece of a split
/// ([`FeatureOp::DeleteBody`]). A body of a part goes by the node `qymcad_tree::deletion` names for it. `None` when
/// none of them is deleted from the tree.
///
/// A copy of a pattern of components is not deleted on its own: the pattern places and shapes it, and a copy deleted
/// alone grows back at the next settle of the pattern. The whole pattern goes instead; the source of a pattern goes
/// with its pattern.
#[must_use]
pub fn delete_request(view: DocView<'_>, items: &[ItemRef], dependents: Cascade) -> Option<OpRequest> {
    let mut requests: Vec<OpRequest> = Vec::new();
    for item in items {
        match *item {
            ItemRef::Body(body) => add_once(&mut requests, OpRequest::Feature(FeatureOp::DeleteBody(body))),
            // what a workbench lays is taken out by an operation of its own section, never by a delete of the CAD
            ItemRef::Laid(_) => {}
            ItemRef::Record(id) => {
                if let Some(request) = record_delete(view, id, dependents, &mut requests) {
                    add_once(&mut requests, request);
                }
            }
        }
    }
    one_step(requests)
}

/// `request` added to `requests` where they do not hold it yet.
fn add_once(requests: &mut Vec<OpRequest>, request: OpRequest) {
    if !requests.contains(&request) {
        requests.push(request);
    }
}

/// The delete of one record by its family; `None` for one the tree does not delete. A component in a pattern adds
/// the pattern's delete to `requests` first.
fn record_delete(
    view: DocView<'_>,
    id: AnyId,
    dependents: Cascade,
    requests: &mut Vec<OpRequest>,
) -> Option<OpRequest> {
    match id {
        AnyId::Component(component) => component_delete(view, component, dependents, requests),
        AnyId::Sketch(sketch) => Some(OpRequest::Sketch(SketchOp::DeleteSketch(DeleteSketch { sketch, dependents }))),
        AnyId::Node(node) => node_delete(view, node, dependents),
        AnyId::Joint(joint) => Some(OpRequest::Assembly(AssemblyOp::DeleteJoint(joint))),
        AnyId::Mate(mate) => Some(OpRequest::Assembly(AssemblyOp::DeleteMate(mate))),
        AnyId::Relation(relation) => Some(OpRequest::Assembly(AssemblyOp::DeleteRelation(relation))),
        AnyId::Connector(connector) => Some(OpRequest::Assembly(AssemblyOp::DeleteConnector(connector))),
        AnyId::CompPattern(pattern) => Some(OpRequest::Assembly(AssemblyOp::DeletePattern(pattern))),
        AnyId::FreeContour(contour) => {
            Some(OpRequest::Doc(DocOp::Contour(FreeContourOp::Delete(FreeDelete { contours: vec![contour] }))))
        }
        // a datum selected in the view goes with the node that holds it, as its row of the tree does
        AnyId::Plane(_) | AnyId::Point(_) | AnyId::Axis(_) => qymcad_doc::node_holding(view, id)
            .map(|holder| OpRequest::Timeline(TimelineOp::Delete(DeleteNode { node: holder.id, dependents }))),
        AnyId::Param(_)
        | AnyId::SketchPoint(_)
        | AnyId::Entity(_)
        | AnyId::Constraint(_)
        | AnyId::Figure(_)
        | AnyId::Pattern(_)
        | AnyId::Text(_)
        | AnyId::Note(_)
        | AnyId::Projection(_)
        | AnyId::Offset(_)
        | AnyId::Contour(_)
        | AnyId::ExternalRef(_)
        | AnyId::Source(_) => None,
    }
}

/// The delete of a component: the pattern it is in goes instead (added to `requests`), and the component with it
/// only where it is that pattern's source.
fn component_delete(
    view: DocView<'_>,
    component: Id<ComponentRec>,
    dependents: Cascade,
    requests: &mut Vec<OpRequest>,
) -> Option<OpRequest> {
    let delete = OpRequest::Assembly(AssemblyOp::Delete(DeleteComponent { component, dependents }));
    match view.comp_patterns().iter().find(|p| p.source == component || p.copies.contains(&component)) {
        Some(pattern) => {
            add_once(requests, OpRequest::Assembly(AssemblyOp::DeletePattern(pattern.id)));
            (pattern.source == component).then_some(delete)
        }
        None => Some(delete),
    }
}

/// The delete of a node: of its sketch where it is the node of a sketch.
fn node_delete(view: DocView<'_>, node: Id<Node>, dependents: Cascade) -> Option<OpRequest> {
    view.node(node).map(|record| {
        if let FeatureKind::Sketch(sketch) = record.kind {
            OpRequest::Sketch(SketchOp::DeleteSketch(DeleteSketch { sketch, dependents }))
        } else {
            OpRequest::Timeline(TimelineOp::Delete(DeleteNode { node, dependents }))
        }
    })
}

/// WHAT A DELETE OF `ids` TAKES BEYOND THEM when what is built on them goes too: every record the delete with its
/// dependents takes and the delete alone leaves, by the one delete policy - the list the question before a delete
/// names, so the question names exactly what the tick takes.
#[must_use]
pub fn built_on(view: DocView<'_>, ids: &[AnyId]) -> BTreeSet<AnyId> {
    let alone = crate::remove::deletion(view, ids, Cascade::Alone);
    crate::remove::deletion(view, ids, Cascade::WithDependents).into_iter().filter(|id| !alone.contains(id)).collect()
}

/// Where on the target row a drop lands.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DropZone {
    /// The top edge: before the target among its siblings.
    Before,
    /// The middle: into the target (an assembly), or gathered with it (a part).
    Onto,
    /// The bottom edge: after the target among its siblings.
    After,
}

impl DropZone {
    /// Every zone, for the tables that must cover them all.
    pub const ALL: [DropZone; 3] = [DropZone::Before, DropZone::Onto, DropZone::After];
}

/// A drop of rows of the tree on a row.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TreeDrop {
    /// The records of the rows carried: the row dragged, or the whole selection when the row dragged was in it.
    pub moving: Vec<AnyId>,
    /// The record of the row dropped on.
    pub target: AnyId,
    /// Where on it.
    pub zone: DropZone,
    /// The name a subassembly the drop makes takes: the words the window gives every such subassembly.
    pub group_name: Name,
}

/// THE REQUEST A DROP MAKES, as one step; `None` when it changes nothing (a row dropped on itself, a node dropped
/// into a node, a component dropped on a node, an assembly into its own child, a sketch or a datum dropped before or
/// after a node, or a node dropped on one: a sketch and a datum stand out of the history).
#[must_use]
pub fn drop_request(view: DocView<'_>, drop: &TreeDrop) -> Option<OpRequest> {
    match drop.target {
        AnyId::Component(target) => {
            let sketches: Vec<Id<SketchRec>> = drop
                .moving
                .iter()
                .filter_map(|id| if let AnyId::Sketch(sketch) = id { Some(*sketch) } else { None })
                .collect();
            if !sketches.is_empty() {
                return match drop.zone {
                    DropZone::Onto => move_sketches(view, &sketches, target, None),
                    DropZone::Before | DropZone::After => None,
                };
            }
            let moving: Vec<Id<ComponentRec>> = drop
                .moving
                .iter()
                .filter_map(|id| if let AnyId::Component(component) = id { Some(*component) } else { None })
                .filter(|component| *component != target && *component != view.root())
                .collect();
            drop_components(view, &moving, target, drop)
        }
        AnyId::Node(target) => drop_on_node(view, drop, target),
        AnyId::Param(_)
        | AnyId::Sketch(_)
        | AnyId::SketchPoint(_)
        | AnyId::Entity(_)
        | AnyId::Constraint(_)
        | AnyId::Figure(_)
        | AnyId::Pattern(_)
        | AnyId::Text(_)
        | AnyId::Note(_)
        | AnyId::Projection(_)
        | AnyId::Offset(_)
        | AnyId::Contour(_)
        | AnyId::Plane(_)
        | AnyId::Point(_)
        | AnyId::Axis(_)
        | AnyId::Connector(_)
        | AnyId::Joint(_)
        | AnyId::Mate(_)
        | AnyId::Relation(_)
        | AnyId::CompPattern(_)
        | AnyId::ExternalRef(_)
        | AnyId::Source(_)
        | AnyId::FreeContour(_) => None,
    }
}

/// SKETCHES DROPPED ON A COMPONENT go into it, as one step: each pasted into the component on the plane `onto` when
/// one is given, else on the plane it lies on (a face of a body of another component becomes a face read in context),
/// and taken out of where it was, alone, so what read it there turns red with its reason instead of going. A sketch
/// already in the component stays, put on `onto` when one is given.
fn move_sketches(
    view: DocView<'_>,
    sketches: &[Id<SketchRec>],
    into: Id<ComponentRec>,
    onto: Option<&SketchPlane>,
) -> Option<OpRequest> {
    view.component(into)?;
    let owner_of = |sketch: Id<SketchRec>| qymcad_doc::node_holding(view, AnyId::Sketch(sketch)).map(|n| n.part);
    let mut requests = Vec::new();
    for sketch in sketches {
        let Some(record) = view.sketch(*sketch) else { continue };
        if owner_of(*sketch) == Some(into) {
            requests.extend(onto.and_then(|plane| reseat_request(view, *sketch, plane)));
            continue;
        }
        let paste = laid_onto(view, record, into, onto);
        requests.push(OpRequest::Paste(PasteOp::SketchNode(Box::new(paste))));
        requests.push(OpRequest::Sketch(SketchOp::DeleteSketch(DeleteSketch {
            sketch: *sketch,
            dependents: Cascade::Alone,
        })));
    }
    one_step(requests)
}

/// Where a sketch pasted lands: the component it goes into and, when a plane or a face was picked at the paste, the
/// plane it lies on there in place of its own.
#[derive(Clone, Debug, PartialEq)]
pub struct SketchLanding {
    /// The component the sketch goes into.
    pub into: Id<ComponentRec>,
    /// The plane picked at the paste; `None` keeps the plane the sketch lay on.
    pub onto: Option<SketchPlane>,
}

/// THE REQUEST A PASTE OF A SKETCH MAKES where `landing` says, from the record the clipboard holds: a copy laid on the
/// plane picked at the paste, else on the plane the sketch lay on (a face of a body of another component read in
/// context), or, for a sketch cut, the sketch moved into the component as a drop moves it, as the released tree moved
/// it on a paste, on the plane picked. `None` when the component is gone, or a cut sketch is gone or already there with
/// no plane picked.
#[must_use]
pub fn sketch_paste_request(
    view: DocView<'_>,
    sketch: &SketchRec,
    how: ClipHow,
    landing: &SketchLanding,
) -> Option<OpRequest> {
    let into = landing.into;
    view.component(into)?;
    match how {
        ClipHow::Move => move_sketches(view, &[sketch.id], into, landing.onto.as_ref()),
        ClipHow::Copy => {
            let paste = laid_onto(view, sketch, into, landing.onto.as_ref());
            Some(OpRequest::Paste(PasteOp::SketchNode(Box::new(paste))))
        }
    }
}

/// The paste of `sketch` into the part `into`, on `onto` when given, else on its own plane. On a plane of its own the
/// copy stands from that plane's origin: the place of the origin on the plane it left means nothing there.
fn laid_onto(view: DocView<'_>, sketch: &SketchRec, into: Id<ComponentRec>, onto: Option<&SketchPlane>) -> PasteSketch {
    let mut copied = sketch.clone();
    if onto.is_some() {
        copied.frame.shift = qymcad_doc::FrameShift::Projected;
    }
    let seat = seat_on(view, onto.unwrap_or(&sketch.plane), into);
    PasteSketch { sketch: copied, seat, part: into }
}

/// Components dropped on a component.
fn drop_components(
    view: DocView<'_>,
    moving: &[Id<ComponentRec>],
    target: Id<ComponentRec>,
    drop: &TreeDrop,
) -> Option<OpRequest> {
    let zone = drop.zone;
    let target_record = view.component(target)?;
    let siblings_of_target: Vec<Id<ComponentRec>> = moving
        .iter()
        .copied()
        .filter(|component| view.component(*component).is_some_and(|record| record.parent == target_record.parent))
        .collect();
    match zone {
        DropZone::Onto if target_record.kind == ComponentKind::Assembly => {
            // a component never goes into itself or into a component inside it
            let requests = moving
                .iter()
                .copied()
                .filter(|component| !view.components().within(Nest { inner: target, outer: *component }))
                .filter(|component| view.component(*component).is_some_and(|record| record.parent != Some(target)))
                .map(|component| OpRequest::Assembly(AssemblyOp::Reparent(Reparent { component, into: target })))
                .collect();
            one_step(requests)
        }
        DropZone::Onto => {
            if target == view.root() || siblings_of_target.is_empty() {
                return None;
            }
            let mut members = vec![target];
            members.extend(siblings_of_target);
            Some(OpRequest::Assembly(AssemblyOp::Group(GroupInto { members, name: drop.group_name.clone() })))
        }
        DropZone::Before | DropZone::After => {
            let parent = target_record.parent?;
            let staying: Vec<Id<ComponentRec>> =
                view.components().children(parent).map(|child| child.id).filter(|id| !moving.contains(id)).collect();
            let at = staying.iter().position(|id| *id == target)?;
            let mut place = match zone {
                DropZone::After => SiblingPlace::After(target),
                DropZone::Before | DropZone::Onto => at
                    .checked_sub(1)
                    .and_then(|before| staying.get(before))
                    .map_or(SiblingPlace::First, |id| SiblingPlace::After(*id)),
            };
            let mut requests = Vec::new();
            for component in in_tree_order(view, parent, &siblings_of_target) {
                requests.push(OpRequest::Assembly(AssemblyOp::Reorder(ReorderComponent { component, place })));
                place = SiblingPlace::After(component);
            }
            one_step(requests)
        }
    }
}

/// The components of `among` in the order they stand under `parent`.
fn in_tree_order(view: DocView<'_>, parent: Id<ComponentRec>, among: &[Id<ComponentRec>]) -> Vec<Id<ComponentRec>> {
    view.components().children(parent).map(|child| child.id).filter(|id| among.contains(id)).collect()
}

/// A drop on the row of the node `target`: the nodes carried put before or after it in the order of building. A sketch
/// or a datum stands out of the history: no drop puts it, or an operation, before or after it.
fn drop_on_node(view: DocView<'_>, drop: &TreeDrop, target: Id<Node>) -> Option<OpRequest> {
    let in_history = |node: Id<Node>| !view.timeline().out_of_history(node);
    if !in_history(target) {
        return None;
    }
    let moving: Vec<Id<Node>> = drop
        .moving
        .iter()
        .filter_map(|id| if let AnyId::Node(node) = id { Some(*node) } else { None })
        .filter(|node| *node != target && in_history(*node))
        .collect();
    drop_nodes(view, &moving, target, drop.zone)
}

/// Nodes dropped on a node: before or after it in the order of building; nothing goes into a node.
fn drop_nodes(view: DocView<'_>, moving: &[Id<Node>], target: Id<Node>, zone: DropZone) -> Option<OpRequest> {
    view.node(target)?;
    let staying: Vec<Id<Node>> =
        view.timeline().in_order().map(|node| node.id).filter(|id| !moving.contains(id)).collect();
    let at = staying.iter().position(|id| *id == target)?;
    let mut to = match zone {
        DropZone::Onto => return None,
        DropZone::After => NodePlace::After(target),
        DropZone::Before => at
            .checked_sub(1)
            .and_then(|before| staying.get(before))
            .map_or(NodePlace::AtStart, |id| NodePlace::After(*id)),
    };
    let ordered: Vec<Id<Node>> =
        view.timeline().in_order().map(|node| node.id).filter(|id| moving.contains(id)).collect();
    let mut requests = Vec::new();
    for node in ordered {
        requests.push(OpRequest::Timeline(TimelineOp::Reorder(Reorder { node, to })));
        to = NodePlace::After(node);
    }
    one_step(requests)
}

/// Requests as one step: one alone as itself, several as a batch, none as nothing.
/// THE SEAT a sketch of the part `part` takes on `plane`: a datum plane of another part falls back to XY, a face of a
/// body of another component is a foreign face, read through an external reference.
#[must_use]
pub fn seat_on(view: DocView<'_>, plane: &SketchPlane, part: Id<ComponentRec>) -> SketchSeat {
    match plane {
        SketchPlane::World(plane) => SketchSeat::World(*plane),
        // a datum plane of another part is no seat of a sketch of this one: the copy falls back to XY, as the released
        // copy of a sketch did
        SketchPlane::Datum(plane) => {
            let holder = qymcad_doc::node_holding(view, AnyId::Plane(*plane)).map(|n| n.part);
            if holder.is_some_and(|holder| holder != part) {
                SketchSeat::World(BasePlane::Xy)
            } else {
                SketchSeat::Datum(*plane)
            }
        }
        SketchPlane::Face { body, face } => {
            let on = FaceRef { body: *body, face: face.clone() };
            if view.node(body.node).is_some_and(|node| node.part == part) {
                SketchSeat::Face(on)
            } else {
                SketchSeat::ForeignFace(on)
            }
        }
    }
}

/// THE REQUEST THAT RENAMES A BODY of a part, from its row: the document keeps the name for the body, and a node that
/// takes the body and gives it back changed (a fillet, a shell, a cut) passes the name on to its result
/// (`qymcad_rebuild::first_names`).
#[must_use]
fn rename_body_request(body: BodyRef, name: Name) -> OpRequest {
    OpRequest::Timeline(TimelineOp::RenameBody(RenameBody { body, name }))
}

/// THE RENAME OF WHAT A ROW OR A CARD NAMES: a record by the rename of its family ([`rename_request`]), a body by the
/// rename of its row; `None` for a record no rename takes.
#[must_use]
pub fn rename_item_request(view: DocView<'_>, item: ItemRef, name: Name, shown: &ShownName<'_>) -> Option<OpRequest> {
    match item {
        ItemRef::Record(id) => rename_request(view, id, name, shown),
        ItemRef::Body(body) => Some(rename_body_request(body, name)),
        ItemRef::Laid(_) => None,
    }
}

/// THE REQUEST THAT SHOWS OR HIDES what the ticks of the tree take, one step for all of them: the tick of a
/// component's row asks it alone, the tick over the rows every component listed, the tick of a body's row the body
/// alone, the tick of a row of the components around a part worked in context that component there. What is already
/// as asked is left out; `None` when nothing is left.
#[must_use]
pub fn visibility_request(
    view: DocView<'_>,
    targets: &[VisibilityTarget],
    visibility: Visibility,
) -> Option<OpRequest> {
    let differs = |target: &VisibilityTarget| match *target {
        VisibilityTarget::One(id) => view.component(id).is_some_and(|c| c.visibility != visibility),
        VisibilityTarget::All => true,
        VisibilityTarget::Body(body) => {
            view.node(body.node).is_some() && view.body_marks().visibility(body) != visibility
        }
        VisibilityTarget::InContext { part, other } => {
            view.component(part).is_some_and(|c| c.context_hidden.visibility_of(other) != visibility)
        }
    };
    let requests = targets
        .iter()
        .filter(|target| differs(target))
        .map(|target| OpRequest::Assembly(AssemblyOp::Visibility(SetVisibility { target: *target, visibility })))
        .collect();
    one_step(requests)
}

/// THE REQUEST THAT SEATS A SKETCH ON ANOTHER PLANE, the tree's "Move (change the plane)": a base plane, a datum plane
/// or a planar face, its curves kept in the sketch's own coordinates. `None` for a sketch the document does not hold.
#[must_use]
pub fn reseat_request(view: DocView<'_>, sketch: Id<SketchRec>, plane: &SketchPlane) -> Option<OpRequest> {
    let part = qymcad_doc::node_holding(view, AnyId::Sketch(sketch))?.part;
    Some(OpRequest::Sketch(SketchOp::ReplaceSeat(ReplaceSeat { sketch, seat: seat_on(view, plane, part) })))
}

fn one_step(mut requests: Vec<OpRequest>) -> Option<OpRequest> {
    match requests.len() {
        0 => None,
        1 => requests.pop(),
        _ => Some(OpRequest::Batch(Batch {
            steps: requests
                .into_iter()
                .map(|request| BatchStep { at: None, does: StepDoes::Request(request) })
                .collect(),
        })),
    }
}
