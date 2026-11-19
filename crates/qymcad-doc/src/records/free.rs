//! The free contours of a document: contours standing on their own outside every sketch, on the XY plane of the
//! world. They are what the copies of an offset, a mirror and a row of a contour make, and what the union, the cut and
//! the common part of two contours leave; a file the released program wrote kept them beside its sketches. Nothing
//! refers to them and they refer to nothing: they are drawn, moved, turned, scaled, copied, combined and deleted.

use serde::{Deserialize, Serialize};

use qymcad_curve2::{Contour, ContourRefusal, Curve, TaggedEdge};

use crate::Id;

/// A free contour: its exact curves in running order, each ending where the next starts. Whether it closes and where
/// it stands are read off the curves ([`FreeContourRec::contour`]), never stored beside them.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct FreeContourRec {
    /// The id.
    pub id: Id<FreeContourRec>,
    /// The curves, in running order.
    pub edges: Vec<Curve>,
}

impl FreeContourRec {
    /// The contour the curves make. THE door for the shape of a free contour: its box, its area, whether it closes,
    /// its copies and its booleans are all read off it.
    ///
    /// # Errors
    ///
    /// The curves do not make a contour: none, one not finite, or an end that does not meet the next start.
    pub fn contour(&self) -> Result<Contour<()>, ContourRefusal> {
        Contour::new(self.edges.iter().map(|curve| TaggedEdge { curve: curve.clone(), tag: () }).collect())
    }
}
