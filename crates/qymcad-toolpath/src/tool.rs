//! The tools the strategies work with - the end mill and the twist drill - and the number a controller knows a tool by.
//!
//! An end mill cuts a wall by its side, so the profile and the pocket run its centre on curves offset from the part by
//! its radius; its floor it cuts by the flat of its tip, as wide as its corner leaves it: the whole diameter of a flat
//! end mill, less of a bull nose, none of a ball. A twist drill cuts a round hole of its diameter with a point that
//! reaches past it by its tip length.

use qymcad_math::{Angle, Length, tol};

use crate::InputRefusal;
use crate::input::positive;

/// The sizes a flat end mill is made from, as the record of an operation keeps them: checked by [`EndMill::new`].
#[derive(Clone, Copy, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct FlatEndMillSize {
    /// The cutting diameter.
    pub diameter: Length,
    /// How many flutes cut.
    pub flutes: u32,
    /// How long the flutes run up from the tip: the deepest wall the cutter cuts without rubbing its shank.
    pub flute_length: Length,
}

/// An end mill: diameter and flute length above zero, at least one flute, the corner of its tip from zero to its
/// radius. Made flat by [`EndMill::new`], rounded by [`EndMill::with_corner`].
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct EndMill {
    diameter: ToolDiameter,
    corner: Length,
    flutes: u32,
    flute_length: Length,
}

impl EndMill {
    /// The flat end mill of `size`.
    ///
    /// # Errors
    ///
    /// [`InputRefusal::DiameterNotPositive`], [`InputRefusal::NoFlutes`] and [`InputRefusal::FluteLengthNotPositive`]
    /// for the size that breaks its rule.
    pub fn new(size: FlatEndMillSize) -> Result<EndMill, InputRefusal> {
        let diameter = ToolDiameter::new(size.diameter)?;
        let flutes = flutes_checked(size.flutes)?;
        let flute_length = flute_checked(size.flute_length)?;
        Ok(EndMill { diameter, corner: Length::mm(0.0), flutes, flute_length })
    }

    /// The end mill with its corner rounded by `corner`: a bull nose, by its whole radius a ball.
    ///
    /// # Errors
    ///
    /// [`InputRefusal::CornerPastRadius`] for a corner not above zero or past the radius.
    pub fn with_corner(self, corner: Length) -> Result<EndMill, InputRefusal> {
        let radius = self.radius();
        if positive(corner.mm) && corner.mm <= radius.mm {
            Ok(EndMill { corner, ..self })
        } else {
            Err(InputRefusal::CornerPastRadius { corner, radius })
        }
    }

    /// The cutting diameter.
    #[must_use]
    pub fn diameter(self) -> ToolDiameter {
        self.diameter
    }

    /// Half the cutting diameter: how far the centre of the cutter stands from the wall it cuts.
    #[must_use]
    pub fn radius(self) -> Length {
        Length::mm(0.5 * self.diameter.length().mm)
    }

    /// The radius its corner is rounded by; zero of a flat one.
    #[must_use]
    pub fn corner(self) -> Length {
        self.corner
    }

    /// The radius of the flat of its tip: how far from its centre it cuts a floor level; zero of a ball.
    #[must_use]
    pub fn flat_radius(self) -> Length {
        Length::mm(self.radius().mm - self.corner.mm)
    }

    /// How many flutes cut.
    #[must_use]
    pub fn flutes(self) -> u32 {
        self.flutes
    }

    /// How long the flutes run up from the tip.
    #[must_use]
    pub fn flute_length(self) -> Length {
        self.flute_length
    }

    /// Whether it cuts `depth` deep.
    ///
    /// # Errors
    ///
    /// The refusal of [`DepthAsked::checked`].
    pub fn reaches(self, depth: Length) -> Result<(), InputRefusal> {
        DepthAsked { depth, flute_length: self.flute_length }.checked()
    }

    /// HOW FAR ITS CENTRE KEEPS FROM A WALL it cuts beside, leaving `stock` on it: its radius and the stock.
    ///
    /// # Errors
    ///
    /// [`InputRefusal::NotFinite`] for a stock not finite; [`InputRefusal::StockPastTool`] for a stock that takes the
    /// centre onto the wall or past it.
    pub fn keeps_off(self, stock: Length) -> Result<Length, InputRefusal> {
        if !stock.mm.is_finite() {
            return Err(InputRefusal::NotFinite);
        }
        let radius = self.radius();
        let keep = Length::mm(radius.mm + stock.mm);
        if keep.mm <= tol::SAME_POINT.mm { Err(InputRefusal::StockPastTool { stock, radius }) } else { Ok(keep) }
    }
}

/// The sizes a twist drill is made from, as the record of an operation keeps them: checked by [`TwistDrill::new`].
#[derive(Clone, Copy, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct TwistDrillSize {
    /// The diameter.
    pub diameter: Length,
    /// The whole angle of its point: 118 deg on a common drill, 135 deg on a split point.
    pub tip_angle: Angle,
    /// How deep it cuts at most.
    pub flute_length: Length,
}

/// A twist drill: diameter and flute length above zero, a point angle above 0 and under 180 deg. Made only by
/// [`TwistDrill::new`].
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TwistDrill {
    diameter: ToolDiameter,
    tip_angle: Angle,
    flute_length: Length,
}

