//! What an operation means to do to the volume of its body, and the one rule that judges whether it did. The one job
//! owned here is "did the result do what was asked": the implementation measures the body before and after, calls
//! [`judge_intent`], and turns its answer into the refusal. Before this rule five places judged "removed nothing" with
//! five thresholds, and a revolve cut, a hole beside its face and a thickening grown into the body landed green having
//! done nothing.
//!
//! | Intent | Accepted when | Refused with |
//! | --- | --- | --- |
//! | [`Intent::AddsVolume`] | it grew past the threshold | [`RefusalReason::NothingAdded`] |
//! | [`Intent::RemovesVolumeInside`] | it shrank past the threshold, or held no volume (a sheet) | [`RefusalReason::NothingRemoved`] |
//! | [`Intent::KeepsVolumeInside`] | some volume is left above the floor | [`RefusalReason::NothingInCommon`] |
//! | [`Intent::SplitsInto`] | the result has exactly the pieces asked | [`RefusalReason::SplitPieceCount`] |
//! | [`Intent::ChangesFaces`] | always (the faces are the effect; the work refuses itself) | - |
//! | [`Intent::Places`] | always (the body is moved or copied as it is) | - |
//!
//! The threshold is the larger of [`tol::VOLUME_FLOOR`] and [`tol::CUT_TOUCH`] of the tool the operation brings, when it
//! brings one. Readings to a percent that already show the intent met spare the exact ones ([`met_to_a_percent`]).

use serde::{Deserialize, Serialize};

use qymcad_math::tol;

use crate::{PieceCount, RefusalReason, Volume};

/// What an operation means to do to its body. Declared by the operation before it runs, so the field, the preview,
/// Apply and the rebuild judge the same thing.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Intent {
    /// The body gains material: a new body, a join, a boss, a rib, a thickening.
    AddsVolume,
    /// Material inside the tool is taken out: a cut, a hole, a groove, an inward shell.
    RemovesVolumeInside,
    /// Only the material inside the tool is kept: an intersection.
    KeepsVolumeInside,
    /// The body falls into exactly this many solids: a split.
    SplitsInto {
        /// The pieces asked.
        pieces: PieceCount,
    },
    /// The faces change and the volume may go either way: a blend, a draft, a split of faces, a removal of faces, the
    /// surface layer, a recognised mesh, an import.
    ChangesFaces,
    /// The body is moved, mirrored or copied as it is.
    Places,
}

/// The tool an operation brings, measured before it meets the body.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub enum ToolVolume {
    /// The operation brings no tool (a shell, a thickening, a push), or the reading is of a result.
    NoTool,
    /// The volume of the tool.
    Of(Volume),
}

/// A body measured for the intent check: its exact volume, how many solids it is, and the tool the operation brings.
/// The reading before an operation carries the tool; the reading after carries [`ToolVolume::NoTool`], and the tool
/// of an after-reading is not read.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct VolumeReading {
    /// The exact volume (zero for no body yet, and for a sheet).
    pub volume: Volume,
    /// How many solids.
    pub pieces: PieceCount,
    /// The tool brought.
    pub tool: ToolVolume,
}

impl VolumeReading {
    /// No body yet: what a new body is measured against.
    pub const NOTHING: VolumeReading =
        VolumeReading { volume: Volume::ZERO, pieces: PieceCount { pieces: 0 }, tool: ToolVolume::NoTool };
}

/// A body measured on both sides of an operation: the reading before carries the tool, the reading after the result.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct VolumeChange {
    /// The body before the operation, with the tool it brings.
    pub before: VolumeReading,
    /// The result.
    pub after: VolumeReading,
}

/// Whether the result did what the intent asked. Pure, so the implementation and the checks judge by one rule.
///
/// # Errors
///
/// The refusal the table of the module gives for an intent the result did not meet.
pub fn judge_intent(intent: Intent, change: VolumeChange) -> Result<(), RefusalReason> {
    let VolumeChange { before, after } = change;
    let threshold = threshold(before);
    let grown = after.volume.mm3 - before.volume.mm3;
    match intent {
        Intent::AddsVolume if grown > threshold => Ok(()),
        Intent::AddsVolume => Err(RefusalReason::NothingAdded { before: before.volume, after: after.volume }),
        Intent::RemovesVolumeInside if -grown > threshold => Ok(()),
        // a sheet holds no volume to take: a cut of it is judged by its faces, as the released rule let it pass
        Intent::RemovesVolumeInside if before.volume.mm3 <= tol::VOLUME_FLOOR.mm3 => Ok(()),
        Intent::RemovesVolumeInside => {
            Err(RefusalReason::NothingRemoved { before: before.volume, after: after.volume })
        }
        Intent::KeepsVolumeInside if after.volume.mm3 > tol::VOLUME_FLOOR.mm3 => Ok(()),
        Intent::KeepsVolumeInside => Err(RefusalReason::NothingInCommon),
        Intent::SplitsInto { pieces } if after.pieces == pieces => Ok(()),
        Intent::SplitsInto { pieces } => Err(RefusalReason::SplitPieceCount { asked: pieces, got: after.pieces }),
        Intent::ChangesFaces | Intent::Places => Ok(()),
    }
}

/// WHETHER READINGS TO A PERCENT ALREADY SHOW THE INTENT MET: each body read to a percent of its volume, what the
/// operation took or added is known to a percent of the two together; past the threshold by more than that it did what
/// was asked, and no exact volume is needed to say so. `false` asks the exact readings, which alone refuse
/// ([`judge_intent`]); how far a reading stands off is [`tol::ROUGH_VOLUME`].
#[must_use]
pub fn met_to_a_percent(intent: Intent, rough: VolumeChange) -> bool {
    let VolumeChange { before, after } = rough;
    // a reading r within the share s of the exact e holds e <= r / (1 - s), so e stands off r by at most r s / (1 - s);
    // the threshold, read from the body, is taken as large as the exact body may be
    let off = tol::ROUGH_VOLUME.share / (1.0 - tol::ROUGH_VOLUME.share);
    let error = off * (before.volume.mm3.abs() + after.volume.mm3.abs());
    let threshold = threshold(before) * (1.0 + off);
    let grown = after.volume.mm3 - before.volume.mm3;
    match intent {
        Intent::AddsVolume => grown - error > threshold,
        Intent::RemovesVolumeInside => -grown - error > threshold,
        Intent::KeepsVolumeInside => after.volume.mm3 - error > tol::VOLUME_FLOOR.mm3,
        Intent::SplitsInto { pieces } => after.pieces == pieces,
        Intent::ChangesFaces | Intent::Places => true,
    }
}

/// The smallest change of volume that counts, in mm^3: a share of the tool or of the body, whichever is smaller. A
/// touch takes a sliver of both; a tool far larger than the body it cuts takes a real part of the body and a sliver of
/// itself. Measured: a block of 40 x 40 x 80 taking a quarter, 117.8 mm^3, out of a cylinder of R5 x 6 was judged
/// a touch by the tool's share alone (128 mm^3).
fn threshold(before: VolumeReading) -> f64 {
    match before.tool {
        ToolVolume::NoTool => tol::VOLUME_FLOOR.mm3,
        ToolVolume::Of(tool) => {
            let body = before.volume.mm3.abs();
            let smaller = if body > tol::VOLUME_FLOOR.mm3 { tool.mm3.abs().min(body) } else { tool.mm3.abs() };
            tol::VOLUME_FLOOR.mm3.max(tol::CUT_TOUCH.share * smaller)
        }
    }
}
