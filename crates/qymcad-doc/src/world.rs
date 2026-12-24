//! Where an item of the document stands in the world: the one door every reader of a world placement goes through
//! (the scene, picking, export, overlays, measurement).
//!
//! An item's own geometry is in the frame of the component that owns it. Its world placement is that component's
//! placement in its parent, then the parent's in its own parent, up to the root. Reported behaviour: three places
//! composed this chain each in their own way, and the outline of a sketch on a moved part was drawn where the part
//! stood before the move, while its body was drawn where it stood after.

use qymcad_math::Placement;
use qymcad_math::work::{WorkKind, did};
use qymcad_phrase::{Phrase, Said, Tone, key};
use serde::{Deserialize, Serialize};

use crate::records::{BodyRef, ComponentRec, Node};
use crate::{AnyId, DocView, Id};

mod poses;

pub use poses::{WorldAsk, WorldPoses};

/// An item of the document that is drawn, picked, selected or exported: what a selection and a pick hold, never an
/// index. A record by its id ([`AnyId`] names every kind of record, from a component to a constraint of a sketch), or
/// a body, which is no record: it is derived from the node that makes it and its slot.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub enum ItemRef {
    /// A record of the document.
    Record(AnyId),
    /// A body: the node that makes it and its slot.
    Body(BodyRef),
    /// What a workbench lays in the view from its own section of the document - the copy of a part a machining keeps -
    /// drawn and picked as a body is, standing in the world of the document.
    Laid(LaidRef),
}

/// WHAT A FACE, AN EDGE OR A VERTEX BELONGS TO: a body of the CAD, or what a workbench lays (the copy of a part a
/// machining keeps). The names of the elements of a copy are the names the kernel gave the body it was copied from -
/// its bytes carry them - so one reference of an element holds both.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub enum ElementOf {
    /// A body of the CAD.
    Body(BodyRef),
    /// What a workbench lays.
    Laid(LaidRef),
}

impl ElementOf {
    /// The item the element is of: what a pick and a selection hold beside it.
    #[must_use]
    pub fn item(self) -> ItemRef {
        match self {
            ElementOf::Body(body) => ItemRef::Body(body),
            ElementOf::Laid(laid) => ItemRef::Laid(laid),
        }
    }

    /// The body of the CAD it is; `None` for what a workbench lays.
    #[must_use]
    pub fn body(self) -> Option<BodyRef> {
        match self {
            ElementOf::Body(body) => Some(body),
            ElementOf::Laid(_) => None,
        }
    }
}

/// AN ITEM A WORKBENCH LAYS IN THE VIEW: the section of the document it comes from, by the digest of the section's
/// code, and the workbench's own number of it in that section (the id of a part copy). Copy and ordered, as an item of
/// a selection is; read back only by the workbench that owns the section.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub struct LaidRef {
    section: u64,
    raw: u64,
}

impl LaidRef {
    /// The item `raw` of the section `code`.
    #[must_use]
    pub fn new(code: &str, raw: u64) -> LaidRef {
        let mut hash = qymcad_math::Fnv64::new();
        hash.bytes(code.as_bytes());
        LaidRef { section: hash.value(), raw }
    }

    /// The workbench's own number of it.
    #[must_use]
    pub fn raw(&self) -> u64 {
        self.raw
    }

    /// The whole of it in one number, its section over its own: what tells it from every other item laid.
    #[must_use]
    pub fn whole(&self) -> u128 {
        (u128::from(self.section) << 64) | u128::from(self.raw)
    }

    /// The kind of item it is: the section, or the tag, it is laid under.
    #[must_use]
    pub fn kind(&self) -> LaidKind {
        LaidKind { section: self.section }
    }
}

/// THE KIND OF AN ITEM A WORKBENCH NAMES ([`LaidRef`]): the section, or the tag, it is laid under, without its number -
/// what a tool says it reopens (the setups of a machining).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct LaidKind {
    section: u64,
}

