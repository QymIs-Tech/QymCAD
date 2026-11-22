//! The counts and amounts the port speaks in besides lengths and angles: a volume, a number of pieces, the place of a
//! solid in a body, a number of stations along an edge. Each is its own type so a count of pieces cannot be passed
//! where a solid index is meant.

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

/// How many stations along an edge a question asks at: 1 to [`StationCount::MOST`]. The field is private; every count
/// went through [`StationCount::of`].
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct StationCount {
    stations: u32,
}

impl StationCount {
    /// The most stations a question asks at: an edge measured finer than that is measured in pieces.
    pub const MOST: u32 = 1000;

    /// A count of `stations`, none where it is 0 or past [`StationCount::MOST`].
    #[must_use]
    pub const fn of(stations: u32) -> Option<StationCount> {
        if stations == 0 || stations > Self::MOST { None } else { Some(StationCount { stations }) }
    }

    /// The count.
    #[must_use]
    pub const fn get(self) -> u32 {
        self.stations
    }
}

/// The place of one solid among the solids of a body, in the order [`crate::Question::Solids`] lists them (for the
/// pieces of a split: along the normal of the cutting plane, from its back to its front).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub struct SolidIndex {
    /// The place, from 0.
    pub index: u32,
}
