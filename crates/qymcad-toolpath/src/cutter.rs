//! THE CUTTERS A LIBRARY KEEPS: the kind of a tool with its own named sizes - a flat end mill, a ball end mill, a bull
//! nose, a face mill, a V-bit, a chamfer mill, a twist drill, a spot drill, a tap, a reamer, a counterbore, a thread
//! mill - its class of cutting data and the jobs it serves. The one job owned here: what a cutter is and the check of
//! its sizes, so a library file, a copy in a document and a strategy hold the same law. A strategy cuts with the end
//! mill, the cone, the cutter of a hole or the thread mill a cutter is ([`CutterShape::end_mill`],
//! [`CutterShape::cone`], [`CutterShape::hole_cutter`], [`CutterShape::thread_mill`]).

use qymcad_curve2::thread::Hand;
use qymcad_math::{Angle, Length, tol};
use serde::{Deserialize, Serialize};

use crate::hole_cutter::{HoleCutter, Tap, ThreadMill};
use crate::sweep::{Bottom, CutterSwept};
use crate::tool::{DepthAsked, cone_rise, flutes_checked, within_straight};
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
    /// A ball that goes over into a cone up to the shank: reliefs and fine detail, stiff where a thin ball would bend.
    TaperedBall(TaperedBallSize),
    /// A V-bit: a cone of its included angle from a flat of the tip, cutting by its point along a line.
    VBit(ConeSize),
    /// A chamfer mill: the same cone, cutting by its flank along an edge.
    Chamfer(ConeSize),
    /// A twist drill.
    Drill(DrillSize),
    /// A spot drill, a countersink: a cone fed down an axis until it is as wide as asked at the mouth of a hole.
    Spot(ConeSize),
    /// A tap: the thread it cuts, fed one pitch a turn.
    Tap(TapSize),
    /// A reamer: a straight cutter fed into a drilled hole and out of it at the feed, to size it.
    Reamer(FlatEndMillSize),
    /// A counterbore: a flat-bottomed cutter fed down an axis to a flat floor.
    Counterbore(FlatEndMillSize),
    /// A thread mill: teeth of the profile of a thread round a body narrower than the hole, run round on a helix.
    ThreadMill(ThreadMillSize),
    /// A face mill: a wide body of inserts set at a lead angle, cutting a floor by their lower edges.
    FaceMill(FaceMillSize),
}

/// The sizes of a face mill.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct FaceMillSize {
    /// The cutting diameter at the floor: the D of its rates.
    pub diameter: Length,
    /// How many inserts cut: the z of a feed per tooth.
    pub inserts: u32,
    /// The angle of the edge of an insert over the floor: 90 deg cuts a square shoulder, 45 deg is the common one;
    /// from [`FaceMillSize::LEAST_LEAD`] to [`FaceMillSize::SQUARE_LEAD`] deg. Under 90 deg the body grows wider up
    /// the edge.
    pub lead: Angle,
    /// How deep its inserts cut at most.
    pub depth: Length,
}

impl FaceMillSize {
    /// The least lead of an insert, deg: that of a mill of high feed (10 to 15 deg), the flattest made. Under it the
    /// body would be swept wider than any machine, 4 mm of insert at 0.001 deg standing 229 m out.
    pub const LEAST_LEAD: f64 = 10.0;
    /// The lead of an insert standing square to the floor, deg: it cuts a shoulder.
    pub const SQUARE_LEAD: f64 = 90.0;

    /// Whether its inserts stand square to the floor: it cuts a shoulder as a flat end mill does.
    fn square(self) -> bool {
        (self.lead.to_radians() - Angle::degrees(Self::SQUARE_LEAD).to_radians()).abs() < tol::PARALLEL.to_radians()
    }

    /// The flat end mill of its diameter, its inserts and its depth: what a floor is cut with.
    fn flat(self) -> FlatEndMillSize {
        FlatEndMillSize { diameter: self.diameter, flutes: self.inserts, flute_length: self.depth }
    }
}

/// The sizes of a tap.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct TapSize {
    /// The nominal (major) diameter.
    pub diameter: Length,
    /// How far it goes down in one turn.
    pub pitch: Length,
    /// The hand of its thread: right-hand taps run in clockwise.
    pub hand: Hand,
    /// How long its thread runs up from the tip.
    pub flute_length: Length,
    /// How many flutes it has.
    pub flutes: u32,
}

