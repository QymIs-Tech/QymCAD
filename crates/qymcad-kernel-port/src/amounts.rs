//! The counts and amounts the port speaks in besides lengths and angles: a volume, a number of pieces, the place of a
//! solid in a body. Each is its own type so a count of pieces cannot be passed where a solid index is meant.

use serde::{Deserialize, Serialize};

pub use qymcad_math::Volume;

/// How many separate solids a body is, or is asked to be.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Default, Serialize, Deserialize)]
pub struct PieceCount {
    /// The number of solids.
    pub pieces: u32,
}

impl PieceCount {
    /// One solid: what a part is made of.
    pub const ONE: PieceCount = PieceCount { pieces: 1 };

    /// A count of `pieces` solids.
    #[must_use]
    pub const fn of(pieces: u32) -> PieceCount {
        PieceCount { pieces }
    }
}

/// The place of one solid among the solids of a body, in the order [`crate::Question::Solids`] lists them (for the
/// pieces of a split: along the normal of the cutting plane, from its back to its front).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub struct SolidIndex {
    /// The place, from 0.
    pub index: u32,
}
