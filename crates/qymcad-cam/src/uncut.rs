//! What a path leaves uncut of the work asked of it. The one job owned here: the places the cutter does not get to,
//! told beside the path that is laid all the same, in words.

use qymcad_math::Length;
use qymcad_phrase::{Arg, Phrase, Said, Tone, key};

/// WHAT A PATH LEAVES UNCUT: the path stands and cuts the rest.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Uncut {
    /// Places with stock in them a roughing cutter does not get into.
    Rooms {
        /// How many, over every level.
        count: usize,
    },
    /// A part of a drawing that stands off the part it is cut into.
    OffPart {
        /// Its length.
        length: Length,
    },
}

impl Uncut {
    /// The places `count` of a clearing its cutter does not get into; `None` for none.
    pub(crate) fn rooms(count: usize) -> Option<Uncut> {
        (count > 0).then_some(Uncut::Rooms { count })
    }
}

impl Said for Uncut {
    fn phrase(&self) -> Phrase {
        match self {
            Uncut::Rooms { count } => Phrase::new(key!("cam-path-rooms-uncut")).with("count", Arg::count(*count)),
            Uncut::OffPart { length } => {
                Phrase::new(key!("cam-path-drawing-off-part")).with("length", Arg::length(length.mm))
            }
        }
    }

    fn tone(&self) -> Tone {
        Tone::Warning
    }
}
