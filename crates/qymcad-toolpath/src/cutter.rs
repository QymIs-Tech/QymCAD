//! THE CUTTERS A LIBRARY KEEPS: the kind of a tool with its own named sizes - a flat end mill, a ball end mill, a bull
//! nose, a V-bit, a chamfer mill, a twist drill - its class of cutting data and the jobs it serves. The one job owned
//! here: what a cutter is and the check of its sizes, so a library file, a copy in a document and a strategy hold the
//! same law. A strategy cuts with the end mill or the drill a cutter is ([`CutterShape::end_mill`],
//! [`CutterShape::twist_drill`]); the other tips are read by the cutting data until a strategy reads them.

use qymcad_math::{Angle, Length, tol};
use serde::{Deserialize, Serialize};

use crate::sweep::{Bottom, CutterSwept};
use crate::tool::{cone_rise, flutes_checked, within_straight};
use crate::{EndMill, FlatEndMillSize, InputRefusal, ToolDiameter, TwistDrill, TwistDrillSize};

/// The kind of a cutter with its sizes.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub enum CutterShape {
    /// A flat end mill.
    FlatEnd(FlatEndMillSize),
    /// A ball end mill: the tip a half sphere of the diameter.
    BallEnd(RoundTipSize),
    /// A bull nose: flat with a round corner.
    BullNose(BullNoseSize),
    /// A V-bit: a cone of its included angle from a flat of the tip, cutting by its point along a line.
    VBit(ConeSize),
    /// A chamfer mill: the same cone, cutting by its flank along an edge.
    Chamfer(ConeSize),
    /// A twist drill.
    Drill(DrillSize),
}

/// The sizes of a cutter with a round tip.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct RoundTipSize {
    /// The cutting diameter.
    pub diameter: Length,
    /// How many flutes cut.
    pub flutes: u32,
    /// How long the flutes run up from the tip.
    pub flute_length: Length,
}

/// The sizes of a bull nose.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct BullNoseSize {
    /// The diameter, the flutes and the flute length.
    pub size: RoundTipSize,
    /// The radius of the corner: above zero, at most half the diameter.
    pub corner: Length,
}

/// The sizes of a cone cutter.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct ConeSize {
    /// The widest cutting diameter.
    pub diameter: Length,
    /// The whole angle between its flanks: above 0, under 180 deg (60 and 90 deg are common).
    pub included: Angle,
    /// The flat at its point: zero for a sharp point, under the diameter.
    pub tip: Length,
    /// How many flutes cut.
    pub flutes: u32,
}

/// The sizes of a drill: what a drilling keeps of it, and its flutes.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct DrillSize {
    /// The diameter, the point and the flute length: checked by [`TwistDrill::new`].
    pub size: TwistDrillSize,
    /// How many flutes cut (two on a twist drill).
    pub flutes: u32,
}

/// The class of a cutter a material's cutting data is kept by: kinds of one class cut alike.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum CutterClass {
    /// Flat and bull nose of two flutes or more: the side and the end along a wall and a floor.
    EndMill,
    /// A flat end mill of one flute: the wide gullet of plastics and aluminium.
    SingleFlute,
    /// A flat end mill whose flutes push the chips up at its tip and down above it: clean on both faces of a sheet, the
    /// chips packed in the cut.
    Compression,
    /// Ball: a tip that stands still at its centre.
    Ball,
    /// V-bit, chamfer: a cone along a line or an edge.
    Cone,
    /// Drill: the point down an axis.
    Drill,
}

/// A job a cutter may do: what an operation asks of its cutter.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CutterUse {
    /// Along a wall: a contour, a slot.
    Wall,
    /// Over a floor: a pocket, a facing.
    Floor,
    /// Along a line at a depth: an engraving.
    Engrave,
    /// Down an axis: a drilling.
    Hole,
}

impl CutterClass {
    /// The class whose data stand in for those of this one where a material has none: one that asks no thinner a chip
    /// of it. A compression cutter takes a thinner chip than any other, so nothing stands in for its own data.
    #[must_use]
    pub fn stands_in(self) -> Option<CutterClass> {
        match self {
            CutterClass::SingleFlute | CutterClass::Ball => Some(CutterClass::EndMill),
            CutterClass::EndMill | CutterClass::Compression | CutterClass::Cone | CutterClass::Drill => None,
        }
    }
}

