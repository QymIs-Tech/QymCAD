//! WHAT OF ITS PLACE AN OPERATION CUTS: all of it, or the rest alone - what the operations before it in its setup left.
//! The one job owned here: that choice as the records of a pocket and of a roughing keep it, and which operations have
//! it.

use serde::{Deserialize, Serialize};

use crate::{OperationKind, SurfaceWay};

/// WHAT OF ITS PLACE AN OPERATION CUTS.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum CutsWhat {
    /// All of it, whatever was cut before.
    #[default]
    Whole,
    /// What the worked operations before it in its setup left, their copies counted.
    Rest,
}

impl CutsWhat {
    /// Whether all of it is cut, which a file does not say: a record of no rest reads and is written as before.
    #[expect(clippy::trivially_copy_pass_by_ref, reason = "the shape `skip_serializing_if` calls")]
    pub(crate) fn is_whole(&self) -> bool {
        *self == CutsWhat::Whole
    }
}

impl OperationKind {
    /// WHAT OF ITS PLACE THE OPERATION CUTS: by the rest a pocket or a roughing asked so, and its path then follows the
    /// operations before it; all of it any other.
    #[must_use]
    pub fn cuts(&self) -> CutsWhat {
        match self {
            OperationKind::Pocket(pocket) => pocket.cuts,
            OperationKind::Surface(surface) => match &surface.way {
                SurfaceWay::Rough(way) => way.cuts,
                SurfaceWay::Waterline(_) | SurfaceWay::Parallel(_) | SurfaceWay::Project(_) | SurfaceWay::Pencil(_) => {
                    CutsWhat::Whole
                }
            },
            OperationKind::Contour(_)
            | OperationKind::Flats(_)
            | OperationKind::Face(_)
            | OperationKind::Slot(_)
            | OperationKind::Engrave(_)
            | OperationKind::VCarve(_)
            | OperationKind::Chamfer(_)
            | OperationKind::Drill(_)
            | OperationKind::Bore(_)
            | OperationKind::Thread(_) => CutsWhat::Whole,
        }
    }
}