/// The sizes of a thread mill.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct ThreadMillSize {
    /// The diameter over the tips of its teeth.
    pub diameter: Length,
    /// The whole angle of a tooth: 60 deg for a metric and a unified thread, 55 deg for a Whitworth one.
    pub included: Angle,
    /// One tooth, or rows of teeth of one pitch.
    pub form: ThreadMillForm,
    /// How far up from its end its body goes into a hole: the deepest the end goes under the mouth.
    pub flute_length: Length,
    /// How many flutes cut.
    pub flutes: u32,
    /// How far under its lowest tooth its end stands: zero for teeth down to the very end.
    #[serde(default, skip_serializing_if = "to_the_end")]
    pub tip: Length,
}

/// Whether the teeth of a thread mill go down to its end, which a file does not write.
#[expect(clippy::trivially_copy_pass_by_ref, reason = "the shape `skip_serializing_if` calls")]
fn to_the_end(tip: &Length) -> bool {
    tip.mm == 0.0
}

/// The teeth of a thread mill.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub enum ThreadMillForm {
    /// One tooth: any pitch its tooth fits, one turn a pitch.
    SinglePoint,
    /// `rows` teeth `pitch` apart: a thread of that pitch alone, `rows` pitches of it in one turn.
    MultiForm {
        /// The pitch of its rows.
        pitch: Length,
        /// How many rows of teeth.
        rows: u32,
    },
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

/// The sizes of a tapered ball nose.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TaperedBallSize {
    /// The diameter of the ball at its tip.
    pub ball: Length,
    /// The diameter the cone goes up to: that of the shank.
    pub diameter: Length,
    /// How far the cone leans from its axis on each side: above 0, under 90 deg (3 to 10 deg are common).
    pub taper: Angle,
    /// How many flutes cut.
    pub flutes: u32,
    /// How long the flutes run up from the tip.
    pub flute_length: Length,
}

impl TaperedBallSize {
    /// How much higher the cone stands for every mm out.
    fn rise(self) -> f64 {
        cone_rise(Angle::radians(2.0 * self.taper.to_radians()))
    }

    /// The end mill round to its centre it fits in: what a line is run by.
    fn mill(self) -> FlatEndMillSize {
        FlatEndMillSize { diameter: self.diameter, flutes: self.flutes, flute_length: self.flute_length }
    }

    /// Why the sizes are no such cutter, or `None`: those of an end mill of its widest diameter, a taper above 0 and
    /// under 90 deg, a ball that goes over into the cone under that diameter.
    #[must_use]
    pub fn refused(self) -> Option<InputRefusal> {
        let mill = EndMill::new(self.mill()).err().or_else(|| ToolDiameter::new(self.ball).err());
        let lean = self.taper.to_radians();
        let leans = lean > tol::TANGENT.to_radians() && lean < std::f64::consts::FRAC_PI_2;
        let fits = leans && self.ball.mm * lean.cos() < self.diameter.mm;
        mill.or((!fits).then_some(InputRefusal::TaperOutOfRange { taper: self.taper, ball: self.ball }))
    }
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

/// A chamfer asked of a cone: how wide across the top it is, and how far the point goes under its foot.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ChamferAsk {
    /// How wide the chamfer is across the top of the wall: above zero.
    pub width: Length,
    /// How far the point of the cone goes under the foot of the chamfer, so the flat of its point stays off the wall:
    /// zero or more.
    pub tip_offset: Length,
}

/// Where a cone runs to cut a chamfer along an edge.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ChamferCut {
    /// How deep its point goes under the edge.
    pub depth: Length,
    /// How far its axis stands off the edge, away from the material.
    pub off: Length,
}

impl ConeSize {
    /// Why the sizes are no cone - the diameter, the flutes, the angle, the flat of the point - or `None`.
    #[must_use]
    pub fn refused(self) -> Option<InputRefusal> {
        cone_refused(self)
    }

    /// How deep its flanks reach from its point: the height of the cone from the flat of its point to its widest.
    #[must_use]
    pub fn flank(self) -> Length {
        Length::mm((self.diameter.mm - self.tip.mm) / 2.0 * cone_rise(self.included))
    }

    /// WHETHER ITS FLANKS REACH `depth` under the top from its point: the sizes a cone and the depth no deeper than its
    /// flanks.
    ///
    /// # Errors
    ///
    /// The refusal of its sizes; [`InputRefusal::DeeperThanFlutes`] for a depth past its flanks.
    pub fn reaches(self, depth: Length) -> Result<(), InputRefusal> {
        if let Some(refused) = self.refused() {
            return Err(refused);
        }
        DepthAsked { depth, flute_length: self.flank() }.checked()
    }

