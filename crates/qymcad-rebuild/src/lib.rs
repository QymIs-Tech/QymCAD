//! The derived data of a document, and the one pass that derives it.
//!
//! - [`derive()`]: THE PASS. A revision ([`qymcad_doc::DocState`]), the previous derived data as a memo and the
//!   document's kernel session in; the [`Derived`] data of that revision out: every node's [`NodeOutcome`], every body
//!   ([`BodyDerived`]) under its [`BodyKey`], every datum's [`DatumPlace`], every sketch plane, the solved
//!   [`AssemblyDerived`], the table of topological names, and the one [`RebuildReport`] of the run. Pure: it never
//!   sees a writable document, and the same inputs give the same derived data on one thread or many.
//! - [`RecipeKey`] and [`plan`]: a node needs work iff its recipe key differs from the memo's. There is no dirty flag
//!   and no "ask for a rebuild"; [`RebuildPlan`] says what a run will build, in [`Wave`]s.
//! - [`Rebuilder`]: THE SCHEDULER. It follows the head revision by itself and runs the pass as a job of the one job
//!   runner on the document's [`KernelHost`]; a shape only in the bundle is loaded when it is wanted
//!   ([`Rebuilder::want`]).
//! - [`body_operation`], [`asm_problem`]: the translators from records to the kernel's build request and the solver's
//!   assembly problem, asked by the pass and by a tool's trial alike; [`pull_poses`]: that problem solved with a
//!   grabbed point led toward the pointer, what a drag of a mechanism moves.
//! - [`part_body_of`]: the body a part leaves at the rollback bar by the document alone, THE part-body rule, read when
//!   nothing is built yet.
//! - [`part_body_after`]: the same body after a node, what a node put in there works on.
//! - [`export_set`]: which bodies an export writes, where and in what form.
//! - [`blend_chain`]: the edges a blend of the edges asked takes, along their tangent chain or not, before it is
//!   built.
//! - [`interference`]: which bodies of different parts of an assembly go into each other, asked on demand and
//!   remembered by revision ([`InterferenceMemo`]).
//! - [`RebuildRefusal`]: what the translation itself refuses, in words.
//!
//! Nothing here writes the document, and nothing derived is ever stored in it.

mod again;
mod anchors;
mod assembly;
mod axis;
mod blend_chain;
mod body;
mod build;
mod cache;
mod chain;
mod ctx;
mod datum;
mod derive;
mod derived;
mod export;
mod first_names;
mod frame;
mod graph;
mod holding;
mod host;
mod imports;
mod interference;
mod key;
mod land;
mod letters;
mod mesh_edges;
mod mesh_placed;
mod mesh_split;
mod note;
mod opened;
mod pass;
mod pattern;
mod pieces;
mod plan;
mod project;
mod rebuilder;
mod refusal;
mod report;
mod resolve;
mod saved;
mod sketch;
mod translate;
mod wave;

pub use assembly::{PullOf, PullOn, asm_problem, pull_poses};
pub use blend_chain::{ChainAnswer, ChainAsk, blend_chain};
pub use body::BodyKey;
pub use cache::{CACHE_VERSION, CacheRefusal};
pub use chain::{part_body_after, part_body_of, passed_on};
pub use derive::{EmbeddedFiles, RebuildWatch, derive};
pub use derived::{
    AssemblyDerived, AssemblyFault, BodyDerived, DatumPlace, Derived, DerivedRev, Found, FoundBy, Kept, NodeDerived,
    NodeOutcome, PieceAt, PieceMemo, SettledCopy, ShapeHeld, Sheetness, SketchDerived, SketchSettled, SlotOf, Standing,
    SurfacePlace, TangentPlaces, ToLay, UnbuiltCause, mesh_within,
};
pub use export::{ExportItem, ExportSet, ExportShape, ExportTarget, export_set};
pub use first_names::{MadeBody, earliest_consumed, first_names, made_bodies};
pub use frame::FrameOf;
pub use holding::{FreedomAsk, FreedomMemo, component_freedom, rule_state};
pub use host::{AskAnswer, KernelHost, SaveTry, TrialTry};
pub use imports::ImportReads;
pub use interference::{
    Interference, InterferenceAnswer, InterferenceAsk, InterferenceMemo, Interferences, interference,
};
pub use key::RecipeKey;
pub use mesh_edges::{GivenFace, drawn_faces, drawn_mesh};
pub use mesh_placed::{MeshTrial, mesh_trial};
pub use note::{KeptNote, NodeNote};
pub use opened::{KeptShape, ShownBody, shown_body};
pub use plan::{RebuildPlan, Wave, plan};
pub use rebuilder::{BodyAsk, Moved, RebuildLanding, Rebuilder, Rebuilt, RunHolds, StopOutcome, Wanted};
pub use refusal::RebuildRefusal;
pub use report::{NodeFailure, Rebound, RebuildEnd, RebuildReport};
pub use resolve::on_shape::{NameOn, ShapeNames, name_on};
pub use saved::{BodyChange, Otherwise, SavedBodies};
pub use translate::{body_operation, plate_operation, values_read};
