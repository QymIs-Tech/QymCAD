//! Where a record that stands in a component is seen in the world: the one door every operation reads when it keeps a
//! component where the person sees it (a move into another assembly, a group, a copy, a paste, a reference frozen on a
//! face, the side a joint meets on).
//!
//! A component is seen where the last assembly solve put it, and where the person put it while nothing was solved for
//! it. Read from the typed placement alone, a component held by its joints jumps back to where it was put before the
//! joints moved it, and a copy of it stands beside a place nobody sees.
//!
//! The second door here is where a picked element of a body is seen as a reference keeps it ([`seen_pick`]): in the
//! frame of its body, read off what was last built, else the place the document already keeps for it.

use qymcad_doc::{
    AnyId, BodyRef, Carry, ComponentRec, DocView, Id, ItemRef, NameId, Picked, Placements, Refusal, RefusalCode,
    RefusalPlace, TopoRef, component_carry, seen_at, world_by,
};
use qymcad_math::Placement;
use qymcad_phrase::Notice;

use crate::DerivedFacts;

/// The placement of each component as it is seen: solved, else typed.
struct Seen<'f> {
    facts: &'f dyn DerivedFacts,
}

impl Placements for Seen<'_> {
    fn placement_of(&self, component: &ComponentRec) -> Placement {
        self.facts.solved_placement(component.id).unwrap_or(component.placement)
    }

    /// The world placement the last solve composed: it composed by these very placements.
    fn world_of(&self, view: &DocView<'_>, component: Id<ComponentRec>) -> Option<Placement> {
        self.facts.solved_world(view, component)
    }
}

/// The world placement of a record that stands in a component (the component itself, a connector), as it is seen.
///
/// # Errors
///
/// The record is gone, or the chain of parents loops: the reason, placed at the record.
pub fn seen_world(view: DocView<'_>, facts: &dyn DerivedFacts, item: AnyId) -> Result<Placement, Refusal> {
    world_by(&view, ItemRef::Record(item), &Seen { facts })
        .map_err(|unplaced| Refusal { cause: RefusalCode::Said(Notice::of(&unplaced)), at: RefusalPlace::Record(item) })
}

/// Where the frame of `carry.from` is seen in the frame of `carry.into` ([`qymcad_doc::component_carry`] by the
/// placements as they are seen).
///
/// # Errors
///
/// Either component is gone, or its chain of parents loops: the reason, placed at the component carried.
pub(crate) fn seen_carry(view: DocView<'_>, facts: &dyn DerivedFacts, carry: Carry) -> Result<Placement, Refusal> {
    component_carry(&view, carry, &Seen { facts }).map_err(|unplaced| Refusal {
        cause: RefusalCode::Said(Notice::of(&unplaced)),
        at: RefusalPlace::Record(AnyId::Component(carry.from)),
    })
}

/// A PICKED ELEMENT AS A REFERENCE KEEPS IT: its name and where it stands in the frame of its body, the element `name`
/// of `body`. The place is read off what was last built ([`DerivedFacts::seen_place`], the rule the rebuild finds a lost
/// reference again by); with nothing built, it is the place a reference of the document already keeps for the name
/// ([`seen_at`]), so a pick reopened and applied unchanged keeps where the person picked it. What every tool writes a
/// pick of a face, an edge or a vertex into a record with; `seen` is `None` only when neither knows the element.
#[must_use]
pub fn seen_pick(view: DocView<'_>, facts: &dyn DerivedFacts, body: BodyRef, name: NameId) -> Picked {
    let seen = facts.seen_place(body, name).or_else(|| seen_at(view, name));
    Picked { name, seen }
}

/// THE REFERENCE OF ONE ELEMENT PICKED, the element `name` of `body` held with the place it stood at ([`seen_pick`]):
/// what a record keeps of a face, an edge or a vertex a person picked.
#[must_use]
pub fn seen_face(view: DocView<'_>, facts: &dyn DerivedFacts, body: BodyRef, name: NameId) -> TopoRef {
    TopoRef::one(seen_pick(view, facts, body, name))
}