    /// HOW DEEP ITS POINT GOES under a level for the cone to stand `across` wide at that level, fed down its own axis:
    /// a spot drill, a countersink at the mouth of a hole - the flank from the flat of its point to `across`, at its
    /// rise.
    ///
    /// # Errors
    ///
    /// The refusal of the sizes of the cone; [`InputRefusal::AcrossOutOfCone`] for a width not past the flat of its
    /// point or past its diameter.
    pub fn point_under(self, across: Length) -> Result<Length, InputRefusal> {
        if let Some(refused) = self.refused() {
            return Err(refused);
        }
        let within = across.mm.is_finite()
            && across.mm > self.tip.mm + tol::SAME_POINT.mm
            && across.mm <= self.diameter.mm + tol::SAME_POINT.mm;
        if !within {
            return Err(InputRefusal::AcrossOutOfCone { across, diameter: self.diameter });
        }
        Ok(Length::mm((across.mm - self.tip.mm) / 2.0 * cone_rise(self.included)))
    }

    /// THE CUTTER A CHAMFER `cut` IS RUN BY, as the 2D profile takes it: as wide as the cone where its axis stands off
    /// the wall by its radius - its rim runs down the wall at the foot of the chamfer - cutting as deep as the flanks
    /// of the cone.
    ///
    /// # Errors
    ///
    /// The refusal of the sizes: a cone whose axis runs on the edge itself is of no width there.
    pub fn at_foot(self, cut: ChamferCut) -> Result<EndMill, InputRefusal> {
        let diameter = Length::mm(2.0 * cut.off.mm);
        EndMill::new(FlatEndMillSize { diameter, flutes: self.flutes, flute_length: self.flank() })
    }

    /// THE CUT OF A CHAMFER `asked` along an edge: the point of the cone `width` x the rise of its flank under the edge
    /// and `tip_offset` more; its axis off the edge by the flat of its point and by what that offset widens it, so its
    /// flank runs from the top `width` in from the edge down to the wall at the foot of the chamfer.
    ///
    /// # Errors
    ///
    /// [`InputRefusal::ChamferNotPositive`] for a width not above zero, [`InputRefusal::TipOffsetBelowZero`] for an
    /// offset below zero, [`InputRefusal::DeeperThanFlutes`] for a chamfer wider than the flank of the cone, and the
    /// refusal of the sizes of the cone.
    pub fn chamfer(self, asked: ChamferAsk) -> Result<ChamferCut, InputRefusal> {
        if let Some(refused) = self.refused() {
            return Err(refused);
        }
        let ChamferAsk { width, tip_offset } = asked;
        if !(width.mm.is_finite() && width.mm > tol::SAME_POINT.mm) {
            return Err(InputRefusal::ChamferNotPositive { width });
        }
        if !(tip_offset.mm.is_finite() && tip_offset.mm >= 0.0) {
            return Err(InputRefusal::TipOffsetBelowZero { offset: tip_offset });
        }
        let rise = cone_rise(self.included);
        let tip = self.tip.mm / 2.0;
        let depth = Length::mm(width.mm * rise + tip_offset.mm);
        self.reaches(depth)?;
        Ok(ChamferCut { depth, off: Length::mm(tip + tip_offset.mm / rise) })
    }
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
    /// Drill: the point down an axis; a spot drill and a counterbore, fed so too.
    Drill,
    /// A tap: its speed alone is the material's, its feed is its pitch a turn.
    Tap,
    /// A reamer: a slower speed than a drill's and a larger feed a turn.
    Reamer,
    /// A thread mill: the teeth of a thread round a helix.
    ThreadMill,
}

/// A job a cutter may do: what an operation asks of its cutter.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CutterUse {
    /// Along a wall: a contour, a slot.
    Wall,
    /// Over a floor between walls: a pocket, flat areas.
    Floor,
    /// Over the open top of a block, no wall beside it: a facing.
    Top,
    /// Along a line at a depth: an engraving.
    Engrave,
    /// Down an axis: a drilling.
    Hole,
    /// By the flanks of a cone: a V-carving, a chamfer.
    Flank,
    /// Round a helix by teeth of a thread: a thread milling.
    Thread,
}

