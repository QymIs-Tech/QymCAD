//! The data of the Machining: the CAM section of a document and the operations that change it. The one job owned
//! here: what the CAM keeps of a document - the parts brought in as copies of bodies of the CAD, each with where it
//! came from and its fingerprint - and the pure check and write of every change of it, as a change of the add-on's
//! section ([`qymcad_doc::SectionChange`]). No kernel, no session, no words of the interface: the shape bytes come in
//! as values, the refusals go out as phrases.
//!
//! - [`CamSection`], [`ImportedPart`], [`PartCopyId`], [`PartSource`]: the section's data and its
//!   invariants (one copy per source body, ids never reused, one side file per copy).
//! - [`Fingerprint`], [`drift`]: whether a part changed in the CAD since it was copied, or was only rebuilt.
//! - [`KitAsk`], [`KitHeld`], [`CamSection::kit_in`]: the machine and the controller of the project, and the kit
//!   a setup is written for.
//! - [`Setup`], [`SetupId`], [`CamSection::measured`]: a setup of parts, its stock, its zero, its offset and its
//!   place on the table, and the one measure of its stock and zero.
//! - [`CamOperation`], [`OperationKind`], [`ContourRecord`]: an operation of a setup and the values it was asked with.
//! - [`CurvesTaken`], [`CurvesFrom`]: the curves an operation runs along, of a copy or of a sketch, as they were taken.
//! - [`PlanRow`], [`ManualStep`], [`StepWords`]: a row of the plan - an operation, or a step done by hand between
//!   operations - in the one order of the plan.
//! - [`CamOp`], [`RecordOp`], [`check`], [`apply`]: bring parts in, bring one in again, take one out; make, change and
//!   remove a setup; add, change and remove an operation; name, leave out, copy and carry the rows of the plan.
//! - [`StockMaterial`], [`GivenBy`], [`offered_rates`]: the material of a setup and the feeds and speeds it offers.
//! - [`CamSection::lets_go_before`], [`CamSection::cut_loose`]: the operation of a plan that lets go of what a
//!   later one cuts.
//! - [`CamId`]: the id of a part, a setup or an operation, given once.
//! - [`read_section`], [`write_section`]: the bytes of the section, with a version of their own, so a change of the
//!   CAM's data never raises the schema of the document.
//! - [`NcProgram`], [`ProgramsFolder`], [`CamSection::program_plans`]: the programs of a setup, the folder they are
//!   written into beside the project, and which file holds which operation under which number.
//! - [`OpGeometry`], [`OperationKind::blanked`], [`OperationKind::taking`]: an operation told apart from what it was
//!   taken on.
//! - [`OpTemplate`], [`TemplateLibrary`]: a template of operations, a record of a library of the person's, laid on
//!   new geometry as rows of the plan ([`RowDraft`]).
//! - [`OpCopies`], [`laid_path`]: an operation cut again at copies in a row, a grid or a turn, and its path at every
//!   copy.
//! - [`CamRefusal`]: why, in words.

mod aside;
mod carve;
mod chamfer;
mod clash;
mod codec;
mod compared;
mod contour;
mod copies;
mod curves;
mod cuts;
mod cuts_what;
mod drill;
mod engrave;
mod entries;
mod face;
mod face_path;
mod fixture;
mod flats;
mod geometry;
mod height_refs;
mod helical;
mod id;
mod imported;
mod kit;
mod let_go;
mod manual;
mod op;
mod op_zero;
mod operation;
mod path;
mod pocket;
mod pocket_path;
mod print;
mod program;
mod rates;
mod records;
mod refusal;
mod rest_path;
mod rows;
mod section;
mod setup;
mod sheet;
mod simulate;
mod slot;
mod source;
mod stock;
mod stored;
mod surface;
mod surface_path;
mod surface_ways;
mod template;
mod tool;
mod tool_order;
mod travel;
mod uncut;
mod values;
mod zero;

