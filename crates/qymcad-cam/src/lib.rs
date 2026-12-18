//! The data of the Machining: the CAM section of a document and the operations that change it. The one job owned
//! here: what the CAM keeps of a document - the parts brought in as copies of bodies of the CAD, each with where it
//! came from and its fingerprint - and the pure check and write of every change of it, as a change of the add-on's
//! section ([`qymcad_doc::SectionChange`]). No kernel, no session, no words of the interface: the shape bytes come in
//! as values, the refusals go out as phrases.
//!
//! - [`CamSection`], [`ImportedPart`], [`PartCopyId`], [`PartSource`], [`PartExtent`]: the section's data and its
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
//! - [`StockMaterial`], [`RateBy`], [`offered_rates`]: the material of a setup and the feeds and speeds it offers.
//! - [`CamSection::lets_go_before`], [`CamSection::cut_loose`]: the operation of a plan that lets go of what a
//!   later one cuts.
//! - [`CamId`]: the id of a part, a setup or an operation, given once.
//! - [`read_section`], [`write_section`]: the bytes of the section, with a version of their own, so a change of the
//!   CAM's data never raises the schema of the document.
//! - [`CamRefusal`]: why, in words.

mod carve;
mod chamfer;
mod codec;
mod curves;
mod drill;
mod engrave;
mod entries;
mod face;
mod flats;
mod helical;
mod id;
mod kit;
mod let_go;
mod manual;
mod op;
mod operation;
mod path;
mod pocket;
mod print;
mod rates;
mod records;
mod refusal;
mod rows;
mod section;
mod setup;
mod simulate;
mod slot;
mod source;
mod stored;
mod tool;
mod v1;
mod v2;
mod v4;

pub use chamfer::{ChamferRecord, ChamferRun, FIRST_CHAMFER, FIRST_TIP_OFFSET};
pub use codec::{SECTION_VERSION, read_section, write_section};
pub use curves::{CopyPick, CopyTaken, CurveRun, CurvesFrom, CurvesTaken, SketchPick, SketchSource, runs_print};
pub use drill::{
    CycleBack, DeepHole, DrillBottom, DrillCycleKind, DrillCycles, DrillHeights, DrillInput, DrillRates, DrillRecord,
    DrillValues, HoleEndKept, HoleMouthKept, HoleTaken, HolesFrom, HolesTaken, drill_cycles, holes_print,
};
pub use engrave::{EngraveRecord, FIRST_CARVE_DEPTH, FIRST_DEPTH};
pub use entries::{OpEntry, OpLead, OpStart};
pub use face::FaceRecord;
pub use flats::{FlatPasses, FlatTaken, FlatsOf, FlatsRecord};
pub use helical::{BoreRecord, HelicalHeights, ThreadKept, ThreadRecord, ThreadValues};
pub use id::{CamId, CamToolId, OperationId, OperationRecord, PartCopyId, PartRecord, SetupId, SetupRecord, ToolKind};
pub use kit::{KitAsk, KitBytes, KitHeld, KitHome, KitPart, ResourceText, kit_name};
pub use let_go::{AskedAt, CutLoose};
pub use manual::{ManualStep, PlanRow, RowEntry, RowUse, StepWords, StepsAround};
pub use op::{Applied, Bring, CamOp, CopyHeld, ImportAsk, Made, ReimportAsk, RemoveAsk, apply, check};
pub use operation::{
    CamOperation, ContourRecord, ContourSide, CutView, HeightAt, HeightFrom, JobValues, OpHeights, OpRates, OpTabs,
    OperationDraft, OperationEntry, OperationKind, TakenFrom, ToolValues,
};
pub use path::{
    HeightRefs, OperationInput, OperationParts, PathInput, PathOf, PathWork, PocketInput, contour_path,
    flats_unreached, operation_path, pocket_path,
};
pub use pocket::{PocketRecord, WindowsIn};
pub use print::{Drift, Fingerprint, Seen, drift};
pub use rates::{CutRatesBy, DrillRatesBy, RateBy, RatesAsk, RatesOffered, StockMaterial, offered_rates};
pub use records::{ManualChangeAsk, OperationChangeAsk, RecordOp, SetupAsk, SetupChangeAsk, ToolChangeAsk};
pub use refusal::CamRefusal;
pub use rows::{OperationMoveAsk, RenameAsk, Renamed, RowPlace, RowsCarryAsk, RowsUseAsk, SetupCopyAsk};
pub use section::{CamSection, ImportedPart, PartEntry, PartExtent, SetupFor, copy_name};
pub use setup::{
    KitCopy, Margins, MarginsAsked, Setup, SetupEntry, SetupKit, SetupLaid, SetupSide, Stock, TablePlace, TopCorner,
    ZeroAt,
};
pub use simulate::{
    CutterAt, SimAsk, SimEvent, SimEventKind, SimLeftOut, SimOperation, SimParts, SimRun, SimStep, Simulation, StockAt,
    simulate,
};
pub use slot::SlotRecord;
pub use source::{PartSource, ShapeSource, SheetSource, SourceOf};
pub use tool::{CamTool, LibraryRecord, TableTool, ToolOrigin};
