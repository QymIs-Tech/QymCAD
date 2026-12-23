//! THE PROGRAM: it composes the crates of the workspace and holds no logic of theirs.
//!
//! - [`run`]: the process from its start to its end. The lifecycle of the run (journal, run lock, panic hook, the
//!   signals that end the process cleanly) starts first and ends on every way out; the graphics are chosen before the
//!   window opens and handed to the toolkit, so the window and the 3D picture share one device; a start that cannot go
//!   on is said to the person by the system's own message.
//! - The program itself: one value owning the session, the registry of every workbench, the tool in
//!   hand, the plugins, the words, the settings, the home and the lifecycle. Every job is the door of the crate it
//!   belongs to; what is written here is wiring: the start, the program's request type ([`Ask`]), the frame driven in
//!   the shell's fixed phases, the adapter that turns the registry into the shell's contributions, and the doors the
//!   lower crates ask the program to implement (a plugin's document, words and journal; the fonts; the system's file
//!   chooser).
//! - [`harness`]: THE one door a check drives the program through - started on a given home, run frame by frame with
//!   the toolkit's raw input, read as the accessibility tree and as a picture of the 3D view.

mod ask;
mod doors;
pub mod harness;
mod help_tables;
mod laid;
mod look;
mod panels;
mod program;
mod registry;
mod said;
mod scene;
mod start;
mod window;
mod window_picture;

pub use ask::{
    Ask, BenchEvent, ChooseFor, CommandAsk, DeleteAsk, ExpandAsk, FileAsk, HistoryMove, Opening, RenameAsk, SwitchAsk,
    ToolAsk,
};
pub use said::AppSaid;
pub use start::StartFailure;

use std::process::ExitCode;

/// RUN THE PROGRAM: start the process, open the window, run it until it closes, end the process. The exit code is a
/// failure only when the program could not start; the reason was said to the person and written to the journal.
/// Started with [`CHECK_START`] among its arguments, the program starts without a window and ends at once: a check of
/// the built program, which shows nothing and answers by its exit code and journal.
#[must_use = "the exit code is what `main` returns to the system"]
pub fn run() -> ExitCode {
    // The heaps of the C library are bounded before any thread of the program starts: the limit is fixed when the
    // ninth heap is made (`OcctFactory::bound_heaps`).
    qymcad_occt::OcctFactory::bound_heaps();
    if std::env::args().any(|argument| argument == CHECK_START) {
        return window::check_start();
    }
    let ended = window::run();
    if ended == ExitCode::SUCCESS {
        // everything of the person is written; what still runs on the threads is left as it is
        qymcad_occt::OcctFactory::leave();
    }
    ended
}

/// The argument that starts the program without a window, for a check of the built program.
pub const CHECK_START: &str = "--check-start";
