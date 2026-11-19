//! One selected thing: an item of the document by its id, and a face, an edge or a vertex of a body by its
//! topological name. The one job owned here is "say what is picked so that it survives a rebuild".

use qymcad_doc::{BodyRef, ItemRef, NameId, TopoKind};
use serde::{Deserialize, Serialize};

/// A face, an edge or a vertex of a body, held by its topological name.
///
/// The name is the content hash the kernel names the element by ([`NameId`]), so it stays the same while the recipe
/// that made the element stays, and a rebuild that renumbers the faces of a body does not move the reference onto a
/// neighbour. The body travels with the name because an item of the selection may be a whole component (a face of a
/// part picked in an assembly), whose bodies the name alone does not tell apart.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct SubRef {
    body: BodyRef,
    kind: TopoKind,
    name: NameId,
}

impl SubRef {
    /// A face of `body`.
    #[must_use]
    pub fn face(body: BodyRef, name: NameId) -> SubRef {
        SubRef { body, kind: TopoKind::Face, name }
    }

    /// An edge of `body`.
    #[must_use]
    pub fn edge(body: BodyRef, name: NameId) -> SubRef {
        SubRef { body, kind: TopoKind::Edge, name }
    }

    /// A vertex of `body`.
    #[must_use]
    pub fn vertex(body: BodyRef, name: NameId) -> SubRef {
        SubRef { body, kind: TopoKind::Vertex, name }
    }

    /// The body the element belongs to.
    #[must_use]
    pub fn body(&self) -> BodyRef {
        self.body
    }

    /// Whether it is a face, an edge or a vertex.
    #[must_use]
    pub fn kind(&self) -> TopoKind {
        self.kind
    }

    /// Its topological name.
    #[must_use]
    pub fn name(&self) -> NameId {
        self.name
    }
}

/// One selected thing: an item of the document and, when a face, an edge or a vertex of it was picked, that element.
/// A whole item has no `sub`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct Picked {
    /// The item: a record of any kind (a component, a node, a sketch or an item of it, a datum, a joint), or a body.
    pub item: ItemRef,
    /// The face, edge or vertex of it, when one was picked.
    pub sub: Option<SubRef>,
}

impl Picked {
    /// A whole item.
    #[must_use]
    pub fn whole(item: ItemRef) -> Picked {
        Picked { item, sub: None }
    }

    /// An element of a body, the body itself being the item.
    #[must_use]
    pub fn element(sub: SubRef) -> Picked {
        Picked { item: ItemRef::Body(sub.body()), sub: Some(sub) }
    }
}

/// Where on a thing of the selection the click that picked it stood, when that place means something to the tool taken
/// next.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum PickedAt {
    /// The middle of a line, where its mark shows: a constraint that ties a point takes the middle, any other the
    /// line.
    Middle,
}

/// A thing of the selection and where on it the click that picked it stood.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct PlacedPick {
    /// The thing.
    pub picked: Picked,
    /// Where on it.
    pub at: PickedAt,
}
