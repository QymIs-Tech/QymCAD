//! The session: the one owner of an open document, and the doors that change it.
//!
//! - [`Session::run`]: THE EDIT DOOR. An [`qymcad_ops::OpRequest`] runs as one named undo step through
//!   [`qymcad_doc::History::run`] and [`qymcad_ops::run`], or is refused and nothing changes. A change of topology
//!   revalidates the selection and the active context in the same run; the rebuild follows the new head by itself.
//! - [`Session::gesture`], [`Session::undo`], [`Session::redo`], [`Session::take_back`], [`Session::sketch_scope`]: the
//!   other ways the history moves. [`Session::navigate`], [`Session::select`], [`Session::view`],
//!   [`Session::lend_view`]: session state, never a step, never dirty.
//! - A rebuild the person stops, or one that unwinds, takes back the edit it was deriving ([`Session::stop_rebuild`]).
//! - [`Session::file`], [`Session::unsaved`], [`Session::close`]: the files service (new, open, save, templates,
//!   autosave, recovery, import, export of bodies and sketches, library parts saved and put in, the end of the
//!   program), every touch of the disk in a job. [`Session::answer`] lands a file waiting for its units or its plane.
//! - [`Session::clip`]: the clipboard, which survives documents; a paste is a request of the edit door.
//! - [`Session::ask_kernel`]: a question about bodies without waiting, a body only in the bundle loaded first. New and
//!   Open replace the whole per-document host, so nothing of the previous document survives. The document is dirty
//!   exactly when its head is not the revision last written, loaded or created ([`SavedMark`]).
//! - [`Session::tick`]: once per frame, jobs land, the rebuild follows, trials start, the counts of surfaces a tool
//!   asked of a mesh start ([`qymcad_ops::DerivedFacts::surface_kinds`]), the autosave is written. A
//!   rebuild that finds projections with edges no curve holds has them laid, one step per sketch.
//! - The session implements [`qymcad_ops::OpDoor`] for tools: the check with the real derived facts and trials, and
//!   the preview by the kernel's trial, waiting for the person to stop typing and kept per request.
//! - [`Session::read`]: the [`SessionView`] the window, the tools and the harness read.
//! - [`Session::drag_lead`]: what a drag of a body leads in the active context, by the one rule of the operations
//!   ([`qymcad_ops::drag_lead`]) the session's pull reads too.
//!
//! Every thread is a job of the one job runner on the one thread budget; nothing here starts a thread.

mod autosave;
mod chooser;
mod clip;
mod copies;
mod derived;
mod door;
mod drawings;
mod export;
mod export_files;
mod facts;
mod filejobs;
mod files;
mod first_names;
mod host;
mod import;
mod journal;
mod kinds;
mod lay;
mod left_out;
mod levels;
mod library;
mod loan;
mod mesh_copy;
mod outcome;
mod output;
mod pieces;
mod pool;
mod probe;
mod rollback;
mod sample;
mod seat;
mod seats;
mod section_view;
mod session;
mod side_kernel;
mod stood;
mod tick;
mod trouble;
mod undo;
mod view;

pub use autosave::{AutosaveManifest, Dirty, NoRunsSeen, RecoveryOffer, RunsSeen, beside};
pub use chooser::{ChooserFor, ChooserStart, DocName, DocTitle, Slate};
pub use clip::{Clip, ClipOutcome};
pub use copies::CopyRefused;
pub use export::{ExportAsk, MESH_PRESETS, MeshDeflection, MeshDetail, MeshPreset, ShownNames, SketchExportAsk};
pub use export_files::{FilesExportAsk, NamedBytes};
pub use facts::Facts;
pub use files::{
    Choice, ChosenFile, CloseIntent, CloseOutcome, Dialog, FileOutcome, FileRequest, Leaving, UnsavedAnswer,
    UnsavedQuestion, Unwritten,
};
pub use host::{DocFile, SavedMark};
pub use import::{
    AskWhy, Factors, ImportFrom, ImportRequest, ImportUnits, ModelSize, PendingAnswer, PendingLanding, PendingQuestion,
    ScaleQuestion, SeatAnswer, lets_go, unit_by_factor,
};
pub use journal::{JournalSink, NoJournal};
pub use library::{InsertPartAsk, SavePartAsk};
pub use loan::{Lent, ViewLoan};
pub use outcome::{ContextChange, GestureStep, NavRefused, Navigated, OpOutcome, SketchScopeChange, Tick};
pub use pool::PoolMove;
pub use probe::{DEBOUNCE, Trials};
pub use seats::SeatLostQuestion;
pub use section_view::SectionView;
pub use session::{NewKind, Session, SessionStart, SketchScoped};
pub use view::{RowsKey, SessionView};
