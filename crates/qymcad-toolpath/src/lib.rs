//! The language of a toolpath and the strategies that write it: what a cutter does, in the frame of its setup, before
//! any controller is told.
//!
//! - [`Move`] is one move of the cutter: a rapid, a straight feed or an arc in the XY plane (a helix where Z changes
//!   along it), with its [`MoveKind`] (rapid, cut, plunge, ramp, lead-in, lead-out, retract) and the [`FeedRef`] it
//!   runs at. G0, G1, G2 and G3 are the words of the post, never of this crate.
//! - [`Toolpath`] is the moves of one operation and the [`FeedTable`] their references read; it is made only by a
//!   [`ToolpathWriter`], which refuses a fed move from an unknown place, an arc whose ends are off one circle and a
//!   whole turn in one move.
//! - [`Program`] is the steps a post writes into one file: notes, tool changes, the spindle, the coolant, the feeds,
//!   dwells, moves and drilling cycles; made only by a [`ProgramWriter`], which refuses a cut with no tool or with the
//!   spindle stopped.
//! - [`EndMill`] is the cutter of a 2D strategy; [`Heights`] the four Z levels of an operation and
//!   [`Heights::levels`] the one division of a depth into passes.
//! - [`ProfileJob::toolpath`] is the 2D profile: chains of exact plane curves offset by the one offset of the program
//!   ([`qymcad_curve2::Contour::offset_joined`]), cut level by level, entered and left by leads, climb or
//!   conventional.
//! - [`Course`] is the way a move goes; [`Sweep3`] a cutter swept along it, [`BlockLeft`] what is left of a block as
//!   cutters pass over it, [`Clocked`] a path against the clock: what a simulation reads.
//! - [`Surface`] is a part as triangles, [`Dropped`] a cutter over it: how low its tip may stand at a place, along a
//!   line, and the places it may stand at a height.
//! - [`RoughJob::toolpath`] is a part roughed out of its stock layer by layer; [`WaterlineJob::toolpath`] its steep
//!   walls finished by levels, [`ParallelJob::toolpath`] its surface by rows, a step or a ridge apart,
//!   [`PencilJob::toolpath`] its inner corners along them; [`ProjectJob::toolpath`] curves engraved into it at a depth.
//! - [`Toolpath::moved`], [`Toolpath::joined`], [`DrillCycle::moved`]: the copies of a path laid by a shift or a turn,
//!   one after another ([`MovedRefusal`] for a mirror).
//! - [`WorkOffset`] is the offset of the controller (`G54`, ...) that holds the zero of a setup.
//!
//! Coordinates are absolute millimetres in the frame of the setup. Nothing here holds words: every refusal says
//! itself through [`qymcad_phrase::Said`].

mod adaptive;
mod before;
mod bore;
mod clock;
mod closing;
mod compensation;
mod course;
mod cut;
mod cutter;
mod cutting;
mod drawn;
mod drill;
mod entry;
mod face;
mod flats;
mod holder;
mod hole_cutter;
mod input;
mod laid;
mod lead;
mod left;
mod link;
mod moved;
mod moves;
mod offset;
mod order;
mod over;
mod parallel;
mod pencil;
mod piece;
mod plain;
mod pocket;
mod preset;
mod profile;
mod program;
mod project;
mod rate;
mod reach;
mod records;
mod relief;
mod rings;
mod rough;
mod said;
mod slope;
mod spelt;
mod stock_rooms;
mod surface;
mod sweep;
mod tabs;
mod thread_mill;
mod told_line;
mod tool;
mod vcarve;
mod waterline;

