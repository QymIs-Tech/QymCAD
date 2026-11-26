//! The yellow notes of a node: what a landing of the kernel told, a reference found by place, a warning the cache of
//! the derived data kept, a body made otherwise than a file of an earlier schema kept it. The one job owned here is "say a note of a
//! node", each in its words and its tone.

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
            NodeNote::Kept(_) | NodeNote::FoundByPlace { .. } | NodeNote::RebuiltOtherwise { .. } => Tone::Warning,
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