impl CutterClass {
    /// The class whose data stand in for those of this one where a material has none: one that asks no thinner a chip
    /// of it. A compression cutter takes a thinner chip than any other, so nothing stands in for its own data.
    #[must_use]
    pub fn stands_in(self) -> Option<CutterClass> {
        match self {
            CutterClass::SingleFlute | CutterClass::Ball | CutterClass::ThreadMill => Some(CutterClass::EndMill),
            CutterClass::Reamer => Some(CutterClass::Drill),
            CutterClass::EndMill
            | CutterClass::Compression
            | CutterClass::Cone
            | CutterClass::Drill
            | CutterClass::Tap => None,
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
            CutterShape::FlatEnd(_) | CutterShape::BullNose(_) | CutterShape::FaceMill(_) => CutterClass::EndMill,
            CutterShape::BallEnd(_) | CutterShape::TaperedBall(_) => CutterClass::Ball,
            CutterShape::VBit(_) | CutterShape::Chamfer(_) => CutterClass::Cone,
            CutterShape::Drill(_) | CutterShape::Spot(_) | CutterShape::Counterbore(_) => CutterClass::Drill,
            CutterShape::Tap(_) => CutterClass::Tap,
            CutterShape::Reamer(_) => CutterClass::Reamer,
            CutterShape::ThreadMill(_) => CutterClass::ThreadMill,
        }
    }

    /// WHETHER IT MAY DO `job`: the one table, for the check of an operation and for the list of its bar alike. Every
    /// end mill serves a wall, a face mill one whose inserts stand square; a floor one with a flat at its tip, for a
    /// tip round to its centre leaves it in ridges; an open top every cutter of a floor and every face mill; every end
    /// mill and cone a line - it runs with its centre on it - every cutter fed down an axis a hole (a chamfer mill as a
    /// countersink), a cone alone its flanks and a thread mill alone a thread.
    #[must_use]
    pub fn serves(&self, job: CutterUse) -> bool {
        match job {
            CutterUse::Wall => match self {
                CutterShape::FaceMill(size) => size.square(),
                CutterShape::FlatEnd(_) | CutterShape::BallEnd(_) | CutterShape::BullNose(_) => true,
                // its side leans: it leaves no upright wall
                CutterShape::TaperedBall(_)
                | CutterShape::VBit(_)
                | CutterShape::Chamfer(_)
                | CutterShape::Drill(_)
                | CutterShape::Spot(_)
                | CutterShape::Tap(_)
                | CutterShape::Reamer(_)
                | CutterShape::Counterbore(_)
                | CutterShape::ThreadMill(_) => false,
            },
            // a face mill under 90 deg is wider up its inserts than its path keeps off a wall: an open top alone
            CutterUse::Top => matches!(self, CutterShape::FaceMill(_)) || self.serves(CutterUse::Floor),
            CutterUse::Floor => match self {
                CutterShape::FlatEnd(_) => true,
                CutterShape::FaceMill(size) => size.square(),
                CutterShape::BullNose(size) => size.size.diameter.mm / 2.0 - size.corner.mm > tol::SAME_POINT.mm,
                CutterShape::BallEnd(_)
                | CutterShape::TaperedBall(_)
                | CutterShape::VBit(_)
                | CutterShape::Chamfer(_)
                | CutterShape::Drill(_)
                | CutterShape::Spot(_)
                | CutterShape::Tap(_)
                | CutterShape::Reamer(_)
                | CutterShape::Counterbore(_)
                | CutterShape::ThreadMill(_) => false,
            },
            CutterUse::Engrave => matches!(
                self,
                CutterShape::FlatEnd(_)
                    | CutterShape::BallEnd(_)
                    | CutterShape::TaperedBall(_)
                    | CutterShape::BullNose(_)
                    | CutterShape::VBit(_)
                    | CutterShape::Chamfer(_)
            ),
            CutterUse::Hole => matches!(
                self,
                CutterShape::Drill(_)
                    | CutterShape::Spot(_)
                    | CutterShape::Chamfer(_)
                    | CutterShape::Tap(_)
                    | CutterShape::Reamer(_)
                    | CutterShape::Counterbore(_)
            ),
            CutterUse::Flank => matches!(self, CutterShape::VBit(_) | CutterShape::Chamfer(_)),
            CutterUse::Thread => matches!(self, CutterShape::ThreadMill(_)),
        }
    }