impl TwistDrill {
    /// The drill of `size`.
    ///
    /// # Errors
    ///
    /// [`InputRefusal::DiameterNotPositive`], [`InputRefusal::FluteLengthNotPositive`] and
    /// [`InputRefusal::TipAngleOutOfRange`] for the size that breaks its rule.
    pub fn new(size: TwistDrillSize) -> Result<TwistDrill, InputRefusal> {
        let diameter = ToolDiameter::new(size.diameter)?;
        let flute_length = flute_checked(size.flute_length)?;
        if !within_straight(size.tip_angle) {
            return Err(InputRefusal::TipAngleOutOfRange { angle: size.tip_angle });
        }
        Ok(TwistDrill { diameter, tip_angle: size.tip_angle, flute_length })
    }

    /// The diameter.
    #[must_use]
    pub fn diameter(self) -> ToolDiameter {
        self.diameter
    }

    /// How far the point reaches past where the full diameter ends: the radius over the tangent of half the point
    /// angle - 0.30 of the diameter at 118 deg.
    #[must_use]
    pub fn tip_length(self) -> Length {
        Length::mm(self.diameter.length().mm / 2.0 * cone_rise(self.tip_angle))
    }

    /// How deep it cuts at most.
    #[must_use]
    pub fn flute_length(self) -> Length {
        self.flute_length
    }

    /// Whether it cuts `depth` deep.
    ///
    /// # Errors
    ///
    /// The refusal of [`DepthAsked::checked`].
    pub fn reaches(self, depth: Length) -> Result<(), InputRefusal> {
        DepthAsked { depth, flute_length: self.flute_length }.checked()
    }
}

/// How much higher a cone of the whole angle `included` stands for every mm off its axis: one over the tangent of half
/// the angle.
pub(crate) fn cone_rise(included: Angle) -> f64 {
    1.0 / (included.to_radians() / 2.0).tan()
}

/// How deep a tool of any tip is asked to cut, and how far up its flutes run.
#[derive(Clone, Copy)]
pub(crate) struct DepthAsked {
    /// How deep the tool is asked to cut.
    pub(crate) depth: Length,
    /// How far up its flutes run.
    pub(crate) flute_length: Length,
}

impl DepthAsked {
    /// Whether the depth stays within the flutes: past them the shank rubs the wall and the chips pack.
    ///
    /// # Errors
    ///
    /// [`InputRefusal::DeeperThanFlutes`].
    pub(crate) fn checked(self) -> Result<(), InputRefusal> {
        let DepthAsked { depth, flute_length } = self;
        if depth.mm > flute_length.mm + tol::SAME_POINT.mm {
            return Err(InputRefusal::DeeperThanFlutes { depth, flute_length });
        }
        Ok(())
    }
}

/// The flute length `length` of a tool of any tip, checked: finite and above zero.
pub(crate) fn flute_checked(length: Length) -> Result<Length, InputRefusal> {
    if positive(length.mm) { Ok(length) } else { Err(InputRefusal::FluteLengthNotPositive { flute_length: length }) }
}

/// The flutes `flutes` of a tool of any tip, checked: at least one.
pub(crate) fn flutes_checked(flutes: u32) -> Result<u32, InputRefusal> {
    if flutes == 0 { Err(InputRefusal::NoFlutes) } else { Ok(flutes) }
}

/// Whether `angle` - the point of a drill, the flanks of a cone - is above 0 and under a straight angle: a point of
/// 180 deg is flat and cuts no centre.
pub(crate) fn within_straight(angle: Angle) -> bool {
    let degrees = angle.to_degrees();
    degrees.is_finite() && degrees > 0.0 && degrees < STRAIGHT_DEGREES
}

/// A straight angle, deg.
const STRAIGHT_DEGREES: f64 = 180.0;

/// The cutting diameter of a tool of any tip: finite and above zero. Made only by [`ToolDiameter::new`]; a program
/// carries it with each tool change, for a post that writes it (a comment, a table of tools).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ToolDiameter {
    diameter: Length,
}

impl ToolDiameter {
    /// The diameter `diameter`.
    ///
    /// # Errors
    ///
    /// [`InputRefusal::DiameterNotPositive`] for a diameter not finite or not above zero.
    pub fn new(diameter: Length) -> Result<ToolDiameter, InputRefusal> {
        if positive(diameter.mm) {
            Ok(ToolDiameter { diameter })
        } else {
            Err(InputRefusal::DiameterNotPositive { diameter })
        }
    }

    /// The diameter.
    #[must_use]
    pub fn length(self) -> Length {
        self.diameter
    }
}

/// The number a controller knows a tool by (`T1`): from one to [`ToolNumber::MOST`]. Made only by [`ToolNumber::new`].
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct ToolNumber {
    number: u32,
}

impl ToolNumber {
    /// The highest number a tool takes: past the places of any changer, within the four digits every controller reads.
    pub const MOST: u32 = 9999;

    /// The tool number `number`.
    ///
    /// # Errors
    ///
    /// [`InputRefusal::ToolNumberPastMost`] past [`ToolNumber::MOST`]; [`InputRefusal::ToolNumberZero`] for zero: `T0`
    /// empties the spindle on the controllers that read it at all.
    pub fn new(number: u32) -> Result<ToolNumber, InputRefusal> {
        match number {
            0 => Err(InputRefusal::ToolNumberZero),
            1..=ToolNumber::MOST => Ok(ToolNumber { number }),
            _ => Err(InputRefusal::ToolNumberPastMost { most: ToolNumber::MOST }),
        }
    }

    /// The number.
    #[must_use]
    pub fn get(self) -> u32 {
        self.number
    }
}