impl CutterShape {
    /// The class its cutting data is kept by, as its sizes tell it; which way its chips go tells the rest
    /// ([`crate::ToolRecord::class`]).
    #[must_use]
    pub fn class(&self) -> CutterClass {
        match self {
            CutterShape::FlatEnd(size) if size.flutes == 1 => CutterClass::SingleFlute,
            CutterShape::FlatEnd(_) | CutterShape::BullNose(_) => CutterClass::EndMill,
            CutterShape::BallEnd(_) => CutterClass::Ball,
            CutterShape::VBit(_) | CutterShape::Chamfer(_) => CutterClass::Cone,
            CutterShape::Drill(_) => CutterClass::Drill,
        }
    }

    /// WHETHER IT MAY DO `job`: the one table, for the check of an operation and for the list of its bar alike. Every
    /// end mill serves a wall; a floor one with a flat at its tip, for a tip round to its centre leaves it in ridges;
    /// every end mill and cone a line - it runs with its centre on it - and a drill a hole.
    #[must_use]
    pub fn serves(&self, job: CutterUse) -> bool {
        match job {
            CutterUse::Wall => {
                matches!(self, CutterShape::FlatEnd(_) | CutterShape::BallEnd(_) | CutterShape::BullNose(_))
            }
            CutterUse::Floor => match self {
                CutterShape::FlatEnd(_) => true,
                CutterShape::BullNose(size) => size.size.diameter.mm / 2.0 - size.corner.mm > tol::SAME_POINT.mm,
                CutterShape::BallEnd(_) | CutterShape::VBit(_) | CutterShape::Chamfer(_) | CutterShape::Drill(_) => {
                    false
                }
            },
            CutterUse::Engrave => !matches!(self, CutterShape::Drill(_)),
            CutterUse::Hole => matches!(self, CutterShape::Drill(_)),
        }
    }

    /// WHETHER IT CUTS AT ITS CENTRE, so it may be fed straight down into material: a drill and a point do, and so
    /// does a ball; a flat end mill and a bull nose are ground so only when their maker says so, which no size of
    /// theirs tells.
    #[must_use]
    pub fn cuts_at_centre(&self) -> bool {
        match self {
            CutterShape::Drill(_) | CutterShape::VBit(_) | CutterShape::Chamfer(_) | CutterShape::BallEnd(_) => true,
            CutterShape::FlatEnd(_) | CutterShape::BullNose(_) => false,
        }
    }

    /// The cutting diameter: the D of every rate.
    #[must_use]
    pub fn diameter(&self) -> Length {
        match self {
            CutterShape::FlatEnd(size) => size.diameter,
            CutterShape::BallEnd(size) => size.diameter,
            CutterShape::BullNose(size) => size.size.diameter,
            CutterShape::VBit(size) | CutterShape::Chamfer(size) => size.diameter,
            CutterShape::Drill(size) => size.size.diameter,
        }
    }

    /// THE CUTTER AS THE STOCK SEES IT when it is swept: its radius and its bottom. Of a cutter its check takes
    /// ([`CutterShape::refused`]): the corner and the tip of one it refuses may be wider than the cutter.
    #[must_use]
    pub fn swept(&self) -> CutterSwept {
        let half = |size: Length| Length::mm(size.mm / 2.0);
        let radius = half(self.diameter());
        let bottom = match self {
            CutterShape::FlatEnd(_) => Bottom::Flat,
            CutterShape::BallEnd(_) => Bottom::Rounded { corner: radius },
            CutterShape::BullNose(size) => Bottom::Rounded { corner: size.corner },
            CutterShape::VBit(size) | CutterShape::Chamfer(size) => {
                Bottom::Pointed { tip: half(size.tip), rise: cone_rise(size.included) }
            }
            CutterShape::Drill(size) => Bottom::Pointed { tip: Length::mm(0.0), rise: cone_rise(size.size.tip_angle) },
        };
        CutterSwept { radius, bottom }
    }

    /// How long its flutes run up from the tip; `None` of a cone, which cuts by its flanks.
    #[must_use]
    pub fn flute_length(&self) -> Option<Length> {
        match self {
            CutterShape::FlatEnd(size) => Some(size.flute_length),
            CutterShape::BallEnd(size) => Some(size.flute_length),
            CutterShape::BullNose(size) => Some(size.size.flute_length),
            CutterShape::Drill(size) => Some(size.size.flute_length),
            CutterShape::VBit(_) | CutterShape::Chamfer(_) => None,
        }
    }