impl LaidKind {
    /// The kind of the items of the section, or the tag, `code`.
    #[must_use]
    pub fn of(code: &str) -> LaidKind {
        LaidRef::new(code, 0).kind()
    }
}

/// Why an item has no world placement.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Unplaced {
    /// The item is not in the document.
    Gone,
    /// The item belongs to no component: a sketch or a datum that no node of the timeline holds.
    NoOwner,
    /// The chain of parents loops, so there is no root to place the item from. A sound document never has one (the
    /// audit reports it); the walk stops instead of running forever.
    Loop,
    /// The record has no place in space: a parameter, a joint, a mate, a relation, a pattern of components, a
    /// reference into another component, an embedded source file.
    NoPlace,
}

impl Said for Unplaced {
    fn phrase(&self) -> Phrase {
        match self {
            Unplaced::Gone => Phrase::new(key!("world-item-gone")),
            Unplaced::NoOwner => Phrase::new(key!("world-no-owner")),
            Unplaced::Loop => Phrase::new(key!("world-parent-loop")),
            Unplaced::NoPlace => Phrase::new(key!("world-no-place")),
        }
    }

    fn tone(&self) -> Tone {
        match self {
            Unplaced::Gone | Unplaced::NoOwner | Unplaced::Loop | Unplaced::NoPlace => Tone::Error,
        }
    }
}

/// Where each component stands in its parent. The document holds where the person put it ([`Authored`]); the
/// assembly solve gives where its joints put it, and passes that here so both are composed by the same walk.
pub trait Placements {
    /// The placement of `component` in its parent.
    fn placement_of(&self, component: &ComponentRec) -> Placement;

    /// The world placement of `component` in `view` where these placements keep it composed ([`WorldPoses`]); `None`
    /// where they keep none, and the chain is walked.
    fn world_of(&self, _view: &DocView<'_>, _component: Id<ComponentRec>) -> Option<Placement> {
        None
    }
}

/// The placements the person gave: [`ComponentRec::placement`].
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Authored;

impl Placements for Authored {
    fn placement_of(&self, component: &ComponentRec) -> Placement {
        component.placement
    }
}

/// The world placement of `item` by the placements the document holds.
///
/// # Errors
///
/// [`Unplaced`] when the item is gone, belongs to no component, has no place in space, or its chain of parents
/// loops.
pub fn world_of(view: &DocView<'_>, item: ItemRef) -> Result<Placement, Unplaced> {
    world_by(view, item, &Authored)
}

/// The world placement of `item`, each component placed by `placements` (the solved placements of an assembly).
///
/// # Errors
///
/// [`Unplaced`] when the item is gone, belongs to no component, has no place in space, or its chain of parents
/// loops.
pub fn world_by(view: &DocView<'_>, item: ItemRef, placements: &dyn Placements) -> Result<Placement, Unplaced> {
    let owner = item_owner(*view, item)?;
    if let Some(world) = placements.world_of(view, owner) {
        return Ok(world);
    }
    let components = view.components();
    let mut world = Placement::IDENTITY;
    let mut at = Some(owner);
    // A chain longer than the number of components has met one of them twice: it loops.
    let mut steps = components.store().len();
    while let Some(id) = at {
        let component = components.get(id).ok_or(Unplaced::Gone)?;
        world = world.then(placements.placement_of(component));
        did(WorkKind::PoseComposed, 1);
        at = component.parent;
        steps = steps.checked_sub(1).ok_or(Unplaced::Loop)?;
    }
    Ok(world)
}

/// The world placement of `component`, each component placed by `placements` ([`world_by`] of the component).
///
/// # Errors
///
/// [`Unplaced`] when the component is gone or its chain of parents loops.
pub fn component_world(
    view: &DocView<'_>,
    component: Id<ComponentRec>,
    placements: &dyn Placements,
) -> Result<Placement, Unplaced> {
    world_by(view, ItemRef::Record(AnyId::Component(component)), placements)
}

