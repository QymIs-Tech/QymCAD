//! Numbers that carry their meaning: a length in millimetres, an angle, a share of a whole.
//!
//! An angle is stored in radians and built only through [`Angle::degrees`] or [`Angle::radians`], so the program has
//! one place where degrees (what the person types and the document stores) meet radians (what trigonometry wants).

use serde::{Deserialize, Serialize};

/// A length in millimetres.
#[derive(Clone, Copy, Debug, PartialEq, PartialOrd, Default, Serialize, Deserialize)]
pub struct Length {
    /// Millimetres.
    pub mm: f64,
}

/// An angle. Built from degrees or radians; read back in either. A document the program writes holds it in radians,
/// `(radians: 1.0471975511965976)`; a library of cutters, and a file a person keeps by hand, in degrees,
/// `(degrees: 60.0)`; both read.
#[derive(Clone, Copy, Debug, PartialEq, PartialOrd, Default, Serialize, Deserialize)]
#[serde(from = "AngleFile")]
pub struct Angle {
    radians: f64,
}

/// An angle as a file may write it.
#[derive(Deserialize)]
#[serde(untagged)]
enum AngleFile {
    /// `(radians: ..)`, as the program writes it.
    Radians {
        /// The angle in radians.
        radians: f64,
    },
    /// `(degrees: ..)`, as a person may.
    Degrees {
        /// The angle in degrees.
        degrees: f64,
    },
}

impl From<AngleFile> for Angle {
    fn from(file: AngleFile) -> Angle {
        match file {
            AngleFile::Radians { radians } => Angle { radians },
            AngleFile::Degrees { degrees } => Angle::degrees(degrees),
        }
    }
}

/// A volume in cubic millimetres. A sheet has none.
#[derive(Clone, Copy, Debug, PartialEq, PartialOrd, Default, Serialize, Deserialize)]
pub struct Volume {
    /// Cubic millimetres.
    pub mm3: f64,
}

impl Volume {
    /// No volume.
    pub const ZERO: Volume = Volume { mm3: 0.0 };

    /// A volume of `mm3` cubic millimetres.
    #[must_use]
    pub const fn mm3(mm3: f64) -> Volume {
        Volume { mm3 }
    }

    /// WHETHER THIS VOLUME STANDS WITHIN `within` OF `other`, the share taken of `other`: the one test of two volumes
    /// held the same - a body rebuilt as the file kept it, the copy of a part against its body now. Against no volume
    /// only no volume stands.
    #[must_use]
    pub fn stands_within(self, other: Volume, within: Relative) -> bool {
        (self.mm3 - other.mm3).abs() <= within.share * other.mm3.abs().max(f64::MIN_POSITIVE)
    }
}

/// A share of a whole: 0.02 is two per cent. Used where a tolerance scales with the size of what it measures.
#[derive(Clone, Copy, Debug, PartialEq, PartialOrd, Default, Serialize, Deserialize)]
pub struct Relative {
    /// The share, 1.0 = the whole.
    pub share: f64,
}

impl Length {
    /// A length of `mm` millimetres.
    #[must_use]
    pub const fn mm(mm: f64) -> Length {
        Length { mm }
    }
}

impl Angle {
    /// The zero angle.
    pub const ZERO: Angle = Angle { radians: 0.0 };
    /// A half turn.
    pub const HALF_TURN: Angle = Angle { radians: core::f64::consts::PI };
    /// A whole turn.
    pub const TURN: Angle = Angle { radians: core::f64::consts::TAU };

    /// An angle of `degrees` degrees.
    #[must_use]
    pub fn degrees(degrees: f64) -> Angle {
        Angle { radians: degrees.to_radians() }
    }

    /// An angle of `radians` radians.
    #[must_use]
    pub const fn radians(radians: f64) -> Angle {
        Angle { radians }
    }

    /// The angle in degrees.
    #[must_use]
    pub fn to_degrees(self) -> f64 {
        self.radians.to_degrees()
    }

    /// The angle in radians.
    #[must_use]
    pub const fn to_radians(self) -> f64 {
        self.radians
    }

    /// The sine.
    #[must_use]
    pub fn sin(self) -> f64 {
        self.radians.sin()
    }

    /// The cosine.
    #[must_use]
    pub fn cos(self) -> f64 {
        self.radians.cos()
    }

    /// The same direction as an angle in [-pi, pi): the short way round from the zero direction, a half turn counted
    /// clockwise.
    #[must_use]
    pub fn signed(self) -> Angle {
        Angle {
            radians: (self.radians + core::f64::consts::PI).rem_euclid(core::f64::consts::TAU) - core::f64::consts::PI,
        }
    }
}

impl Relative {
    /// A share of `share` (1.0 = the whole).
    #[must_use]
    pub const fn of(share: f64) -> Relative {
        Relative { share }
    }

    /// This share of `whole`.
    #[must_use]
    pub fn of_length(self, whole: Length) -> Length {
        Length { mm: whole.mm * self.share }
    }
}