    /// How many flutes cut: the z of a feed per tooth.
    #[must_use]
    pub fn flutes(&self) -> u32 {
        match self {
            CutterShape::FlatEnd(size) => size.flutes,
            CutterShape::BallEnd(size) => size.flutes,
            CutterShape::BullNose(size) => size.size.flutes,
            CutterShape::VBit(size) | CutterShape::Chamfer(size) => size.flutes,
            CutterShape::Drill(size) => size.flutes,
        }
    }

    /// WHY THE SIZES ARE NO CUTTER: the first rule of its kind they break, or `None`. An end mill by
    /// [`CutterShape::end_mill`], a drill by [`TwistDrill::new`], a cone by the same rules of diameter and flutes and
    /// its own.
    #[must_use]
    pub fn refused(&self) -> Option<InputRefusal> {
        match self {
            CutterShape::FlatEnd(_) | CutterShape::BallEnd(_) | CutterShape::BullNose(_) => self.end_mill().err(),
            CutterShape::VBit(size) | CutterShape::Chamfer(size) => cone_refused(*size),
            CutterShape::Drill(size) => TwistDrill::new(size.size).err().or_else(|| flutes_checked(size.flutes).err()),
        }
    }

    /// THE END MILL a strategy of walls and floors cuts with: a ball one rounded by its whole radius.
    ///
    /// # Errors
    ///
    /// [`InputRefusal::NotEndMill`] for a cutter of another kind; the refusal of [`EndMill::new`] and of
    /// [`EndMill::with_corner`].
    pub fn end_mill(&self) -> Result<EndMill, InputRefusal> {
        match self {
            CutterShape::FlatEnd(size) => EndMill::new(*size),
            CutterShape::BallEnd(size) => {
                EndMill::new(round_size(*size)).and_then(|mill| mill.with_corner(mill.radius()))
            }
            CutterShape::BullNose(size) => EndMill::new(round_size(size.size))?.with_corner(size.corner),
            CutterShape::VBit(_) | CutterShape::Chamfer(_) | CutterShape::Drill(_) => Err(InputRefusal::NotEndMill),
        }
    }

    /// THE CUTTER RUN WITH ITS CENTRE ON A LINE, as the strategy of a line takes it: the end mill it is; of a cone the
    /// flat one it fits in - its diameter, its flutes, and how deep it cuts: the height of the cone.
    ///
    /// # Errors
    ///
    /// [`InputRefusal::NotEndMill`] for a drill; the refusal of the sizes of the cutter.
    pub fn on_a_line(&self) -> Result<EndMill, InputRefusal> {
        let (CutterShape::VBit(size) | CutterShape::Chamfer(size)) = self else { return self.end_mill() };
        if let Some(refused) = self.refused() {
            return Err(refused);
        }
        let height = (size.diameter.mm - size.tip.mm) / 2.0 * cone_rise(size.included);
        EndMill::new(FlatEndMillSize { diameter: size.diameter, flutes: size.flutes, flute_length: Length::mm(height) })
    }

    /// THE TWIST DRILL a drilling cuts with.
    ///
    /// # Errors
    ///
    /// [`InputRefusal::NotTwistDrill`] for a cutter of another kind; the refusal of [`TwistDrill::new`].
    pub fn twist_drill(&self) -> Result<TwistDrill, InputRefusal> {
        match self {
            CutterShape::Drill(size) => TwistDrill::new(size.size),
            CutterShape::FlatEnd(_)
            | CutterShape::BallEnd(_)
            | CutterShape::BullNose(_)
            | CutterShape::VBit(_)
            | CutterShape::Chamfer(_) => Err(InputRefusal::NotTwistDrill),
        }
    }
}

/// The sizes of a cutter with a round tip as those of the flat end mill it fits in.
fn round_size(size: RoundTipSize) -> FlatEndMillSize {
    FlatEndMillSize { diameter: size.diameter, flutes: size.flutes, flute_length: size.flute_length }
}

/// A cone: its diameter, at least one flute, its angle above 0 and under 180 deg, its tip from zero to under the
/// diameter.
fn cone_refused(size: ConeSize) -> Option<InputRefusal> {
    if let Err(refusal) = ToolDiameter::new(size.diameter) {
        return Some(refusal);
    }
    if let Err(refusal) = flutes_checked(size.flutes) {
        return Some(refusal);
    }
    if !within_straight(size.included) {
        return Some(InputRefusal::IncludedAngleOutOfRange { angle: size.included });
    }
    let fits = size.tip.mm.is_finite() && size.tip.mm >= 0.0 && size.tip.mm < size.diameter.mm;
    (!fits).then_some(InputRefusal::TipPastDiameter { tip: size.tip, diameter: size.diameter })
}