/// Two components: where geometry of the first is carried into the frame of the second.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Carry {
    /// The component the geometry stands in.
    pub from: Id<ComponentRec>,
    /// The component it is carried into.
    pub into: Id<ComponentRec>,
}

/// THE CARRY OF GEOMETRY OF ONE COMPONENT INTO THE FRAME OF ANOTHER, each component placed by `placements`: where the
/// frame of `carry.from` stands in the frame of `carry.into`. The one door a face, an edge, a sketch or a body of
/// another part read in context is carried by, whichever placements - solved or seen - the reader goes by.
///
/// # Errors
///
/// [`Unplaced`] when either component is gone or its chain of parents loops.
pub fn component_carry(view: &DocView<'_>, carry: Carry, placements: &dyn Placements) -> Result<Placement, Unplaced> {
    let there = component_world(view, carry.from, placements)?;
    let here = component_world(view, carry.into, placements)?;
    Ok(there.then(here.inverse()))
}

/// THE COMPONENT WHOSE FRAME AN ITEM'S GEOMETRY IS IN: an item of a sketch is in the frame of its sketch, which is in
/// the frame of the part of the node holding the sketch; what the placement of an item and the selection kept on a step
/// into a component read.
///
/// # Errors
///
/// [`Unplaced`] when the item is gone, or belongs to no component (a parameter, a joint, a relation).
pub fn item_owner(view: DocView<'_>, item: ItemRef) -> Result<Id<ComponentRec>, Unplaced> {
    let id = match item {
        ItemRef::Body(BodyRef { node, slot: _ }) => return part_of(view, node),
        // laid by a workbench in the world of the document: placed from the root
        ItemRef::Laid(_) => return Ok(view.root()),
        ItemRef::Record(id) => id,
    };
    match id {
        AnyId::Component(component) => view.components().get(component).map(|c| c.id).ok_or(Unplaced::Gone),
        AnyId::Node(node) => part_of(view, node),
        AnyId::Connector(connector) => view.connectors().get(connector).map(|c| c.owner).ok_or(Unplaced::Gone),
        AnyId::Sketch(_)
        | AnyId::Plane(_)
        | AnyId::Point(_)
        | AnyId::Axis(_)
        | AnyId::SketchPoint(_)
        | AnyId::Entity(_)
        | AnyId::Constraint(_)
        | AnyId::Figure(_)
        | AnyId::Pattern(_)
        | AnyId::Text(_)
        | AnyId::Note(_)
        | AnyId::Projection(_)
        | AnyId::Offset(_)
        | AnyId::Contour(_) => {
            if !view.holds(id) {
                return Err(Unplaced::Gone);
            }
            // the part of the node the record stands for ([`crate::node_of`])
            let node = crate::node_of(view, id).ok_or(Unplaced::NoOwner)?;
            part_of(view, node)
        }
        AnyId::Param(_)
        | AnyId::Joint(_)
        | AnyId::Mate(_)
        | AnyId::Relation(_)
        | AnyId::CompPattern(_)
        | AnyId::ExternalRef(_)
        | AnyId::Source(_)
        | AnyId::FreeContour(_) => Err(if view.holds(id) { Unplaced::NoPlace } else { Unplaced::Gone }),
    }
}

/// THE PART A BODY BELONGS TO: the part of the node of the timeline that makes it; `None` when that node is gone.
#[must_use]
pub fn part_of_body(view: DocView<'_>, body: BodyRef) -> Option<Id<ComponentRec>> {
    part_of(view, body.node).ok()
}

/// The part of a node of the timeline.
fn part_of(view: DocView<'_>, node: Id<Node>) -> Result<Id<ComponentRec>, Unplaced> {
    view.timeline().node(node).map(|n| n.part).ok_or(Unplaced::Gone)
}
