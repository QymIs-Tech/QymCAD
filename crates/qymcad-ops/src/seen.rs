//! Where a record that stands in a component is seen in the world: the one door every operation reads when it keeps a
//! component where the person sees it (a move into another assembly, a group, a copy, a paste, a reference frozen on a
//! face, the side a joint meets on).
//!
//! A component is seen where the last assembly solve put it, and where the person put it while nothing was solved for
//! it. Read from the typed placement alone, a component held by its joints jumps back to where it was put before the
//! joints moved it, and a copy of it stands beside a place nobody sees.
//!
//! The second door here is where a picked element of a body is seen as a reference keeps it ([`seen_pick`]): in the
//! frame of its body, read off what was last built, else the place the document already keeps for it. The third is
//! where a line of a sketch is seen ([`seen_line`]); the fourth, the line an axis of a pattern of components stands on
//! ([`seen_pattern_line`], an axis on a body through [`seen_body_axis`]).

use qymcad_doc::{
    AnyId, AxisOnBody, BodyAxis, BodyRef, Carry, CompPatternAxis, ComponentRec, DocView, EntityRec, Id, ItemRef,
    NameId, Picked, Placements, Refusal, RefusalCode, RefusalPlace, TopoRef, component_carry, seen_at, world_by,
};
use qymcad_math::{AxisLine, Placement};
use qymcad_phrase::Notice;

use crate::{DatumAt, DerivedFacts, FaceAxis};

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

/// WHERE `item` STANDS IN THE WORLD BY THE PLACES THE DOCUMENT HOLDS, not as the last solve placed it: what a copy laid
/// by its source's places and a part stood where another stands read ([`qymcad_doc::world_of`]).
///
/// # Errors
///
/// The item is gone, has no place in space, or its chain of parents loops: the reason, placed at the item.
pub fn recorded_world(view: DocView<'_>, item: AnyId) -> Result<Placement, Refusal> {
    qymcad_doc::world_of(&view, ItemRef::Record(item))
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

/// THE LINE OF A SKETCH AS IT IS SEEN IN THE WORLD: from its first end towards its second, laid on its sketch's plane
/// as the last rebuild seated it and the last solve placed its part ([`DerivedFacts::sketch_plane`]). What an axis of
/// a pattern of components on a line of a sketch is drawn and reflected by. `None` for a curve gone or no line, a line
/// of no length, or a sketch not seated.
#[must_use]
pub fn seen_line(view: DocView<'_>, facts: &dyn DerivedFacts, line: Id<EntityRec>) -> Option<AxisLine> {
    let sketch = view.sketch_of(AnyId::Entity(line))?;
    view.sketch(sketch)?.line_axis(line, facts.sketch_plane(sketch)?)
}

/// THE LINE AN AXIS OF A PATTERN OF COMPONENTS STANDS ON NOW, in the world, as the last rebuild and solve left it: a
/// fixed line as given, a datum axis where it stands, a line of a sketch as seen ([`seen_line`]), an edge, a round face
/// or two vertices of a body ([`seen_body_axis`]). The record it stands nowhere on - a datum not placed, a line gone,
/// an element not found - otherwise. What the copies of a pattern of a sub-assembly - its mirror, its clones - lay their
/// own patterns by.
///
/// # Errors
///
/// The record the axis stands nowhere on.
pub fn seen_pattern_line(
    view: DocView<'_>,
    facts: &dyn DerivedFacts,
    axis: &CompPatternAxis,
) -> Result<AxisLine, AnyId> {
    match axis {
        CompPatternAxis::Fixed { origin, direction } => Ok(AxisLine { origin: *origin, direction: *direction }),
        CompPatternAxis::Datum(datum) => match facts.datum_at(AnyId::Axis(*datum)) {
            Some(DatumAt::Axis(line)) => Ok(line),
            Some(DatumAt::Plane(_) | DatumAt::Point(_)) | None => Err(AnyId::Axis(*datum)),
        },
        CompPatternAxis::Line(line) => seen_line(view, facts, *line).ok_or(AnyId::Entity(*line)),
        CompPatternAxis::Body(on) => seen_body_axis(facts, on).ok_or(AnyId::Node(on.body.node)),
    }
}

/// THE WORLD LINE OF AN AXIS ON A BODY as the last rebuild left it: an edge's, a round face's, or the line from the
/// first of two vertices through the second. `None` for an element not found, a face with no axis, or two vertices
/// at one point.
#[must_use]
pub fn seen_body_axis(facts: &dyn DerivedFacts, on: &AxisOnBody) -> Option<AxisLine> {
    match &on.axis {
        BodyAxis::Edge(edge) => facts.edge_facts(on.body, edge).map(|found| found.edge.axis()),
        BodyAxis::Face(face) => match facts.face_facts(on.body, face)?.axis {
            FaceAxis::Round(round) => Some(round.axis),
            FaceAxis::NoAxis => None,
        },
        BodyAxis::Vertices(pair) => {
            let from = facts.vertex_at(on.body, &pair.from)?;
            let to = facts.vertex_at(on.body, &pair.to)?;
            Some(AxisLine { origin: from, direction: (to - from).unit()? })
        }
    }
}
