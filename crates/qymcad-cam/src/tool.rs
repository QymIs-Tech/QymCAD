//! THE TOOLS OF A SECTION: a cutter of the table of tools of the document - the number the controller knows it by, the
//! record of the cutter, and where it came from - that its operations name by id. The one job owned here: the tool as
//! the section keeps it, the cutters a fresh operation is offered, and the one rule of two tools being one.

use qymcad_home::ResourceId;
use qymcad_math::{Angle, Length, tol};
use qymcad_toolpath::{
    ConeSize, CutterMaterial, CutterShape, DrillSize, EndMill, FlatEndMillSize, HoleCutter, InputRefusal, RoundTipSize,
    ThreadMill, ThreadMillForm, ThreadMillSize, ToolNumber, ToolRecord, TwistDrillSize,
};
use serde::{Deserialize, Serialize};

use crate::CamToolId;

/// A TOOL OF THE TABLE OF A SECTION: the number the controller knows it by (T), the cutter, and where it came from.
/// Two tools are one when their numbers and their cutters are ([`CamTool::same`]); a cutter an operation brings in is
/// given a number no other holds ([`crate::CamSection::numbered`]), and a file that holds one number twice is settled
/// by the person.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct CamTool {
    /// The number the controller knows it by, from 1.
    pub number: u32,
    /// The cutter.
    pub record: ToolRecord,
    /// Where it came from.
    pub origin: ToolOrigin,
}

/// Where a tool of a section came from.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum ToolOrigin {
    /// Its sizes typed on the bar of an operation.
    Typed,
    /// Copied from a library: the library and the key of the cutter in it.
    Library(LibraryRecord),
}

/// A record of a library of the shelf, a cutter or a material: the library and the key of the record in it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct LibraryRecord {
    /// The library.
    pub library: ResourceId,
    /// The key of the record in it.
    pub key: String,
}

/// The flutes of a drill a section keeps no number of: two, as on every twist drill of the jobber series.
const DRILL_FLUTES: u32 = 2;

/// The flat end mill a fresh cut is offered: 6 mm, two flutes 22 mm long - the common end mill of a router in wood
/// and plastics.
const FRESH_END_MILL: FlatEndMillSize =
    FlatEndMillSize { diameter: Length::mm(6.0), flutes: 2, flute_length: Length::mm(22.0) };

/// The engraver a fresh engraving is offered: 1 mm, two flutes 3 mm long - an engraver of a router in wood and
/// plastics.
const FRESH_ENGRAVER: FlatEndMillSize =
    FlatEndMillSize { diameter: Length::mm(1.0), flutes: 2, flute_length: Length::mm(3.0) };

/// The ball a fresh finishing of a surface is offered: 6 mm, two flutes 22 mm long, as [`FRESH_END_MILL`] - rows 0.6 mm
/// apart leave ridges of 15 um.
const FRESH_BALL: RoundTipSize = RoundTipSize { diameter: Length::mm(6.0), flutes: 2, flute_length: Length::mm(22.0) };

/// The V-bit a fresh V-carving is offered: 6 mm, 60 deg, a sharp point, two flutes - the V-bit of a router for
/// letters in wood and plastics.
const FRESH_V_BIT: ConeSize = ConeSize {
    diameter: Length::mm(6.0),
    included: Angle::radians(core::f64::consts::FRAC_PI_3),
    tip: Length::mm(0.0),
    flutes: 2,
};

/// The flutes of a fresh counterbore and countersink: three, the common count of both.
/// The share of the hole a fresh thread mill is wide: 0.7, which leaves the arc in from the axis room in a hole drilled
/// for a metric coarse thread and the tooth reaching the major diameter (an M6 hole of 5 mm takes a cutter of 3.5).
const THREAD_MILL_SHARE: f64 = 0.7;
const COUNTERBORE_FLUTES: u32 = 3;
/// How much wider than the countersink it cuts a fresh countersink is: 2 mm, so its flank stands past the top of the
/// cone with room for a countersink a hair wider than drawn.
const COUNTERSINK_ABOVE: Length = Length::mm(2.0);