pub use bore::{BoreClear, BoreJob, BoreRefusal, HoleLevels, RoundAt, RoundEnd};
pub use clock::{ChangeSeconds, Clocked, Moment, PathLink, Spent, Stretch};
pub use compensation::{CompSide, CompSpan, Compensation, Told, ToldStep};
pub use course::{Course, Helix};
pub use cutter::{
    BullNoseSize, ChamferAsk, ChamferCut, ConeSize, CutterClass, CutterShape, CutterUse, DrillSize, FaceMillSize,
    RoundTipSize, TapSize, TaperedBallSize, ThreadMillForm, ThreadMillSize,
};
pub use cutting::{
    ChipLoadPoint, CutterMaterial, CuttingAsk, CuttingPlan, CuttingRefusal, CuttingRemark, Engagement, MachineFrame,
    MachineLimits, MaterialCutting, MaterialProblem, SpindleIntent, SpindleLimits, cutting_rates,
};
pub use drawn::{CourseRun, DrawnRun, RunKind};
pub use drill::{DrillJob, HoleAt};
pub use entry::{Between, Entry, EntryRefusal, EntrySlope, HelixEntry};
pub use face::{FaceJob, FaceRefusal, FaceRows, RunOut};
pub use flats::{FlatArea, FlatsJob};
pub use holder::{Holder, HolderStep, SpindleNose, StepOver};
pub use hole_cutter::{HoleCutter, Tap, ThreadMill};
pub use input::{FinishStock, Heights, HeightsSpec, InputRefusal, Lead, LeadSize, Leads, StepDown, Stepover};
pub use left::{
    BlockAsk, BlockGrid, BlockLeft, BlockRefusal, CellAt, Column, CutDone, Gap, HeightTile, SweepTurn, TILE, TileLayer,
    TileMaterial, TilePlace, TurnsTaken,
};
pub use moved::MovedRefusal;
pub use moves::{
    ArcTo, FeedRef, FeedTable, Leg, Motion, MotionShape, Move, MoveKind, MoveRefusal, Start, Toolpath, ToolpathWriter,
};
pub use offset::WorkOffset;
pub use order::{shortest_order, way_length};
pub use parallel::{ParallelJob, ParallelRefusal, RowsApart};
pub use pencil::{JointAngle, PencilJob, PencilRefusal, SidePasses};
pub use pocket::{ClearBy, PocketJob, PocketRefusal, RestBar, RestPocket, RestRefusal};
pub use preset::{CutterPreset, PresetChip, PresetFor};
pub use profile::{Aside, Direction, ProfileJob, ProfileRefusal, Side, SidedChain, StockOutline};
pub use program::{
    CompWord, Coolant, CycleReturn, DrillCycle, DrillSpec, Dwell, Peck, Program, ProgramRefusal, ProgramWriter,
    Spindle, SpindleTurn, Step, ToolChange,
};
pub use project::{EngravedDepth, ProjectJob, ProjectRefusal};
pub use rate::{AxisFeeds, Feed, SpindleSpeed};
pub use reach::{
    BodyHeld, BodyIs, DrawnPiece, Ground, Known, PieceSweep, Pieces, Reached, TOUCHED, ToolPiece, ToolReach, Wrong,
    wrong_in,
};
pub use records::{Bought, ChipFlow, MaterialFamily, MaterialRecord, RecordName, ToolBody, ToolRecord};
pub use relief::InnerCorners;
pub use rough::{FlatLevels, RoughJob, RoughOrder, RoughPath, RoughRefusal};
pub use said::{class_key, class_word};
pub use slope::{Scallop, SlopeEnds, SlopeRange};
pub use spelt::CycleMove;
pub use surface::{Dropped, Followed, FreeAsk, Leave, Rest, Surface, SurfaceRefusal};
pub use sweep::{Bottom, CutterSwept, Reach, Reaching, Sweep3};
pub use tabs::{Tabs, TabsSpec};
pub use thread_mill::{ThreadAt, ThreadMillJob, ThreadRefusal};
pub use tool::{EndMill, FlatEndMillSize, ToolDiameter, ToolNumber, TwistDrill, TwistDrillSize};
pub use vcarve::{CarveRefusal, VCarveJob};
pub use waterline::{DownBy, WaterlineJob, WaterlineRefusal};
