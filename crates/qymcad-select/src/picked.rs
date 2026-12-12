//! One selected thing: an item of the document by its id, and a face, an edge or a vertex of a body by its
//! topological name. The one job owned here is "say what is picked so that it survives a rebuild".

use qymcad_doc::{BodyRef, ElementOf, ItemRef, NameId, TopoKind};
use serde::{Deserialize, Serialize};

/// A face, an edge or a vertex of a body of the CAD or of what a workbench lays (the copy of a part a machining keeps),
/// held by its topological name.
///
/// The name is the content hash the kernel names the element by ([`NameId`]), so it stays the same while the recipe
/// that made the element stays, and a rebuild that renumbers the faces of a body does not move the reference onto a
/// neighbour. What the element belongs to travels with the name because an item of the selection may be a whole
/// component (a face of a part picked in an assembly), whose bodies the name alone does not tell apart; a copy laid by a
/// workbench carries the names of the body it was copied from.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct SubRef {
    of: ElementOf,
    kind: TopoKind,
    name: NameId,
}

impl SubRef {
    /// The element `kind` named `name` of `of`: the one constructor the others go through.
    #[must_use]
    pub fn on(of: ElementOf, kind: TopoKind, name: NameId) -> SubRef {
        SubRef { of, kind, name }
    }

    /// A face of `body`.
    #[must_use]
    pub fn face(body: BodyRef, name: NameId) -> SubRef {
        SubRef::on(ElementOf::Body(body), TopoKind::Face, name)
    }

    /// An edge of `body`.
    #[must_use]
    pub fn edge(body: BodyRef, name: NameId) -> SubRef {
        SubRef::on(ElementOf::Body(body), TopoKind::Edge, name)
    }

    /// A vertex of `body`.
    #[must_use]
    pub fn vertex(body: BodyRef, name: NameId) -> SubRef {
        SubRef::on(ElementOf::Body(body), TopoKind::Vertex, name)
    }

    /// What it belongs to.
    #[must_use]
    pub fn of(&self) -> ElementOf {
        self.of
    }

    /// The body of the CAD it belongs to; `None` for an element of what a workbench lays, which no tool of the CAD
    /// takes.
    #[must_use]
    pub fn body(&self) -> Option<BodyRef> {
        self.of.body()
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

    /// An element, what it belongs to being the item.
    #[must_use]
    pub fn element(sub: SubRef) -> Picked {
        Picked { item: sub.of().item(), sub: Some(sub) }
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