/// The chamfer mill a fresh chamfer is offered: 6 mm, 90 deg, a sharp point, two flutes - the common deburring cone.
const FRESH_CHAMFER: ConeSize = ConeSize {
    diameter: Length::mm(6.0),
    included: Angle::radians(core::f64::consts::FRAC_PI_2),
    tip: Length::mm(0.0),
    flutes: 2,
};

/// A row of the jobber drills: the widest diameter of the row and its flutes, mm.
struct Jobber {
    upto: f64,
    flutes: f64,
}

/// The flutes of the jobber drills by diameter, DIN 338: from a third of a millimetre to 23.6.
const JOBBER: [Jobber; 41] = [
    Jobber { upto: 0.38, flutes: 4.0 },
    Jobber { upto: 0.48, flutes: 5.0 },
    Jobber { upto: 0.53, flutes: 6.0 },
    Jobber { upto: 0.6, flutes: 7.0 },
    Jobber { upto: 0.67, flutes: 8.0 },
    Jobber { upto: 0.75, flutes: 9.0 },
    Jobber { upto: 0.85, flutes: 10.0 },
    Jobber { upto: 0.95, flutes: 11.0 },
    Jobber { upto: 1.06, flutes: 12.0 },
    Jobber { upto: 1.18, flutes: 14.0 },
    Jobber { upto: 1.32, flutes: 16.0 },
    Jobber { upto: 1.5, flutes: 18.0 },
    Jobber { upto: 1.7, flutes: 20.0 },
    Jobber { upto: 1.9, flutes: 22.0 },
    Jobber { upto: 2.12, flutes: 24.0 },
    Jobber { upto: 2.36, flutes: 27.0 },
    Jobber { upto: 2.65, flutes: 30.0 },
    Jobber { upto: 3.0, flutes: 33.0 },
    Jobber { upto: 3.35, flutes: 36.0 },
    Jobber { upto: 3.75, flutes: 39.0 },
    Jobber { upto: 4.25, flutes: 43.0 },
    Jobber { upto: 4.75, flutes: 47.0 },
    Jobber { upto: 5.3, flutes: 52.0 },
    Jobber { upto: 6.0, flutes: 57.0 },
    Jobber { upto: 6.7, flutes: 63.0 },
    Jobber { upto: 7.5, flutes: 69.0 },
    Jobber { upto: 8.5, flutes: 75.0 },
    Jobber { upto: 9.5, flutes: 81.0 },
    Jobber { upto: 10.6, flutes: 87.0 },
    Jobber { upto: 11.8, flutes: 94.0 },
    Jobber { upto: 13.2, flutes: 101.0 },
    Jobber { upto: 14.0, flutes: 108.0 },
    Jobber { upto: 15.0, flutes: 114.0 },
    Jobber { upto: 16.0, flutes: 120.0 },
    Jobber { upto: 17.0, flutes: 125.0 },
    Jobber { upto: 18.0, flutes: 130.0 },
    Jobber { upto: 19.0, flutes: 135.0 },
    Jobber { upto: 20.0, flutes: 140.0 },
    Jobber { upto: 21.2, flutes: 145.0 },
    Jobber { upto: 22.4, flutes: 150.0 },
    Jobber { upto: 23.6, flutes: 155.0 },
];

/// The flutes of a jobber drill of `diameter` ([`JOBBER`]): of the row it falls in, of the last past it.
fn jobber_flutes(diameter: Length) -> Length {
    let row = JOBBER.iter().find(|row| diameter.mm <= row.upto + tol::HELD.mm).or(JOBBER.last());
    Length::mm(row.map_or(0.0, |row| row.flutes))
}

impl CamTool {
    /// The flat end mill a fresh cut is offered: T1, [`FRESH_END_MILL`], solid carbide.
    #[must_use]
    pub fn fresh_end_mill() -> CamTool {
        CamTool::end_mill(1, FRESH_END_MILL, ToolOrigin::Typed)
    }

    /// The engraver a fresh engraving is offered: T1, [`FRESH_ENGRAVER`], solid carbide.
    #[must_use]
    pub fn fresh_engraver() -> CamTool {
        CamTool::end_mill(1, FRESH_ENGRAVER, ToolOrigin::Typed)
    }

