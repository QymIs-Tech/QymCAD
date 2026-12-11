//! The fingerprint of a body: the recipe key of the node that leaves it and the digest of its exact shape. The one job
//! owned here: tell "the part changed in the CAD" from "the part was only rebuilt". Two numbers, as the recipe key
//! moves with the quality of the meshes while the shape does not: a recipe that moved with the same shape is no
//! change. The digest of the shape is the digest of the side file of the copy ([`qymcad_doc::SideFile::digest`]): the
//! kernel saves a body built twice the same way as the same bytes, so equal bytes are an equal shape.

use qymcad_math::Bits128;
use serde::{Deserialize, Serialize};

/// The fingerprint of a body.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Fingerprint {
    /// The recipe key of the node that leaves it.
    pub recipe: Bits128,
    /// The digest of its exact shape.
    pub shape: Bits128,
}

/// How the source of a part stands against its copy.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Drift {
    /// The same recipe: nothing to look at.
    Same,
    /// Another recipe: the shape is to be digested to tell. The program copies the body once and asks [`drift`] again
    /// with [`Seen::Shape`].
    AskShape,
    /// Another recipe, the same shape: rebuilt only.
    Rebuilt,
    /// Another shape: the part changed in the CAD.
    Changed,
    /// The source part or body is gone.
    SourceGone,
}

/// What the program sees of the source now.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Seen {
    /// Not built, or deleted.
    Gone,
    /// Its recipe only.
    Recipe(Bits128),
    /// Its recipe and the digest of its shape.
    Shape(Fingerprint),
}

/// How `seen` stands against the fingerprint `kept` when the part was copied: THE one door of the check.
#[must_use]
pub fn drift(kept: Fingerprint, seen: Seen) -> Drift {
    match seen {
        Seen::Gone => Drift::SourceGone,
        Seen::Recipe(recipe) if recipe == kept.recipe => Drift::Same,
        Seen::Recipe(_) => Drift::AskShape,
        Seen::Shape(now) if now.recipe == kept.recipe => Drift::Same,
        Seen::Shape(now) if now.shape == kept.shape => Drift::Rebuilt,
        Seen::Shape(_) => Drift::Changed,
    }
}
