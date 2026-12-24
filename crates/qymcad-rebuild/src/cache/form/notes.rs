//! The yellow notes of a node as the cache keeps them: each note of the derived data in a form of the cache's own,
//! written (`of`) and read back (`read`). The one job owned here is the stored form of a node's notes.

use qymcad_doc::{BodySlot, NameId};
use qymcad_kernel_port::LandingNote;
use qymcad_math::{Relative, Volume};
use serde::{Deserialize, Serialize};

use crate::{BodyChange, KeptNote, NodeNote};

/// A yellow note of a node.
#[derive(Clone, Serialize, Deserialize)]
pub(super) enum CachedNote {
    SteppedBack { share: f64 },
    RanOut { share: f64 },
    EdgesDropped { asked: u32, dropped: Vec<NameId> },
    FoundByPlace { was: NameId, now: NameId },
    Kept(CachedKept),
    InnerRoundingSharp { edges: u32 },
    RebuiltOtherwise { slot: u32, change: CachedChange },
    KeptOnSurface { contours: u32 },
    ContoursLost { asked: u32, lost: u32 },
    SeatLost,
    SeatAside,
    CutLeftOpen { ends: u32 },
    LeftOpen { sides: u32 },
}

/// How a body stands off the one a file kept, as the cache keeps it.
#[derive(Clone, Copy, Serialize, Deserialize)]
pub(super) enum CachedChange {
    Volume { saved: f64, now: f64 },
    Gone { saved: f64 },
    Added { now: f64 },
}

/// A warning kept beside a node, as the cache keeps it.
#[derive(Clone, Copy, Serialize, Deserialize)]
pub(super) enum CachedKept {
    KeptAsItCame,
}

impl CachedNote {
    /// The stored form of `note`.
    pub(super) fn of(note: &NodeNote) -> CachedNote {
        match note {
            NodeNote::Landing(LandingNote::SteppedBack { by }) => CachedNote::SteppedBack { share: by.share },
            NodeNote::Landing(LandingNote::EdgesDropped { asked, dropped }) => {
                CachedNote::EdgesDropped { asked: *asked, dropped: dropped.clone() }
            }
            NodeNote::Landing(LandingNote::RanOut { over }) => CachedNote::RanOut { share: over.share },
            // a body kept as it came is held as built, with the warning of it kept: the reason the door gave is not
            // held, and opened again it is not laid anew
            NodeNote::Landing(LandingNote::KeptAsItCame { .. }) => CachedNote::Kept(CachedKept::KeptAsItCame),
            NodeNote::Landing(LandingNote::InnerRoundingSharp { edges }) => {
                CachedNote::InnerRoundingSharp { edges: *edges }
            }
            NodeNote::Landing(LandingNote::KeptOnSurface { contours }) => {
                CachedNote::KeptOnSurface { contours: *contours }
            }
            NodeNote::Landing(LandingNote::CutLeftOpen { ends }) => CachedNote::CutLeftOpen { ends: *ends },
            NodeNote::Landing(LandingNote::LeftOpen { sides }) => CachedNote::LeftOpen { sides: *sides },
            NodeNote::FoundByPlace { was, now } => CachedNote::FoundByPlace { was: *was, now: *now },
            NodeNote::ContoursLost { asked, lost } => CachedNote::ContoursLost { asked: *asked, lost: *lost },
            NodeNote::SeatLost => CachedNote::SeatLost,
            NodeNote::SeatAside => CachedNote::SeatAside,
            NodeNote::RebuiltOtherwise { slot, change } => {
                let change = match *change {
                    BodyChange::Volume { saved, now } => CachedChange::Volume { saved: saved.mm3, now: now.mm3 },
                    BodyChange::Gone { saved } => CachedChange::Gone { saved: saved.mm3 },
                    BodyChange::Added { now } => CachedChange::Added { now: now.mm3 },
                };
                CachedNote::RebuiltOtherwise { slot: slot.index, change }
            }
            NodeNote::Kept(kept) => CachedNote::Kept(match *kept {
                KeptNote::KeptAsItCame => CachedKept::KeptAsItCame,
            }),
        }
    }

    /// The note read back.
    pub(super) fn read(self) -> NodeNote {
        match self {
            CachedNote::SteppedBack { share } => NodeNote::Landing(LandingNote::SteppedBack { by: Relative { share } }),
            CachedNote::EdgesDropped { asked, dropped } => {
                NodeNote::Landing(LandingNote::EdgesDropped { asked, dropped })
            }
            CachedNote::RanOut { share } => NodeNote::Landing(LandingNote::RanOut { over: Relative { share } }),
            CachedNote::FoundByPlace { was, now } => NodeNote::FoundByPlace { was, now },
            CachedNote::ContoursLost { asked, lost } => NodeNote::ContoursLost { asked, lost },
            CachedNote::SeatLost => NodeNote::SeatLost,
            CachedNote::SeatAside => NodeNote::SeatAside,
            CachedNote::RebuiltOtherwise { slot, change } => NodeNote::RebuiltOtherwise {
                slot: BodySlot { index: slot },
                change: match change {
                    CachedChange::Volume { saved, now } => {
                        BodyChange::Volume { saved: Volume::mm3(saved), now: Volume::mm3(now) }
                    }
                    CachedChange::Gone { saved } => BodyChange::Gone { saved: Volume::mm3(saved) },
                    CachedChange::Added { now } => BodyChange::Added { now: Volume::mm3(now) },
                },
            },
            CachedNote::InnerRoundingSharp { edges } => NodeNote::Landing(LandingNote::InnerRoundingSharp { edges }),
            CachedNote::CutLeftOpen { ends } => NodeNote::Landing(LandingNote::CutLeftOpen { ends }),
            CachedNote::LeftOpen { sides } => NodeNote::Landing(LandingNote::LeftOpen { sides }),
            CachedNote::KeptOnSurface { contours } => NodeNote::Landing(LandingNote::KeptOnSurface { contours }),
            CachedNote::Kept(kept) => NodeNote::Kept(match kept {
                CachedKept::KeptAsItCame => KeptNote::KeptAsItCame,
            }),
        }
    }
}