    /// The ball end mill a fresh finishing of a surface is offered: T1, [`FRESH_BALL`], solid carbide.
    #[must_use]
    pub fn fresh_ball() -> CamTool {
        let record = ToolRecord::of(CutterShape::BallEnd(FRESH_BALL), CutterMaterial::Carbide);
        CamTool { number: 1, record, origin: ToolOrigin::Typed }
    }

    /// The V-bit a fresh V-carving is offered: T1, [`FRESH_V_BIT`], solid carbide.
    #[must_use]
    pub fn fresh_v_bit() -> CamTool {
        let record = ToolRecord::of(CutterShape::VBit(FRESH_V_BIT), CutterMaterial::Carbide);
        CamTool { number: 1, record, origin: ToolOrigin::Typed }
    }

    /// The chamfer mill a fresh chamfer is offered: T1, [`FRESH_CHAMFER`], solid carbide.
    #[must_use]
    pub fn fresh_chamfer() -> CamTool {
        let record = ToolRecord::of(CutterShape::Chamfer(FRESH_CHAMFER), CutterMaterial::Carbide);
        CamTool { number: 1, record, origin: ToolOrigin::Typed }
    }

    /// THE COUNTERBORE a flat step of `diameter` found is offered: T3, of that diameter, three flutes as long as the
    /// flutes of a jobber drill of it, high-speed steel.
    #[must_use]
    pub fn fresh_counterbore(diameter: Length) -> CamTool {
        let size = FlatEndMillSize { diameter, flutes: COUNTERBORE_FLUTES, flute_length: jobber_flutes(diameter) };
        let record = ToolRecord::of(CutterShape::Counterbore(size), CutterMaterial::Hss);
        CamTool { number: 3, record, origin: ToolOrigin::Typed }
    }

    /// THE COUNTERSINK a countersink found `across` wide at its top, its flanks `angle` apart, is offered: T4, a cone
    /// of that angle [`COUNTERSINK_ABOVE`] wider than the countersink, sharp, three flutes, high-speed steel.
    #[must_use]
    pub fn fresh_countersink(across: Length, angle: Angle) -> CamTool {
        let size = ConeSize {
            diameter: Length::mm(across.mm + COUNTERSINK_ABOVE.mm),
            included: angle,
            tip: Length::mm(0.0),
            flutes: COUNTERBORE_FLUTES,
        };
        let record = ToolRecord::of(CutterShape::Spot(size), CutterMaterial::Hss);
        CamTool { number: 4, record, origin: ToolOrigin::Typed }
    }

    /// THE THREAD MILL a fresh thread milling of holes `hole` across is offered: T5, one tooth of 60 deg, its diameter
    /// [`THREAD_MILL_SHARE`] of the hole so it goes in and round, its teeth as long as the flutes of a jobber drill of
    /// the hole, three flutes, carbide.
    #[must_use]
    pub fn fresh_thread_mill(hole: Length) -> CamTool {
        let size = ThreadMillSize {
            diameter: Length::mm(hole.mm * THREAD_MILL_SHARE),
            included: Angle::degrees(60.0),
            form: ThreadMillForm::SinglePoint,
            flute_length: jobber_flutes(hole),
            flutes: COUNTERBORE_FLUTES,
            tip: Length::mm(0.0),
        };
        let record = ToolRecord::of(CutterShape::ThreadMill(size), CutterMaterial::Carbide);
        CamTool { number: 5, record, origin: ToolOrigin::Typed }
    }

    /// The drill a fresh drilling of `holes` is offered: the fresh drill of the diameter of the first; `None` for no
    /// hole.
    #[must_use]
    pub fn fresh_drill_of(holes: &crate::HolesTaken) -> Option<CamTool> {
        holes.holes.first().map(|hole| CamTool::fresh_drill(hole.diameter))
    }

    /// THE TOOL WITH THE DIAMETER TYPED ON A BAR, if one is: the one door a typed diameter changes the tool offered by.
    #[must_use]
    pub fn typed(&self, diameter: Option<Length>) -> CamTool {
        diameter.map_or_else(|| self.clone(), |diameter| self.with_diameter(diameter))
    }

