//! The cutter a 2D strategy works with, and the number a controller knows a tool by.
//!
//! A flat end mill is the one shape of the first strategies: its tip is flat, so the cutter at a Z cuts a disc of its
//! diameter at that Z, and the profile is the curve its centre runs on, offset from the part by its radius. The other
//! tips (ball, bull nose, V, drill) join as their own types when a strategy reads them; the shape of a tip is then one
//! door shared by every reader.

use qymcad_math::Length;

use crate::InputRefusal;
use crate::input::positive;

/// The sizes a flat end mill is made from.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FlatEndMillSize {
    /// The cutting diameter.
    pub diameter: Length,
    /// How many flutes cut.
    pub flutes: u32,
    /// How long the flutes run up from the tip: the deepest wall the cutter cuts without rubbing its shank.
    pub flute_length: Length,
}

/// A flat end mill: diameter and flute length above zero, at least one flute. Made only by [`FlatEndMill::new`].
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FlatEndMill {
    size: FlatEndMillSize,
}

impl FlatEndMill {
    /// The end mill of `size`.
    ///
    /// # Errors
    ///
    /// [`InputRefusal::DiameterNotPositive`], [`InputRefusal::NoFlutes`] and [`InputRefusal::FluteLengthNotPositive`]
    /// for the size that breaks its rule.
    pub fn new(size: FlatEndMillSize) -> Result<FlatEndMill, InputRefusal> {
        if !positive(size.diameter.mm) {
            return Err(InputRefusal::DiameterNotPositive { diameter: size.diameter });
        }
        if size.flutes == 0 {
            return Err(InputRefusal::NoFlutes);
        }
        if !positive(size.flute_length.mm) {
            return Err(InputRefusal::FluteLengthNotPositive { flute_length: size.flute_length });
        }
        Ok(FlatEndMill { size })
    }

    /// The cutting diameter.
    #[must_use]
    pub fn diameter(self) -> Length {
        self.size.diameter
    }

    /// Half the cutting diameter: how far the centre of the cutter stands from the wall it cuts.
    #[must_use]
    pub fn radius(self) -> Length {
        Length::mm(0.5 * self.size.diameter.mm)
    }

    /// How many flutes cut.
    #[must_use]
    pub fn flutes(self) -> u32 {
        self.size.flutes
    }

    /// How long the flutes run up from the tip.
    #[must_use]
    pub fn flute_length(self) -> Length {
        self.size.flute_length
    }
}

/// The number a controller knows a tool by (`T1`): one or more. Made only by [`ToolNumber::new`]. How high a number a
/// controller takes is a rule of its post.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct ToolNumber {
    number: u32,
}

impl ToolNumber {
    /// The tool number `number`.
    ///
    /// # Errors
    ///
    /// [`InputRefusal::ToolNumberZero`] for zero: `T0` empties the spindle on the controllers that read it at all.
    pub fn new(number: u32) -> Result<ToolNumber, InputRefusal> {
        if number == 0 { Err(InputRefusal::ToolNumberZero) } else { Ok(ToolNumber { number }) }
    }

    /// The number.
    #[must_use]
    pub fn get(self) -> u32 {
        self.number
    }
}
