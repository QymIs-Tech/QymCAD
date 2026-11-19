//! Crash reports: one builder for every way a run can go wrong, one file per report, shown once at the next start.
//!
//! A report keeps what cannot be recovered afterwards: the block of the build and the machine, the trail of operations
//! (recorded when an operation opens, so the one that killed the program is in it), the paths of the document and its
//! autosave (not the geometry: the files are on disk already), the place and the backtrace. Home paths are masked: the
//! file is meant to be attached to a public report, and a home folder carries a person's name.

use std::collections::VecDeque;
use std::fs::OpenOptions;
use std::io::Write;
use std::path::{Path, PathBuf};

use qymcad_home::{Folder, Home, Refusal, UnixSecs};
use qymcad_phrase::{Phrase, key};

use crate::block::DiagnosticBlock;
use crate::journal::{JournalEvent, OperationName};

/// How many operations the trail keeps: long enough to show how the person got there, short enough to read.
pub const TRAIL_LENGTH: usize = 20;
/// The most report names tried in one second of one process before giving up.
const MAX_NAMES: u32 = 10_000;
/// The prefix of a report file. An underscore and not a dash: `crash-` reads as a catalogue key prefix, and the check
/// that no service name reaches the screen would flag the file name for ever.
const REPORT_PREFIX: &str = "crash_";
/// The ending of a report not shown yet.
const REPORT_ENDING: &str = ".txt";
/// The ending of a report already shown; it is renamed, not deleted, so it can still be attached.
const SEEN_ENDING: &str = ".seen.txt";

/// The last operations opened, oldest first.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Trail {
    steps: VecDeque<OperationName>,
}

impl Trail {
    /// Note an operation. A command reopening itself frame after frame is noted once, or it would fill the trail with
    /// one word.
    pub fn push(&mut self, name: OperationName) {
        if self.steps.back() == Some(&name) {
            return;
        }
        self.steps.push_back(name);
        if self.steps.len() > TRAIL_LENGTH {
            self.steps.pop_front();
        }
    }

    /// The operations, oldest first.
    #[must_use]
    pub fn steps(&self) -> Vec<OperationName> {
        self.steps.iter().cloned().collect()
    }
}

/// Where the open document and its autosave live.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct DocumentPaths {
    /// The document, or none if never saved.
    pub document: Option<PathBuf>,
    /// Its autosave.
    pub autosave: Option<PathBuf>,
}

/// The home folder of whoever runs the program, replaced by `~` in every report.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct HomeMask {
    home: Option<String>,
}

impl HomeMask {
    /// The mask of this user's home folder; none when the system names no home, or names the root.
    #[must_use]
    pub fn of_this_user() -> HomeMask {
        let home = directories::UserDirs::new().map(|dirs| dirs.home_dir().to_string_lossy().into_owned());
        HomeMask::new(home.as_deref().unwrap_or(""))
    }

    /// The mask of a given home folder.
    #[must_use]
    pub fn new(home: &str) -> HomeMask {
        let usable = !home.is_empty() && home != "/";
        HomeMask { home: usable.then(|| home.to_owned()) }
    }

    /// The text with the home folder replaced by `~`.
    #[must_use]
    pub fn mask(&self, text: &str) -> String {
        match &self.home {
            Some(home) => text.replace(home.as_str(), "~"),
            None => text.to_owned(),
        }
    }
}

/// What went wrong.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum CrashCause {
    /// A panic of the program.
    Panic {
        /// What the panic said.
        message: String,
        /// `file:line:column`, or none.
        place: Option<String>,
        /// The backtrace. A stripped binary gives addresses, which still match a build of the same commit.
        backtrace: String,
    },
    /// The window never opened. The framework hands that back as an error, not a panic, and a windowed build on
    /// Windows has no standard error to print it to (reported: a machine without a graphics driver blinked and
    /// closed and left nothing).
    FailedStart {
        /// The reason the framework gave.
        reason: String,
    },
    /// The driver took the graphics device away; nothing can be drawn after it.
    DeviceLost {
        /// The reason the driver gave.
        reason: String,
    },
    /// The run before ended without a word: the program, the driver or the system stopped it. No backtrace: the
    /// process that could have given one is gone.
    StoppedWithoutAWord {
        /// Its journal, oldest first.
        last: Vec<JournalEvent>,
    },
}

/// Everything one report is made of.
#[derive(Clone, Debug)]
pub struct ReportFacts {
    /// The build and the machine.
    pub block: DiagnosticBlock,
    /// What went wrong.
    pub cause: CrashCause,
    /// The operations opened.
    pub trail: Trail,
    /// The document's paths.
    pub documents: DocumentPaths,
    /// When.
    pub at: UnixSecs,
    /// The home folder to mask.
    pub mask: HomeMask,
}

/// The text of a report.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ReportText(pub String);

/// A report on disk.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CrashReport {
    /// The file.
    pub file: PathBuf,
}

/// Which reports a listing of the folder of crashes takes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Shown {
    /// Those not shown yet.
    Unseen,
    /// Every one, shown or not.
    Either,
}

/// The refusal of a report file.
fn report_refusal(path: &Path) -> Refusal {
    Refusal::failed_at(Phrase::new(key!("diag-report-not-written")), path)
}

/// A path as a report shows it.
fn shown(path: Option<&PathBuf>, absent: &str, mask: &HomeMask) -> String {
    path.map_or_else(|| absent.to_owned(), |path| mask.mask(&path.to_string_lossy()))
}