    /// The drill a fresh drilling of holes `diameter` across is offered: T2, a point of 118 deg, the flutes of a drill
    /// of its diameter ([`jobber_flutes`]), high speed steel - the common jobber drill.
    #[must_use]
    pub fn fresh_drill(diameter: Length) -> CamTool {
        let size = TwistDrillSize { diameter, tip_angle: Angle::degrees(118.0), flute_length: jobber_flutes(diameter) };
        CamTool::drill(2, size, ToolOrigin::Typed)
    }

    /// THE COPY OF A CUTTER OF A LIBRARY put in the table: numbered `number`, the record as the library holds it, and
    /// where it came from - the library and the key of the cutter in it - for its update from the library.
    #[must_use]
    pub fn from_library(number: u32, record: ToolRecord, from: LibraryRecord) -> CamTool {
        CamTool { number, record, origin: ToolOrigin::Library(from) }
    }

    /// A flat end mill of solid carbide, numbered `number`, of `size`, named by its kind and sizes.
    #[must_use]
    pub fn end_mill(number: u32, size: FlatEndMillSize, origin: ToolOrigin) -> CamTool {
        let record = ToolRecord::of(CutterShape::FlatEnd(size), CutterMaterial::Carbide);
        CamTool { number, record, origin }
    }

    /// A twist drill of high speed steel with two flutes, numbered `number`, of `size`, named by its kind and sizes.
    #[must_use]
    pub fn drill(number: u32, size: TwistDrillSize, origin: ToolOrigin) -> CamTool {
        let shape = CutterShape::Drill(DrillSize { size, flutes: DRILL_FLUTES });
        let record = ToolRecord::of(shape, CutterMaterial::Hss);
        CamTool { number, record, origin }
    }

    /// WHETHER `other` IS THIS TOOL: the same number and the same cutter, wherever either came from - the one rule a
    /// tool asked is found in the table by.
    #[must_use]
    pub fn same(&self, other: &CamTool) -> bool {
        self.number == other.number && self.record == other.record
    }

    /// Whether this cutter asked under any number is `held`: the same cutter, and for one of a library the one copied
    /// from there, so that it is kept apart from a cutter typed alike and is updated from its library.
    #[must_use]
    pub(crate) fn is_known_as(&self, held: &CamTool) -> bool {
        let known = match &self.origin {
            ToolOrigin::Library(_) => held.origin == self.origin,
            ToolOrigin::Typed => true,
        };
        known && self.record == held.record
    }

    /// The same tool with `diameter` in place of its own: what a diameter typed on a bar makes of the tool offered. A
    /// flat and a ball end mill and a drill, with the flutes of a jobber drill of that diameter, take it, and a cone
    /// wider than the flat of its point, its angle kept; the other kinds keep their sizes, which come whole from a
    /// library.
    #[must_use]
    pub fn with_diameter(&self, diameter: Length) -> CamTool {
        let shape = match self.record.shape {
            CutterShape::FlatEnd(size) => CutterShape::FlatEnd(FlatEndMillSize { diameter, ..size }),
            CutterShape::Drill(size) => {
                let flute_length = jobber_flutes(diameter);
                CutterShape::Drill(DrillSize { size: TwistDrillSize { diameter, flute_length, ..size.size }, ..size })
            }
            CutterShape::VBit(size) if size.tip.mm < diameter.mm => CutterShape::VBit(ConeSize { diameter, ..size }),
            CutterShape::Chamfer(size) if size.tip.mm < diameter.mm => {
                CutterShape::Chamfer(ConeSize { diameter, ..size })
            }
            CutterShape::Spot(size) if size.tip.mm < diameter.mm => CutterShape::Spot(ConeSize { diameter, ..size }),
            CutterShape::BallEnd(size) => CutterShape::BallEnd(RoundTipSize { diameter, ..size }),
            other @ (CutterShape::BullNose(_)
            | CutterShape::TaperedBall(_)
            | CutterShape::VBit(_)
            | CutterShape::Chamfer(_)
            | CutterShape::Spot(_)
            | CutterShape::Tap(_)
            | CutterShape::Reamer(_)
            | CutterShape::Counterbore(_)
            | CutterShape::ThreadMill(_)
            | CutterShape::FaceMill(_)) => other,
        };
        let record = ToolRecord { chips: self.record.chips, ..ToolRecord::of(shape, self.record.made_of) };
        CamTool { record, origin: ToolOrigin::Typed, ..self.clone() }
    }

