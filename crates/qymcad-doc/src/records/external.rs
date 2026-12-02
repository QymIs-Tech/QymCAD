//! The references from one component into another's geometry: what a reference reads (a face, an edge or a vertex of a
//! body of another part, a whole body of it, or a sketch of another component) and the record that holds the
//! dependency, listed and breakable.

use serde::{Deserialize, Serialize};

use crate::records::{BodyRef, ComponentRec, SketchRec, TopoRef};
use crate::{DocView, Id};

/// The geometry an external reference reads.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum ExternalSource {
    /// A face of a body of another component: the plane of a sketch.
    Face {
        /// The body.
        body: BodyRef,
        /// The face.
        face: TopoRef,
    },
    /// An edge of a body of another component: the axis of a revolution or of a circular pattern, taken while "In
    /// context" is on.
    Edge {
        /// The body.
        body: BodyRef,
        /// The edge.
        edge: TopoRef,
    },
    /// A vertex of a body of another component: the place of a datum point of an assembly.
    Vertex {
        /// The body.
        body: BodyRef,
        /// The vertex.
        vertex: TopoRef,
    },
    /// A whole body of another part: the tool of a boolean of the part, taken while "In context" is on. It is read
    /// where its part stands, not taken away from it.
    Body {
        /// The body.
        body: BodyRef,
    },
    /// A sketch of another component a node of the part builds from: a profile, a path or a section drawn beside the
    /// part, in the assembly or in a part next to it.
    Sketch {
        /// The sketch.
        sketch: Id<SketchRec>,
    },
}

impl ExternalSource {
    /// The body of the other component the reference reads; `None` for a sketch, which is read on no body.
    #[must_use]
    pub fn body(&self) -> Option<BodyRef> {
        match self {
            ExternalSource::Face { body, .. }
            | ExternalSource::Edge { body, .. }
            | ExternalSource::Vertex { body, .. }
            | ExternalSource::Body { body } => Some(*body),
            ExternalSource::Sketch { .. } => None,
        }
    }

    /// THE COMPONENT THE REFERENCE READS IN: the part of the node that makes the body read, or the component of the
    /// node that holds the sketch read. `None` when that node is gone.
    #[must_use]
    pub fn read_in(&self, view: DocView<'_>) -> Option<Id<ComponentRec>> {
        match self {
            ExternalSource::Face { body, .. }
            | ExternalSource::Edge { body, .. }
            | ExternalSource::Vertex { body, .. }
            | ExternalSource::Body { body } => crate::part_of_body(view, *body),
            ExternalSource::Sketch { sketch } => {
                crate::node_holding(view, crate::AnyId::Sketch(*sketch)).map(|node| node.part)
            }
        }
    }
}

/// A reference from one component into another's geometry: a sketch on a face of another part, designed in context.
/// The dependency is explicit, listed and breakable, not a silent body id. The source is read in its owner's space and
/// carried into the consumer's through the placements of both, which are derived.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ExternalRefRec {
    /// The id.
    pub id: Id<ExternalRefRec>,
    /// The component that reads outward.
    pub consumer: Id<ComponentRec>,
    /// What it reads.
    pub source: ExternalSource,
}
