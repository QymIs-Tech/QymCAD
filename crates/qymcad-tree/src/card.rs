//! WHAT THE PROPERTIES OF A PICKED COMPONENT OR BODY SAY, read from a revision of the document and its derived data:
//! the facts the released properties panel showed, as data. A component: its name (the root's is not typed over),
//! whether it is the context worked in, how many sketches and operations it holds, whether it is placed in a parent
//! and grounded there (not the root, the frame of the document; where it stands as seen is the assembly's derived data),
//! and the parts whose faces its sketches stand on. A body: its name, the node that made it and the nodes that use it,
//! its size and its count of triangles.
//!
//! The counts are those of the rows of the component's own tree ([`crate::rows`]): the released panel counted the
//! sketches and the operations making a body in the component, and the tree of the component lists exactly those.

use qymcad_doc::{AnyId, BodyRef, ComponentRec, ExternalRefRec, Grounding, Id, Record, RefSet, display_name};
use qymcad_math::Vec3;
use qymcad_phrase::DisplayName;
use qymcad_rebuild::{BodyKey, Derived};

use crate::bodies::body_words;
use crate::rows::{Group, TreeInput, rows};

/// Whether a name may be typed over in the properties.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Naming {
    /// A field the person types into.
    Typed,
    /// Shown only: the root's name is the frame of the document.
    Fixed,
}

/// Whether a component is the one the person works in.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Standing {
    /// It is the context.
    Worked,
    /// It is not.
    Aside,
}

/// A component placed in a parent (every component but the root): whether joints may move it. Where it stands as seen
/// is the assembly's derived data (`Placements::placement_of`: solved, else typed), read where it is drawn.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Placed {
    /// Whether joints may move it.
    pub grounding: Grounding,
}

/// THE CARD OF A COMPONENT.
#[derive(Clone, Debug, PartialEq)]
pub struct ComponentCard {
    /// Its name.
    pub name: DisplayName,
    /// Whether the name may be typed over.
    pub naming: Naming,
    /// Whether it is the context worked in.
    pub standing: Standing,
    /// The sketches it holds.
    pub sketches: usize,
    /// The operations it holds.
    pub operations: usize,
    /// That it is placed in a parent, and whether grounded there; `None` for the root.
    pub placed: Option<Placed>,
    /// The parts whose faces its sketches stand on, one for each reference.
    pub refs: Vec<CardRef>,
}

/// A REFERENCE OF A COMPONENT to the geometry of another, as its card lists it.
#[derive(Clone, Debug, PartialEq)]
pub struct CardRef {
    /// The reference: what the button beside it breaks.
    pub reference: Id<ExternalRefRec>,
    /// What it reads.
    pub what: RefKind,
    /// The component whose geometry it reads.
    pub on: DisplayName,
    /// How many of the component's readers a break freezes ([`qymcad_ops::frozen_by_break`]).
    pub sketches: usize,
}

/// What a reference of a component reads in another, as its card names it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RefKind {
    /// A face of a part.
    Face,
    /// An edge of a part.
    Edge,
    /// A vertex of a part.
    Vertex,
    /// A whole body of a part.
    Body,
    /// A sketch of another component.
    Sketch,
}

impl RefKind {
    /// What `source` reads.
    #[must_use]
    pub fn of(source: &qymcad_doc::ExternalSource) -> RefKind {
        match source {
            qymcad_doc::ExternalSource::Face { .. } => RefKind::Face,
            qymcad_doc::ExternalSource::Edge { .. } => RefKind::Edge,
            qymcad_doc::ExternalSource::Vertex { .. } => RefKind::Vertex,
            qymcad_doc::ExternalSource::Body { .. } => RefKind::Body,
            qymcad_doc::ExternalSource::Sketch { .. } => RefKind::Sketch,
        }
    }
}

/// THE CARD OF A BODY.
#[derive(Clone, Debug, PartialEq)]
pub struct BodyCard {
    /// Its name.
    pub name: DisplayName,
    /// The node that made it.
    pub built_on: Vec<DisplayName>,
    /// The nodes that use it.
    pub dependents: Vec<DisplayName>,
    /// Its size along the axes, mm; `None` for a body with no triangles.
    pub size: Option<Vec3>,
    /// The triangles of its mesh.
    pub triangles: usize,
}

/// The card of the component `component`; `None` when the document holds no such component.
#[must_use]
pub fn component_card(input: &TreeInput<'_>, component: Id<ComponentRec>) -> Option<ComponentCard> {
    let doc = &input.doc;
    let record = doc.component(component)?;
    let own = rows(&TreeInput { context: component, ..*input });
    let count = |group: Group| own.iter().filter(|row| row.group == group).count();
    let naming = if record.parent.is_none() { Naming::Fixed } else { Naming::Typed };
    let standing = if input.context == component { Standing::Worked } else { Standing::Aside };
    let placed = record.parent.map(|_| Placed { grounding: record.grounding });
    let refs = doc
        .external_refs()
        .iter()
        .filter(|r| r.consumer == component)
        .filter_map(|r| {
            qymcad_doc::source_part_name(doc, &r.source).map(|on| CardRef {
                reference: r.id,
                what: RefKind::of(&r.source),
                on,
                sketches: qymcad_ops::frozen_by_break(*doc, r.id),
            })
        })
        .collect();
    Some(ComponentCard {
        name: display_name(doc, AnyId::Component(component)),
        naming,
        standing,
        sketches: count(Group::Sketches),
        operations: count(Group::Construction),
        placed,
        refs,
    })
}

/// The card of the body `body`; `None` when the derived data holds no such body.
#[must_use]
pub fn body_card(input: &TreeInput<'_>, derived: &Derived, body: BodyRef) -> Option<BodyCard> {
    let doc = &input.doc;
    let built = derived.body(BodyKey::from(body))?;
    let mesh = built.built.mesh();
    let triangles = mesh.triangles().len();
    let size = (triangles > 0).then(|| mesh.bounds().size());
    let made_by = AnyId::Node(body.node);
    let dependents = doc
        .timeline()
        .in_order()
        .filter(|node| node.id != body.node && uses(node, body))
        .map(|node| display_name(doc, AnyId::Node(node.id)))
        .collect();
    Some(BodyCard {
        name: body_words(input, body),
        built_on: vec![display_name(doc, made_by)],
        dependents,
        size,
        triangles,
    })
}

/// Whether the node `node` refers to the body `body`.
fn uses(node: &qymcad_doc::Node, body: BodyRef) -> bool {
    let mut refs = RefSet::new();
    node.refs(&mut refs);
    refs.bodies().contains(&body)
}
