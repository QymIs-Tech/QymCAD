//! Why a change of the CAM section, or its bytes, are refused, in named variants. The one job owned here: every
//! refusal of the section reaches the person in words ([`Said`], exhaustive).

use qymcad_phrase::{Arg, Phrase, Said, Tone, key};

use crate::PartCopyId;

/// Why a change of the CAM section, or its bytes, are refused.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CamRefusal {
    /// Nothing was given to bring in.
    NothingToImport,
    /// The body is already brought in as this part.
    AlreadyImported {
        /// The part.
        part: PartCopyId,
    },
    /// One body is named twice in one bringing in.
    Twice,
    /// No part of this id in the section.
    NoSuchPart {
        /// The id asked.
        part: PartCopyId,
    },
    /// The copy holds no shape.
    NoShape,
    /// The source is as it was copied: nothing to bring in again.
    Unchanged {
        /// The part.
        part: PartCopyId,
    },
    /// The bytes are no CAM section.
    Unreadable,
    /// The section could not be written.
    Unwritable,
    /// Every id of a part, or every count of bringing a part in, was given.
    NoMoreIds,
    /// The section was written by a later version.
    Newer {
        /// Its version.
        found: u32,
        /// The version this build reads.
        reads: u32,
    },
}

impl Said for CamRefusal {
    fn phrase(&self) -> Phrase {
        match self {
            CamRefusal::NothingToImport => Phrase::new(key!("cam-nothing-to-import")),
            CamRefusal::AlreadyImported { .. } => Phrase::new(key!("cam-part-already-imported")),
            CamRefusal::Twice => Phrase::new(key!("cam-part-twice")),
            CamRefusal::NoSuchPart { .. } => Phrase::new(key!("cam-no-such-part")),
            CamRefusal::NoShape => Phrase::new(key!("cam-copy-no-shape")),
            CamRefusal::Unchanged { .. } => Phrase::new(key!("cam-part-unchanged")),
            CamRefusal::Unreadable => Phrase::new(key!("cam-section-unreadable")),
            CamRefusal::Unwritable => Phrase::new(key!("cam-section-unwritable")),
            CamRefusal::NoMoreIds => Phrase::new(key!("cam-no-more-ids")),
            CamRefusal::Newer { found, reads } => Phrase::new(key!("cam-section-newer"))
                .with("found", Arg::count(*found))
                .with("reads", Arg::count(*reads)),
        }
    }

    fn tone(&self) -> Tone {
        match self {
            CamRefusal::Unchanged { .. } => Tone::Info,
            CamRefusal::NothingToImport
            | CamRefusal::AlreadyImported { .. }
            | CamRefusal::Twice
            | CamRefusal::NoSuchPart { .. }
            | CamRefusal::NoShape
            | CamRefusal::Newer { .. } => Tone::Refusal,
            CamRefusal::Unreadable | CamRefusal::Unwritable | CamRefusal::NoMoreIds => Tone::Error,
        }
    }
}
