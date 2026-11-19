//! The requests of the clipboard: what a copy or a cut takes, as typed data a tool, a menu and a hotkey make alike. A
//! clipboard request changes no document and is no step; the session's clipboard door runs it, and its check is
//! [`crate::clip_refusal`], the one judge the tool that copies and the door that takes the copy ask.

use qymcad_doc::{ComponentRec, EntityRec, Id, Node, SketchRec};
use qymcad_math::Point2;

use crate::ClipHow;

/// A request of the clipboard.
#[derive(Clone, Debug, PartialEq)]
pub enum ClipRequest {
    /// Components copied or cut.
    Components {
        /// The components.
        components: Vec<Id<ComponentRec>>,
        /// Copied or cut.
        how: ClipHow,
    },
    /// A sketch copied or cut: a cut sketch moves into the component the paste names.
    Sketch {
        /// The sketch.
        sketch: Id<SketchRec>,
        /// Copied or cut.
        how: ClipHow,
    },
    /// A node copied.
    Node(Id<Node>),
    /// Sketch geometry copied or cut.
    Geometry(GeomPick),
    /// The clipboard emptied.
    Clear,
}

/// Curves of a sketch picked for the clipboard.
#[derive(Clone, Debug, PartialEq)]
pub struct GeomPick {
    /// The sketch.
    pub sketch: Id<SketchRec>,
    /// The curves.
    pub entities: Vec<Id<EntityRec>>,
    /// The base point the copy is laid relative to: where the person copied it.
    pub base: Point2,
    /// Copied or cut: a cut keeps the originals until the paste lands.
    pub how: ClipHow,
}
