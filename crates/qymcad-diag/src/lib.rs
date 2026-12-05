//! What the program leaves behind when it goes wrong, and how it starts more safely after.
//!
//! - [`Lifecycle`]: the one owner of the start and the end of the process - the run [`Journal`] of typed
//!   [`JournalEvent`]s, the panic hook, the signals that end the process (a shutdown is a clean end, not a crash), and
//!   the report of a run that stopped without a word.
//! - [`CrashReport`]: one builder for a panic, a failed start, a lost device and a silent death; home paths masked.
//! - [`DiagnosticBlock`], [`BuildStamp`]: the build and the machine, in English, written once per report.
//! - [`GraphicsLadder`], [`plan_graphics`]: the step a start draws at after a run that died drawing, and the plan of
//!   adapter, backend and samples, with the samples clamped to what the chosen device probed.
//! - [`RunJournals`], [`RunLife`]: which runs are alive, told by the lock each run holds beside its journal while its
//!   process runs.
//! - [`ProblemDraft`], [`issue_url`], [`collect_report`]: the problem report form's address and its folder of files.
//! - [`support_ways`]: the ways to support the author, a resource baked into the binary.
//!
//! There are no process statics except the panic hook, which holds the lifecycle's shared state.

mod block;
mod graphics;
mod journal;
mod lifecycle;
mod problem;
mod report;
mod runs;
mod stamp;
mod support;

pub use block::{DiagnosticBlock, OsLine, REFUSALS_KEPT, WindowSize};
pub use graphics::{
    AdapterOffer, DeviceKind, Draws, GraphicsAsk, GraphicsLadder, GraphicsPlan, PlannedAdapter, StepWhy, plan_graphics,
    ranked,
};
pub use journal::{
    DREW_A_WHILE_FRAMES, EndedBy, FrameMeter, JOURNAL_LIMIT, Journal, JournalEvent, OperationName, SurfaceTally,
};
pub use lifecycle::{EndAsked, JournalSink, Lifecycle, PreviousRun, Started};
pub use problem::{
    Attachment, ISSUES_NEW, IssueUrl, ProblemDraft, ReportFolder, ReportSources, UrlBudget, collect_report, issue_url,
    report_text,
};
pub use report::{CrashCause, CrashReport, DocumentPaths, HomeMask, ReportFacts, ReportText, TRAIL_LENGTH, Trail};
pub use runs::{ProcessMark, RunJournals, RunLife};
pub use stamp::{BuildStamp, CommitStamp, Tree};
pub use support::{SupportWay, support_ways};