impl CrashReport {
    /// The text of a report: the same shape for every cause, so the one window that shows them and the one form that
    /// receives them read one shape.
    #[must_use]
    pub fn compose(facts: &ReportFacts) -> ReportText {
        let mask = &facts.mask;
        let mut out = vec![facts.block.text()];
        out.push(format!("\nTime: {}\n", facts.at.iso8601()));
        match &facts.cause {
            CrashCause::Panic { message, place, .. } => {
                out.push(format!("Panic: {}\n", mask.mask(message)));
                out.push(format!("At: {}\n", mask.mask(place.as_deref().unwrap_or("(unknown)"))));
            }
            CrashCause::FailedStart { reason } => {
                out.push(format!("Could not start: {}\nAt: (before the window opened)\n", mask.mask(reason)));
            }
            CrashCause::DeviceLost { reason } => {
                out.push(format!("Graphics device lost: {}\nAt: (the graphics driver)\n", mask.mask(reason)));
            }
            CrashCause::StoppedWithoutAWord { .. } => out.push(String::from(
                "Stopped without a word: the run before this one ended without closing - the program, the graphics \
                 driver or the system stopped it.\n",
            )),
        }
        out.push(format!("Document: {}\n", shown(facts.documents.document.as_ref(), "(never saved)", mask)));
        out.push(format!("Autosave: {}\n", shown(facts.documents.autosave.as_ref(), "(none)", mask)));
        out.push(String::from("\nWhat was being done (oldest first):\n"));
        let steps = facts.trail.steps();
        if steps.is_empty() {
            out.push(String::from("  (nothing had been started)\n"));
        }
        for step in steps {
            out.push(format!("  - {}\n", step.0));
        }
        match &facts.cause {
            CrashCause::Panic { backtrace, .. } => out.push(format!("\nBacktrace:\n{}\n", mask.mask(backtrace))),
            CrashCause::StoppedWithoutAWord { last } => {
                out.push(String::from("\nIts journal, the last line last:\n"));
                for event in last {
                    out.push(format!("  {}\n", mask.mask(&event.line())));
                }
            }
            CrashCause::FailedStart { .. } | CrashCause::DeviceLost { .. } => {}
        }
        ReportText(out.concat())
    }

    /// Write a report into the crash folder of `home`.
    ///
    /// The name cannot collide: `crash_<seconds>_<process>_<n>.txt`, reserved by creating the file only if it does not
    /// exist. Asking the disk "does it exist" and then writing was a race: two threads panicking in one second wrote
    /// one name, and one report silently replaced the other.
    ///
    /// # Errors
    /// A refusal when the folder or the file cannot be made or written.
    pub fn write(home: &Home, facts: &ReportFacts) -> Result<CrashReport, Refusal> {
        CrashReport::write_in(&home.folder(Folder::Crashes), facts)
    }

    /// Write a report into a crash folder; the panic hook holds the folder and not the home.
    pub(crate) fn write_in(folder: &Path, facts: &ReportFacts) -> Result<CrashReport, Refusal> {
        std::fs::create_dir_all(folder).map_err(|_| report_refusal(folder))?;
        let text = CrashReport::compose(facts);
        let process = std::process::id();
        for n in 0..MAX_NAMES {
            let file = folder.join(format!("{REPORT_PREFIX}{}_{process}_{n:04}{REPORT_ENDING}", facts.at.0));
            match OpenOptions::new().write(true).create_new(true).open(&file) {
                Ok(mut handle) => {
                    handle.write_all(text.0.as_bytes()).map_err(|_| report_refusal(&file))?;
                    return Ok(CrashReport { file });
                }
                Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => {}
                Err(_) => return Err(report_refusal(&file)),
            }
        }
        Err(report_refusal(folder))
    }

    /// The reports not shown yet, newest first.
    #[must_use]
    pub fn unseen(home: &Home) -> Vec<CrashReport> {
        // `.seen.txt` ends in `.txt` too: checking only the tail offered a shown report at every start
        CrashReport::listed(home, Shown::Unseen)
    }

    /// The newest report, shown or not: the one a report of a problem attaches - the person reporting the trouble is
    /// usually reporting that crash, and the window that told them of it has marked it seen already.
    #[must_use]
    pub fn newest(home: &Home) -> Option<CrashReport> {
        CrashReport::listed(home, Shown::Either).into_iter().next()
    }

    /// The reports of the folder of crashes, newest first: those not shown yet, or every one.
    fn listed(home: &Home, shown: Shown) -> Vec<CrashReport> {
        let Ok(entries) = std::fs::read_dir(home.folder(Folder::Crashes)) else { return Vec::new() };
        let mut found: Vec<PathBuf> = entries
            .filter_map(Result::ok)
            .map(|entry| entry.path())
            .filter(|path| {
                path.file_name().map(|name| name.to_string_lossy()).is_some_and(|name| {
                    name.starts_with(REPORT_PREFIX)
                        && name.ends_with(REPORT_ENDING)
                        && (shown == Shown::Either || !name.ends_with(SEEN_ENDING))
                })
            })
            .collect();
        // the name holds the second the report was written: the order of the names is the order of the crashes
        found.sort();
        found.reverse();
        found.into_iter().map(|file| CrashReport { file }).collect()
    }

    /// Mark the report shown: renamed, not deleted, so the person can still attach it.
    ///
    /// # Errors
    /// A refusal when the file cannot be renamed.
    pub fn mark_seen(&self) -> Result<CrashReport, Refusal> {
        let seen = self.file.with_extension("seen.txt");
        std::fs::rename(&self.file, &seen).map_err(|_| report_refusal(&self.file))?;
        Ok(CrashReport { file: seen })
    }
}
