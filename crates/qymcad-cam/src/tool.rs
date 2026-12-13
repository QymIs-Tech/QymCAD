//! THE TOOLS OF A SECTION: a cutter of the table of tools of the document - the number the controller knows it by, the
//! record of the cutter, and where it came from - that its operations name by id. The one job owned here: the tool as
//! the section keeps it, the cutters a fresh operation is offered, and the one rule of two tools being one.

use qymcad_home::ResourceId;
use qymcad_math::{Angle, Length};
use qymcad_toolpath::{
    CutterMaterial, CutterShape, DrillSize, FlatEndMill, FlatEndMillSize, InputRefusal, RecordName, ToolNumber,
    ToolRecord, TwistDrill, TwistDrillSize,
};
use serde::{Deserialize, Serialize};

use crate::CamToolId;

/// A TOOL OF THE TABLE OF A SECTION: the number the controller knows it by (T), the cutter, and where it came from.
/// Two tools are one when their numbers and their cutters are ([`CamTool::same`]); a number held by two cutters is the
/// person's to settle, not a fault of the file.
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
    /// Carried over from the cutter an operation held in a section of an older version: what that version did not
    /// keep (the material of the cutter, the flutes of a drill) is the default of its kind.
    Older {
        /// The version of the section it came from.
        version: u32,
    },
    /// Copied from a library: the library and the key of the cutter in it.
    Library(LibraryCutter),
}

/// A cutter of a library: the library and the key of the cutter in it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct LibraryCutter {
    /// The library.
    pub library: ResourceId,
    /// The key of the cutter in it.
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

    /// The drill a fresh drilling of holes `diameter` across is offered: T2, a point of 118 deg, 30 mm of flutes, high
    /// speed steel - the common jobber drill.
    #[must_use]
    pub fn fresh_drill(diameter: Length) -> CamTool {
        let size = TwistDrillSize { diameter, tip_angle: Angle::degrees(118.0), flute_length: Length::mm(30.0) };
        CamTool::drill(2, size, ToolOrigin::Typed)
    }

    /// THE COPY OF A CUTTER OF A LIBRARY put in the table: numbered `number`, the record as the library holds it, and
    /// where it came from - the library and the key of the cutter in it - for its update from the library.
    #[must_use]
    pub fn from_library(number: u32, record: ToolRecord, from: LibraryCutter) -> CamTool {
        CamTool { number, record, origin: ToolOrigin::Library(from) }
    }

    /// A flat end mill of solid carbide, numbered `number`, of `size`, named by its kind and sizes.
    #[must_use]
    pub fn end_mill(number: u32, size: FlatEndMillSize, origin: ToolOrigin) -> CamTool {
        let record = ToolRecord {
            name: RecordName::Described,
            shape: CutterShape::FlatEnd(size),
            made_of: CutterMaterial::Carbide,
        };
        CamTool { number, record, origin }
    }

    /// A twist drill of high speed steel with two flutes, numbered `number`, of `size`, named by its kind and sizes.
    #[must_use]
    pub fn drill(number: u32, size: TwistDrillSize, origin: ToolOrigin) -> CamTool {
        let shape = CutterShape::Drill(DrillSize { size, flutes: DRILL_FLUTES });
        let record = ToolRecord { name: RecordName::Described, shape, made_of: CutterMaterial::Hss };
        CamTool { number, record, origin }
    }

    /// WHETHER `other` IS THIS TOOL: the same number and the same cutter, wherever either came from - the one rule a
    /// tool asked is found in the table by, and the cutters of an older file are folded by.
    #[must_use]
    pub fn same(&self, other: &CamTool) -> bool {
        self.number == other.number && self.record == other.record
    }

    /// The same tool with `diameter` in place of its own: what a diameter typed on a bar makes of the tool offered. A
    /// flat end mill and a drill take it; the other kinds keep their sizes, which come whole from a library.
    #[must_use]
    pub fn with_diameter(&self, diameter: Length) -> CamTool {
        let shape = match self.record.shape {
            CutterShape::FlatEnd(size) => CutterShape::FlatEnd(FlatEndMillSize { diameter, ..size }),
            CutterShape::Drill(size) => {
                CutterShape::Drill(DrillSize { size: TwistDrillSize { diameter, ..size.size }, ..size })
            }
            other @ (CutterShape::BallEnd(_)
            | CutterShape::BullNose(_)
            | CutterShape::VBit(_)
            | CutterShape::Chamfer(_)) => other,
        };
        CamTool { record: ToolRecord { shape, ..self.record.clone() }, origin: ToolOrigin::Typed, ..self.clone() }
    }

    /// The cutting diameter.
    #[must_use]
    pub fn diameter(&self) -> Length {
        self.record.shape.diameter()
    }

    /// Half the cutting diameter: the step down and the leads of a fresh cut.
    #[must_use]
    pub fn radius(&self) -> Length {
        Length::mm(self.diameter().mm / 2.0)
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

    /// The flat end mill a cut of walls takes.
    ///
    /// # Errors
    ///
    /// The refusal of [`CutterShape::flat_end_mill`].
    pub fn mill(&self) -> Result<FlatEndMill, InputRefusal> {
        self.record.shape.flat_end_mill()
    }

    /// The twist drill a drilling takes.
    ///
    /// # Errors
    ///
    /// The refusal of [`CutterShape::twist_drill`].
    pub fn twist_drill(&self) -> Result<TwistDrill, InputRefusal> {
        self.record.shape.twist_drill()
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