    /// The step down of a fresh cut: half the diameter it cuts by, at most the length its flutes run up - a face mill
    /// of 50 mm with inserts of 4 mm steps 4 mm, not 25; no less than a step may be ([`CamTool::share_of`]).
    #[must_use]
    pub fn step_down(&self) -> Length {
        let half = CamTool::share_of(self.record.shape.rated_diameter(), 0.5);
        self.record.shape.flute_length().map_or(half, |flutes| Length::mm(half.mm.min(flutes.mm)))
    }

    /// THE SIZE A FRESH CUT TAKES AS `share` OF `size` of its cutter - a step, a stepover, a lead, a helix: above 0 it
    /// is no less than the least size a field of a cut takes. What a cut refuses by its own rule is refused still: a
    /// pocket cleared by a cutter whose radius is under that size, a helix under its least radius.
    /// Reported behaviour: a cutter of 0.0001 mm was refused at its step down, a number nobody typed.
    #[must_use]
    pub fn share_of(size: Length, share: f64) -> Length {
        let part = size.mm * share;
        Length::mm(if part > 0.0 { part.max(tol::WELD.mm) } else { part })
    }

    /// The lead of a fresh cut: half the cutting diameter.
    #[must_use]
    pub fn lead(&self) -> Length {
        CamTool::share_of(self.diameter(), 0.5)
    }

    /// The cutting diameter.
    #[must_use]
    pub fn diameter(&self) -> Length {
        self.record.shape.diameter()
    }

    /// Half the cutting diameter.
    #[must_use]
    pub fn radius(&self) -> Length {
        Length::mm(self.diameter().mm / 2.0)
    }

    /// How wide it cuts a floor level in one way: the flat of the tip of an end mill; its diameter for a cutter with
    /// none, which no floor is cut with.
    #[must_use]
    pub fn level_width(&self) -> Length {
        let flat = self.mill().map_or(Length::mm(0.0), EndMill::flat_radius);
        if flat.mm > tol::SAME_POINT.mm { Length::mm(2.0 * flat.mm) } else { self.diameter() }
    }

    /// WHY THE TOOL IS NONE, or `None`: a number a program does not take, a cutter that is none - the one check of a
    /// tool of the table, for a file read and a tool changed alike.
    #[must_use]
    pub fn refused(&self) -> Option<InputRefusal> {
        self.tool_number().err().or_else(|| self.record.refused())
    }

    /// The number as a program takes it.
    ///
    /// # Errors
    ///
    /// The refusal of [`ToolNumber::new`].
    pub fn tool_number(&self) -> Result<ToolNumber, InputRefusal> {
        ToolNumber::new(self.number)
    }

    /// The end mill a cut of walls and floors takes.
    ///
    /// # Errors
    ///
    /// The refusal of [`CutterShape::end_mill`].
    pub fn mill(&self) -> Result<EndMill, InputRefusal> {
        self.record.shape.end_mill()
    }

    /// The cutter a drilling feeds down its holes.
    ///
    /// # Errors
    ///
    /// The refusal of [`CutterShape::hole_cutter`].
    pub fn hole_cutter(&self) -> Result<HoleCutter, InputRefusal> {
        self.record.shape.hole_cutter()
    }

    /// The thread mill a thread milling goes round its holes with.
    ///
    /// # Errors
    ///
    /// The refusal of [`CutterShape::thread_mill`].
    pub fn thread_mill(&self) -> Result<ThreadMill, InputRefusal> {
        self.record.shape.thread_mill()
    }
}

/// One tool of the table of the section with its id.
#[derive(Clone, Copy, Debug)]
pub struct TableTool<'a> {
    /// The id.
    pub id: CamToolId,
    /// The tool.
    pub tool: &'a CamTool,
}