pub use aside::thin_walls_left;
pub use chamfer::{ChamferRecord, ChamferRun, FIRST_CHAMFER, FIRST_TIP_OFFSET};
pub use clash::{ClashAsk, ClashGrounds, ClashKind, GroundsAsk, PathClash, path_clashes};
pub use codec::{SECTION_VERSION, read_section, write_section};
pub use compared::{Compared, OffAsk, OffPart, OffParts, PartsCompared, off_parts};
pub use contour::{ContourRecord, ContourSide, OpTabs};
pub use copies::{CopiesOrder, CopyCut, OpCopies, PointCopies, laid_path};
pub use curves::{CopyPick, CopyTaken, CurveRun, CurvesFrom, CurvesTaken, SketchPick, SketchSource, runs_print};
pub use cuts::OpCut;
pub use cuts_what::CutsWhat;
pub use drill::{
    CycleBack, DeepHole, Diameters, DrillBottom, DrillCycleKind, DrillCycles, DrillHeights, DrillInput, DrillRates,
    DrillRecord, DrillValues, HoleEndKept, HoleMouthKept, HoleTaken, HolesFrom, HolesTaken, drill_cycles, holes_print,
};
pub use engrave::{EngraveRecord, FIRST_CARVE_DEPTH, FIRST_DEPTH};
pub use entries::{OpEntry, OpLead, OpLeads};
pub use face::{FaceRecord, FaceTo};
pub use face_path::{Before, PartLevels, SetupFound};
pub use fixture::{
    BlockSize, BoltSize, CopyLaid, Fixture, FixtureAt, FixtureBox, FixtureBoxOf, FixtureChangeAsk, FixtureEntry,
    FixtureId, FixtureRecord, FixtureRefusal, FixtureShape, FixtureStands, FixturesAsk, FixturesLaid, StrapSize,
    fixtures_laid,
};
pub use flats::{FlatPasses, FlatTaken, FlatsOf, FlatsRecord};
pub use geometry::{GeometryMisfit, OpGeometry};
pub use height_refs::HeightRefs;
pub use helical::{BoreRecord, HelicalHeights, ThreadKept, ThreadRecord, ThreadValues};
pub use id::{CamId, CamToolId, OperationId, OperationRecord, PartCopyId, PartRecord, SetupId, SetupRecord, ToolKind};
pub use imported::{ImportedPart, Lay, OwnOutlines, copy_name};
pub use kit::{KitAsk, KitBytes, KitHeld, KitHome, KitPart, ResourceText, kit_name};
pub use let_go::{AskedAt, CutLoose};
pub use manual::{ManualStep, PlanRow, RowEntry, RowUse, StepWords, StepsAround};
pub use op::{Applied, Bring, CamOp, CopyHeld, ImportAsk, LayAsk, Made, ReimportAsk, RemoveAsk, apply, check};
pub use op_zero::{Doubted, OpZero, TouchDoubt, TouchFace, TouchFault, TouchOff, ZeroIn};
pub use operation::{CamOperation, CutView, OperationDraft, OperationEntry, OperationKind, TakenFrom, ToolValues};
pub use path::{
    OperationInput, OperationParts, PathInput, PathOf, PathWork, contour_path, flats_unreached, operation_path,
};
pub use pocket::{PocketRecord, WindowsIn};
pub use pocket_path::{PocketInput, pocket_path};
pub use print::{Drift, Fingerprint, Seen, drift};
pub use program::{
    FolderChosen, NcProgram, ProgramChangeAsk, ProgramEntry, ProgramFile, ProgramId, ProgramNumber, ProgramOf,
    ProgramOps, ProgramPlan, ProgramRecord, ProgramUnread, ProgramsFolder,
};
pub use rates::{CutRatesBy, DrillRatesBy, GivenBy, RatesAsk, RatesOffered, StockMaterial, offered_rates};
pub use records::{
    CopiesAsk, ManualChangeAsk, OperationChangeAsk, RecordOp, RowDraft, SetupAsk, SetupChangeAsk, ToolChangeAsk,
};
pub use refusal::CamRefusal;
pub use rows::{MoveAsk, RenameAsk, Renamed, RowPlace, RowsCarryAsk, RowsUseAsk, SetupCopyAsk};
pub use section::{CamSection, PartEntry, SetupFor};
pub use setup::{
    FaceAsk, FaceDown, KitCopy, Setup, SetupEntry, SetupKit, SetupLaid, SetupSide, TablePlace, XAlong, ZeroHeight,
};
pub use sheet::{
    CutHeights, SetupSheet, SheetAsk, SheetChanges, SheetLengths, SheetOperation, SheetPath, SheetStock, SheetTimes,
    SheetTool, SheetZero, StandsOut,
};
pub use simulate::{
    CutterAt, LeaveAsk, RestBefore, SimAsk, SimEvent, SimEventKind, SimLeftOut, SimOperation, SimParts, SimRun,
    SimStep, Simulation, StockAt, StockFound, StockLeft, StockStart, left_after, simulate, with_nose,
};
pub use slot::SlotRecord;
pub use source::{PartSource, ShapeSource, SheetSource, SourceOf};
pub use stock::{
    BarAxis, BarEnds, BarOwn, BarSize, BarSizes, BodyStock, BoxSizes, FixedBox, Margins, MarginsAsked, PartsAt,
    RestStock, RoundBar, Stock, StockFault, StockForm,
};
pub use surface::{
    MOST_PENCIL_PASSES, ParallelWay, PencilWay, ProjectWay, RoughWay, SlopeSpan, SurfaceRecord, SurfaceStep,
    SurfaceWay, WaterlineWay,
};
pub use surface_path::{PartMesh, PartsSurface, SurfaceCut, SurfaceFault, SurfaceInput, surface_path};
pub use template::{
    GeometryRule, OpTemplate, TemplateDrafts, TemplateLibrary, TemplateOperation, TemplateProblem, TemplateStep,
    built_in_templates,
};
pub use tool::{CamTool, LibraryRecord, TableTool, ToolOrigin};
pub use tool_order::ToolOrderMade;
pub use travel::{FeedHeight, TravelHeights};
pub use uncut::Uncut;
pub use values::{HeightAt, HeightFrom, JobValues, OpHeights, OpRates};
pub use zero::{Along, BoxPoint, PartPoint, ZeroAt};
