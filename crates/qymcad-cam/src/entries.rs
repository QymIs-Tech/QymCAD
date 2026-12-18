//! HOW AN OPERATION GETS INTO THE MATERIAL AND OUT OF IT, as the document keeps it: the way down, the leads of a
//! contour, the place it begins at. The one job owned here: those shapes, what a file that does not say them means, and
//! each made the checked input of the toolpath.

use qymcad_math::{Angle, Length, Point3};
use qymcad_toolpath::{Entry, EntrySlope, HelixEntry, InputRefusal, Lead, LeadSize};
use serde::{Deserialize, Serialize};

use crate::PartCopyId;

/// How a pass comes onto its course or goes off it, on the side away from the wall.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub enum OpLead {
    /// Straight at the course or up off it.
    #[default]
    Direct,
    /// A straight line of this length, square to the course.
    Straight {
        /// The length.
        length: Length,
    },
    /// A quarter circle of this radius, tangent to the course.
    Arc {
        /// The radius.
        radius: Length,
    },
}

impl OpLead {
    /// The lead as the toolpath takes it.
    ///
    /// # Errors
    ///
    /// The refusal of [`LeadSize::new`].
    pub fn lead(self) -> Result<Lead, InputRefusal> {
        Ok(match self {
            OpLead::Direct => Lead::Direct,
            OpLead::Straight { length } => Lead::Straight(LeadSize::new(length)?),
            OpLead::Arc { radius } => Lead::Arc(LeadSize::new(radius)?),
        })
    }

    /// Whether there is none, which a file does not say.
    pub(crate) fn is_direct(&self) -> bool {
        *self == OpLead::Direct
    }
}

/// How the cutter of an operation goes down into the material.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub enum OpEntry {
    /// Down a slope of this angle from the level, along its lead or its course.
    Ramp {
        /// The angle.
        slope: Angle,
    },
    /// Down a helix beside its course.
    Helix {
        /// The radius the centre of the cutter goes round by.
        radius: Length,
        /// The angle from the level.
        slope: Angle,
    },
    /// Straight down: a cutter that cuts at its middle, or a hole drilled there before.
    Plunge,
}

impl Default for OpEntry {
    /// What an operation is entered by until the person says: the slope an end mill takes in most materials.
    fn default() -> OpEntry {
        OpEntry::Ramp { slope: EntrySlope::DEFAULT.angle() }
    }
}

impl OpEntry {
    /// The way down as the toolpath takes it.
    ///
    /// # Errors
    ///
    /// The refusal of [`EntrySlope::new`] or of [`HelixEntry::new`].
    pub fn entry(self) -> Result<Entry, InputRefusal> {
        Ok(match self {
            OpEntry::Plunge => Entry::Plunge,
            OpEntry::Ramp { slope } => Entry::Ramp(EntrySlope::new(slope)?),
            OpEntry::Helix { radius, slope } => Entry::Helix(HelixEntry::new(radius, EntrySlope::new(slope)?)?),
        })
    }

    /// Whether it is the one a file does not say.
    pub(crate) fn is_usual(&self) -> bool {
        *self == OpEntry::default()
    }
}

/// THE PLACE A CONTOUR BEGINS NEAREST TO, picked on a copy: kept in the frame of the copy, so it goes with the part
/// wherever that is laid.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct OpStart {
    /// The part it was picked on.
    pub part: PartCopyId,
    /// Where, in the frame of its copy.
    pub at: Point3,
}

/// Whether a pocket is cleared by rings, which a file does not say.
#[expect(clippy::trivially_copy_pass_by_ref, reason = "the shape `skip_serializing_if` calls")]
pub(crate) fn by_rings(clearing: &qymcad_toolpath::ClearBy) -> bool {
    *clearing == qymcad_toolpath::ClearBy::default()
}

/// Whether what is done at the corners is what a file does not say.
#[expect(clippy::trivially_copy_pass_by_ref, reason = "the shape `skip_serializing_if` calls")]
pub(crate) fn rounded(corners: &qymcad_toolpath::InnerCorners) -> bool {
    *corners == qymcad_toolpath::InnerCorners::default()
}
