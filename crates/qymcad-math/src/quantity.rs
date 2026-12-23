//! Numbers that carry their meaning: a length in millimetres, an angle, a share of a whole.
//!
//! An angle is stored in radians and built only through [`Angle::degrees`] or [`Angle::radians`], so the program has
//! one place where degrees (what the person types and the document stores) meet radians (what trigonometry wants).

use std::fmt;

use serde::{Deserialize, Deserializer, Serialize};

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
#[serde(try_from = "AngleFile")]
pub struct Angle {
    radians: f64,
}

/// An angle as a file may write it: `(radians: ..)`, as the program does, or `(degrees: ..)`, as a person may. The two
/// are fields asked for by name. An untagged enum has the reader guess what each number is, and for a guess the text
/// reader looks through the whole rest of the file: a drawing of a few thousand curves then takes minutes to read.
#[derive(Deserialize)]
#[serde(rename = "Angle")]
struct AngleFile {
    /// The angle in radians, where the file gives it so.
    #[serde(default, deserialize_with = "bare")]
    radians: Option<f64>,
    /// The angle in degrees, where the file gives it so.
    #[serde(default, deserialize_with = "bare")]
    degrees: Option<f64>,
}

/// A FIELD A FILE MAY LEAVE OUT, READ AS IT STANDS: written bare, with no mark of an option around it. For the
/// `deserialize_with` of a field with a default.
///
/// # Errors
///
/// The error of the reader, for a value `T` does not read.
pub fn bare<'de, D: Deserializer<'de>, T: Deserialize<'de>>(read: D) -> Result<Option<T>, D::Error> {
    T::deserialize(read).map(Some)
}

/// Why the angle of a file does not read.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum AngleUnread {
    /// Neither degrees nor radians are given.
    Neither,
    /// Both are given, and which of them is meant is not known.
    Both,
}

impl fmt::Display for AngleUnread {
    fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        out.write_str(match self {
            AngleUnread::Neither => "an angle gives neither `radians` nor `degrees`",
            AngleUnread::Both => "an angle gives both `radians` and `degrees`",
        })
    }
}

impl TryFrom<AngleFile> for Angle {
    type Error = AngleUnread;

    fn try_from(file: AngleFile) -> Result<Angle, AngleUnread> {
        match (file.radians, file.degrees) {
            (Some(radians), None) => Ok(Angle { radians }),
            (None, Some(degrees)) => Ok(Angle::degrees(degrees)),
            (None, None) => Err(AngleUnread::Neither),
            (Some(_), Some(_)) => Err(AngleUnread::Both),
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