    /// WHETHER IT CUTS AT ITS CENTRE, so it may be fed straight down into material: a drill and a point do, and so
    /// do a ball and a counterbore (its pilot or its centre teeth); a flat end mill and a bull nose are ground so only
    /// when their maker says so, which no size of theirs tells; a tap, a reamer and a thread mill go only into a hole
    /// drilled before them.
    #[must_use]
    pub fn cuts_at_centre(&self) -> bool {
        match self {
            CutterShape::Drill(_)
            | CutterShape::VBit(_)
            | CutterShape::Chamfer(_)
            | CutterShape::BallEnd(_)
            | CutterShape::TaperedBall(_)
            | CutterShape::Spot(_)
            | CutterShape::Counterbore(_) => true,
            CutterShape::FlatEnd(_)
            | CutterShape::BullNose(_)
            | CutterShape::Tap(_)
            | CutterShape::Reamer(_)
            | CutterShape::ThreadMill(_)
            | CutterShape::FaceMill(_) => false,
        }
    }

    /// THE DIAMETER IT CUTS BY, which its speed, its chip and its steps are read at: its widest; of a tapered ball that
    /// of the ball - its cone is cut by at its foot alone.
    #[must_use]
    pub fn rated_diameter(&self) -> Length {
        if let CutterShape::TaperedBall(size) = self { size.ball } else { self.diameter() }
    }

    /// The widest it cuts.
    #[must_use]
    pub fn diameter(&self) -> Length {
        match self {
            CutterShape::FlatEnd(size) | CutterShape::Reamer(size) | CutterShape::Counterbore(size) => size.diameter,
            CutterShape::BallEnd(size) => size.diameter,
            CutterShape::BullNose(size) => size.size.diameter,
            CutterShape::TaperedBall(size) => size.diameter,
            CutterShape::VBit(size) | CutterShape::Chamfer(size) | CutterShape::Spot(size) => size.diameter,
            CutterShape::Drill(size) => size.size.diameter,
            CutterShape::Tap(size) => size.diameter,
            CutterShape::ThreadMill(size) => size.diameter,
            CutterShape::FaceMill(size) => size.diameter,
        }
    }

