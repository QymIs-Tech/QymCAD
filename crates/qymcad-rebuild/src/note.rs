//! The yellow notes of a node: what a landing of the kernel told, a reference found by place, a warning the cache of
//! the derived data kept, a body made otherwise than a file of an earlier schema kept it. The one job owned here is
//! "say a note of a node", each in its words and its tone.

use qymcad_doc::NameId;
use qymcad_kernel_port::LandingNote;
use qymcad_phrase::{Arg, Measure, Phrase, Precision, Said, Tone, key};

/// A yellow note of a node.
#[derive(Clone, Debug, PartialEq)]
pub enum NodeNote {
    /// The kernel built the node, but not wholly as asked.
    Landing(LandingNote),
    /// A warning kept beside a node in the cache of the derived data: a body kept as it came, held as built and not
    /// laid anew on opening.
    Kept(KeptNote),
    /// A reference whose name was gone was taken by the one element standing exactly where it was picked.
    FoundByPlace {
        /// The name it held.
        was: NameId,
        /// The name found there.
        now: NameId,
    },
    /// Contours of the profile whose curves are gone from their sketch were left out, and the node was built from the
    /// rest: the person picks the regions again.
    ContoursLost {
        /// How many contours the node names.
        asked: u32,
        /// How many of them were left out.
        lost: u32,
    },
    /// The face or the datum plane a sketch stood on is not found: the sketch stands where it stood last (on the plane
    /// XY of its part, never laid before), drawn and worked on, and the person puts it on another. A sketch does not
    /// depend on the history, so a seat lost is no refusal of it. Reported behaviour: a sketch whose plane was not
    /// found opened in 3D and could not be put on another face.
    SeatLost,
    /// What a sketch or a datum stands on is not built now - past the rollback bar, switched off, or refused: it
    /// stands where it stood last, drawn and read, and goes back onto its support when that builds again. A sketch and
    /// a datum are out of the history, so a support standing aside holds them back from nothing, and it is no loss.
    SeatAside,
    /// A body of a file of an earlier schema the first rebuild made otherwise than the file saved it
    /// ([`crate::SavedBodies`]).
    RebuiltOtherwise {
        /// Which body of the node.
        slot: qymcad_doc::BodySlot,
        /// How it stands off.
        change: crate::BodyChange,
    },
}

impl Said for NodeNote {
    fn phrase(&self) -> Phrase {
        match self {
            NodeNote::Landing(note) => note.phrase(),
            NodeNote::Kept(note) => note.phrase(),
            NodeNote::FoundByPlace { .. } => Phrase::new(key!("rebuild-found-by-place")),
            NodeNote::SeatLost => Phrase::new(key!("rebuild-sketch-seat-lost")),
            NodeNote::SeatAside => Phrase::new(key!("rebuild-seat-aside")),
            NodeNote::ContoursLost { asked, lost } => Phrase::new(key!("rebuild-contours-lost"))
                .with("lost", Arg::count(*lost))
                .with("asked", Arg::count(*asked)),
            NodeNote::RebuiltOtherwise { slot, change } => {
                let volume =
                    |v: qymcad_math::Volume| Arg::Number(Measure { value: v.mm3, precision: Precision::Hundredths });
                let body = Arg::place(slot.index);
                match change {
                    crate::BodyChange::Volume { saved, now } => Phrase::new(key!("rebuild-rebuilt-otherwise"))
                        .with("body", body)
                        .with("saved", volume(*saved))
                        .with("now", volume(*now)),
                    crate::BodyChange::Gone { saved } => {
                        Phrase::new(key!("rebuild-saved-body-gone")).with("body", body).with("saved", volume(*saved))
                    }
                    crate::BodyChange::Added { now } => {
                        Phrase::new(key!("rebuild-body-not-saved")).with("body", body).with("now", volume(*now))
                    }
                }
            }
        }
    }

    fn tone(&self) -> Tone {
        match self {
            NodeNote::Landing(note) => note.tone(),
            NodeNote::Kept(_)
            | NodeNote::FoundByPlace { .. }
            | NodeNote::ContoursLost { .. }
            | NodeNote::SeatLost
            | NodeNote::RebuiltOtherwise { .. } => Tone::Warning,
            // the person rolled back or switched off what it stands on: told, not warned
            NodeNote::SeatAside => Tone::Info,
        }
    }
}

/// A WARNING KEPT BESIDE A NODE in the cache of the derived data, said without the landing it came of: the cache holds
/// its kind, not the reason the kernel gave.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum KeptNote {
    /// A body brought in from a file could not be repaired and is kept as it came.
    KeptAsItCame,
}

impl Said for KeptNote {
    fn phrase(&self) -> Phrase {
        match self {
            KeptNote::KeptAsItCame => Phrase::new(key!("warn-import-kept-as-it-came")),
        }
    }

    fn tone(&self) -> Tone {
        Tone::Warning
    }
}