    /// THE CUTTER AS THE STOCK SEES IT when it is swept: its radius and its bottom. Of a cutter its check takes
    /// ([`CutterShape::refused`]): the corner and the tip of one it refuses may be wider than the cutter.
    #[must_use]
    pub fn swept(&self) -> CutterSwept {
        let half = |size: Length| Length::mm(size.mm / 2.0);
        let radius = half(self.diameter());
        let bottom = match self {
            // the edge of an insert runs out from the floor at its lead: the body is widest at its depth
            CutterShape::FaceMill(size) if !size.square() => {
                let rise = size.lead.to_radians().tan();
                let widest = Length::mm(radius.mm + size.depth.mm / rise);
                return CutterSwept { radius: widest, bottom: Bottom::Pointed { tip: radius, rise } };
            }
            CutterShape::FlatEnd(_)
            | CutterShape::Tap(_)
            | CutterShape::Reamer(_)
            | CutterShape::Counterbore(_)
            | CutterShape::ThreadMill(_)
            | CutterShape::FaceMill(_) => Bottom::Flat,
            CutterShape::BallEnd(_) => Bottom::Rounded { corner: radius },
            CutterShape::BullNose(size) => Bottom::Rounded { corner: size.corner },
            CutterShape::TaperedBall(size) => {
                Bottom::Tapered { flat: Length::mm(0.0), corner: half(size.ball), rise: size.rise() }
            }
            CutterShape::VBit(size) | CutterShape::Chamfer(size) | CutterShape::Spot(size) => {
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
            CutterShape::FlatEnd(size) | CutterShape::Reamer(size) | CutterShape::Counterbore(size) => {
                Some(size.flute_length)
            }
            CutterShape::BallEnd(size) => Some(size.flute_length),
            CutterShape::BullNose(size) => Some(size.size.flute_length),
            CutterShape::TaperedBall(size) => Some(size.flute_length),
            CutterShape::Drill(size) => Some(size.size.flute_length),
            CutterShape::Tap(size) => Some(size.flute_length),
            CutterShape::ThreadMill(size) => Some(size.flute_length),
            CutterShape::FaceMill(size) => Some(size.depth),
            CutterShape::VBit(_) | CutterShape::Chamfer(_) | CutterShape::Spot(_) => None,
        }
    }

    /// How many flutes cut: the z of a feed per tooth.
    #[must_use]
    pub fn flutes(&self) -> u32 {
        match self {
            CutterShape::FlatEnd(size) | CutterShape::Reamer(size) | CutterShape::Counterbore(size) => size.flutes,
            CutterShape::BallEnd(size) => size.flutes,
            CutterShape::BullNose(size) => size.size.flutes,
            CutterShape::TaperedBall(size) => size.flutes,
            CutterShape::VBit(size) | CutterShape::Chamfer(size) | CutterShape::Spot(size) => size.flutes,
            CutterShape::Drill(size) => size.flutes,
            CutterShape::Tap(size) => size.flutes,
            CutterShape::ThreadMill(size) => size.flutes,
            CutterShape::FaceMill(size) => size.inserts,
        }
    }

    /// WHY THE SIZES ARE NO CUTTER: the first rule of its kind they break, or `None`. An end mill by
    /// [`CutterShape::end_mill`], a drill by [`TwistDrill::new`], a cone by the same rules of diameter and flutes and
    /// its own, a reamer and a counterbore as a flat end mill, a tap by [`Tap::new`], a thread mill by
    /// [`ThreadMill::new`].
    #[must_use]
    pub fn refused(&self) -> Option<InputRefusal> {
        match self {
            CutterShape::FlatEnd(_) | CutterShape::BallEnd(_) | CutterShape::BullNose(_) => self.end_mill().err(),
            CutterShape::TaperedBall(size) => size.refused(),
            CutterShape::VBit(size) | CutterShape::Chamfer(size) | CutterShape::Spot(size) => cone_refused(*size),
            CutterShape::Drill(size) => TwistDrill::new(size.size).err().or_else(|| flutes_checked(size.flutes).err()),
            CutterShape::Tap(size) => Tap::new(*size).err(),
            CutterShape::Reamer(size) | CutterShape::Counterbore(size) => EndMill::new(*size).err(),
            CutterShape::ThreadMill(size) => ThreadMill::new(*size).err(),
            CutterShape::FaceMill(size) => {
                let lead = size.lead.to_degrees();
                let least = lead.is_finite() && lead >= FaceMillSize::LEAST_LEAD;
                let fits = least && (lead < FaceMillSize::SQUARE_LEAD || size.square());
                EndMill::new(size.flat())
                    .err()
                    .or((!fits).then_some(InputRefusal::FaceLeadOutOfRange { angle: size.lead }))
            }
        }
    }

    /// THE END MILL a strategy of walls and floors cuts with: a ball one rounded by its whole radius, a face mill the
    /// flat one of its diameter at the floor.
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
            CutterShape::FaceMill(size) => match self.refused() {
                Some(refused) => Err(refused),
                None => EndMill::new(size.flat()),
            },
            CutterShape::TaperedBall(_)
            | CutterShape::VBit(_)
            | CutterShape::Chamfer(_)
            | CutterShape::Drill(_)
            | CutterShape::Spot(_)
            | CutterShape::Tap(_)
            | CutterShape::Reamer(_)
            | CutterShape::Counterbore(_)
            | CutterShape::ThreadMill(_) => Err(InputRefusal::NotEndMill),
        }
    }

    /// THE CUTTER RUN WITH ITS CENTRE ON A LINE, as the strategy of a line takes it: the end mill it is; of a cone the
    /// flat one it fits in - its diameter, its flutes, and how deep it cuts: the height of the cone.
    ///
    /// # Errors
    ///
    /// [`InputRefusal::NotEndMill`] for a drill; the refusal of the sizes of the cutter.
    pub fn on_a_line(&self) -> Result<EndMill, InputRefusal> {
        let fits_in = match self {
            CutterShape::VBit(size) | CutterShape::Chamfer(size) => {
                FlatEndMillSize { diameter: size.diameter, flutes: size.flutes, flute_length: size.flank() }
            }
            CutterShape::TaperedBall(size) => size.mill(),
            CutterShape::FlatEnd(_)
            | CutterShape::BallEnd(_)
            | CutterShape::BullNose(_)
            | CutterShape::Drill(_)
            | CutterShape::Spot(_)
            | CutterShape::Tap(_)
            | CutterShape::Reamer(_)
            | CutterShape::Counterbore(_)
            | CutterShape::ThreadMill(_)
            | CutterShape::FaceMill(_) => return self.end_mill(),
        };
        self.refused().map_or_else(|| EndMill::new(fits_in), Err)
    }

    /// THE CONE a V-carving and a chamfer cut with by its flanks, its sizes checked.
    ///
    /// # Errors
    ///
    /// [`InputRefusal::NotCone`] for a cutter of another kind; the refusal of its sizes.
    pub fn cone(&self) -> Result<ConeSize, InputRefusal> {
        match self {
            CutterShape::VBit(size) | CutterShape::Chamfer(size) => cone_refused(*size).map_or(Ok(*size), Err),
            CutterShape::FlatEnd(_)
            | CutterShape::BallEnd(_)
            | CutterShape::BullNose(_)
            | CutterShape::TaperedBall(_)
            | CutterShape::Drill(_)
            | CutterShape::Spot(_)
            | CutterShape::Tap(_)
            | CutterShape::Reamer(_)
            | CutterShape::Counterbore(_)
            | CutterShape::ThreadMill(_)
            | CutterShape::FaceMill(_) => Err(InputRefusal::NotCone),
        }
    }

    /// THE TWIST DRILL a drilling cuts with.
    ///
    /// # Errors
    ///
    /// [`InputRefusal::NotTwistDrill`] for a cutter of another kind; the refusal of [`TwistDrill::new`].
    pub fn twist_drill(&self) -> Result<TwistDrill, InputRefusal> {
        let CutterShape::Drill(size) = self else { return Err(InputRefusal::NotTwistDrill) };
        TwistDrill::new(size.size)
    }

    /// THE CUTTER A DRILLING FEEDS DOWN AN AXIS, its sizes checked: a twist drill, a cone (a spot drill, a chamfer
    /// mill as a countersink), a tap, a reamer, a counterbore.
    ///
    /// # Errors
    ///
    /// [`InputRefusal::NotHoleCutter`] for a cutter that goes down no hole; the refusal of its sizes.
    pub fn hole_cutter(&self) -> Result<HoleCutter, InputRefusal> {
        match self {
            CutterShape::Drill(size) => TwistDrill::new(size.size).map(HoleCutter::Twist),
            CutterShape::Spot(size) | CutterShape::Chamfer(size) => {
                cone_refused(*size).map_or(Ok(HoleCutter::Cone(*size)), Err)
            }
            CutterShape::Tap(size) => Tap::new(*size).map(HoleCutter::Tap),
            CutterShape::Reamer(size) => EndMill::new(*size).map(HoleCutter::Reamer),
            CutterShape::Counterbore(size) => EndMill::new(*size).map(HoleCutter::Counterbore),
            CutterShape::FlatEnd(_)
            | CutterShape::BallEnd(_)
            | CutterShape::BullNose(_)
            | CutterShape::TaperedBall(_)
            | CutterShape::VBit(_)
            | CutterShape::ThreadMill(_)
            | CutterShape::FaceMill(_) => Err(InputRefusal::NotHoleCutter),
        }
    }

    /// THE THREAD MILL a thread milling cuts with, its sizes checked.
    ///
    /// # Errors
    ///
    /// [`InputRefusal::NotThreadMill`] for a cutter of another kind; the refusal of [`ThreadMill::new`].
    pub fn thread_mill(&self) -> Result<ThreadMill, InputRefusal> {
        match self {
            CutterShape::ThreadMill(size) => ThreadMill::new(*size),
            CutterShape::FlatEnd(_)
            | CutterShape::BallEnd(_)
            | CutterShape::BullNose(_)
            | CutterShape::TaperedBall(_)
            | CutterShape::VBit(_)
            | CutterShape::Chamfer(_)
            | CutterShape::Drill(_)
            | CutterShape::Spot(_)
            | CutterShape::Tap(_)
            | CutterShape::Reamer(_)
            | CutterShape::Counterbore(_)
            | CutterShape::FaceMill(_) => Err(InputRefusal::NotThreadMill),
        }
    }
}

/// The sizes of a cutter with a round tip as those of the flat end mill it fits in.
fn round_size(size: RoundTipSize) -> FlatEndMillSize {
    FlatEndMillSize { diameter: size.diameter, flutes: size.flutes, flute_length: size.flute_length }
}

/// A cone: its diameter, at least one flute, its angle above 0 and under 180 deg, its tip from zero to under the
/// diameter.
pub(crate) fn cone_refused(size: ConeSize) -> Option<InputRefusal> {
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
