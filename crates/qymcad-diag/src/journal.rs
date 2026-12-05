//! The run journal: what the run has done so far, on disk, one typed event a line.
//!
//! Reported behaviour: no one whose graphics went wrong had a crash file to send. A panic hook sees a panic of Rust
//! and nothing else; a fault inside a graphics driver or the system ending the process takes the program away before
//! any hook runs. So the run writes down where it is as it goes - the adapters offered, the plan, the first frame,
//! every operation opened - each line handed to the system as it is written, which a dying process cannot take back.
//! A clean end writes [`JournalEvent::Ended`]; the next start finds a journal without it and turns it into a report.
//!
//! Each line is one [`JournalEvent`] in RON, and readers parse events, never text: a backend avoided by splitting a
//! free-text line on a comma stopped working silently when the line changed.
//!
//! Every run writes a journal of its own, `Folder::Crashes/journals/<run id>.ron`, its first line naming the process
//! ([`crate::ProcessMark`]), and holds the lock of the run beside it (`<run id>.lock`) while it runs. Reported
//! behaviour: with one journal file for every run, a second window started over the journal of the first while the
//! first still wrote into it, and reported the first, still running, as a run that stopped without a word. A start
//! reads only the journals of runs that are over ([`crate::RunLife::Over`]).

use std::fs::File;
use std::io::{Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};

use qymcad_home::{Folder, Home, Refusal, RunId, UnixSecs};
use qymcad_phrase::{Phrase, key};
use serde::{Deserialize, Serialize};

use qymcad_settings::{Backend, GraphicsStep};

use crate::graphics::{AdapterOffer, GraphicsPlan, PlannedAdapter, StepWhy};
use crate::runs::{ProcessMark, RunLife, RunLock};
use crate::stamp::BuildStamp;

/// The folder of the journals of the runs, in the crash folder.
const JOURNALS_FOLDER: &str = "journals";
/// The ending of a run's journal.
const JOURNAL_ENDING: &str = ".ron";
/// The ending a journal is kept under when its report could not be written; the next start tries again.
const UNREPORTED_ENDING: &str = ".unreported.ron";

/// How large the journal may grow before it is started over with its head events. A long session writes an operation
/// a line; 1 MiB holds about ten thousand of them, far more than a report shows.
pub const JOURNAL_LIMIT: u64 = 1024 * 1024;

/// How a run ended.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum EndedBy {
    /// The window was closed.
    Closed,
    /// The system asked the process to end (SIGTERM, SIGINT, SIGHUP). Reported behaviour: a shutdown that ended the
    /// program was reported as a crash at the next start.
    Signal,
    /// A panic of the program ended it; its report is written by the hook.
    Panic,
    /// The window never opened; its report is written at once.
    FailedStart,
}

/// The name of an operation as its catalogue key spells it (`op-extrude`); the journal is read back, so it holds the
/// key text rather than a borrowed key.
#[derive(Clone, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct OperationName(pub String);

/// One event of a run.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum JournalEvent {
    /// The run started.
    Started {
        /// When.
        at: UnixSecs,
        /// The build.
        build: BuildStamp,
        /// The process of the run, for a report to quote; whether the run still goes is told by its lock.
        process: ProcessMark,
    },
    /// The system offered an adapter.
    AdapterOffered {
        /// The adapter as probed.
        offer: AdapterOffer,
    },
    /// The graphics plan was taken and the window is opening with it.
    Graphics {
        /// The plan.
        plan: GraphicsPlan,
    },
    /// The step of this run, and the backend it keeps away from.
    StepTaken {
        /// The step.
        step: GraphicsStep,
        /// Why.
        why: StepWhy,
        /// The backend avoided, from the third step down.
        avoid: Option<Backend>,
    },
    /// Not one adapter would draw into the window.
    NoAdapter,
    /// What the environment asked of the graphics: the backends of `WGPU_BACKEND` and the adapter of
    /// `WGPU_ADAPTER_NAME`, as written; written only when one is set.
    GraphicsAsked {
        /// `WGPU_BACKEND`.
        backends: Option<String>,
        /// `WGPU_ADAPTER_NAME`.
        adapter: Option<String>,
    },
    /// The window did not open on an adapter, and the next one is tried in the same run.
    WindowRefused {
        /// The adapter.
        offer: AdapterOffer,
        /// What the window's toolkit said.
        reason: String,
    },
    /// The first frame was drawn: a death after it died drawing, before it died opening the window.
    FirstFrame,
    /// Ten seconds of frames were drawn: a fault after this is more likely the kernel's than the driver's.
    DrewAWhile {
        /// The frames drawn.
        frames: u32,
    },
    /// The driver took the graphics device away.
    DeviceLost {
        /// The reason the driver gave, in its own words.
        reason: String,
    },
    /// The window could not get a frame; written for the first of each kind and every hundredth.
    SurfaceFailed {
        /// The kind, as the framework names it.
        kind: String,
        /// How many times it has been seen.
        count: u64,
    },
    /// An operation was opened (opened, not committed: a crash happens in the middle of one).
    Operation {
        /// Its name.
        name: OperationName,
    },
    /// Where the open document and its autosave live.
    Document {
        /// The document, or none if never saved.
        path: Option<PathBuf>,
        /// Its autosave.
        autosave: Option<PathBuf>,
    },
    /// The program panicked; the report says where.
    Panicked {
        /// The report file, or none if it could not be written.
        report: Option<PathBuf>,
    },
    /// The window did not open.
    FailedStart {
        /// The reason the framework gave.
        reason: String,
    },
    /// The signals that end the process could not be watched: a system shutdown will read as a run that stopped.
    SignalsUnheard,
    /// The run could not hold its lock (a folder the system does not lock files in): another start takes this run as
    /// over while it goes, and may offer back its autosave.
    Unlocked,
    /// The run ended.
    Ended {
        /// How.
        how: EndedBy,
    },
}

impl JournalEvent {
    /// The step a [`JournalEvent::StepTaken`] holds.
    #[must_use]
    pub fn step(&self) -> Option<GraphicsStep> {
        if let JournalEvent::StepTaken { step, .. } = self { Some(*step) } else { None }
    }

    /// How a [`JournalEvent::Ended`] says the run ended.
    #[must_use]
    pub fn ending(&self) -> Option<EndedBy> {
        if let JournalEvent::Ended { how } = self { Some(*how) } else { None }
    }

    /// The backend a [`JournalEvent::Graphics`] drew with.
    #[must_use]
    pub fn drew_with(&self) -> Option<Backend> {
        if let JournalEvent::Graphics { plan: GraphicsPlan { adapter: PlannedAdapter::Offer(offer), .. } } = self {
            Some(offer.backend)
        } else {
            None
        }
    }

    /// Whether the event is kept when the journal is started over: everything the graphics ladder and a report of a
    /// silent death read, and not the operations and surface failures that fill a long session.
    fn is_head(&self) -> bool {
        !matches!(
            self,
            JournalEvent::Operation { .. } | JournalEvent::SurfaceFailed { .. } | JournalEvent::Document { .. }
        )
    }

    /// The event as one line of English, for a report.
    #[must_use]
    pub fn line(&self) -> String {
        match self {
            JournalEvent::Started { at, build, process } => {
                format!("started {} ({}), process {}", at.iso8601(), build.line(), process.pid)
            }
            JournalEvent::AdapterOffered { offer } => {
                format!(
                    "adapter offered: {:?} {:?} {} (self-test: {:?})",
                    offer.backend, offer.kind, offer.name, offer.draws
                )
            }
            JournalEvent::Graphics { plan } => match &plan.adapter {
                PlannedAdapter::Offer(offer) => format!(
                    "drawing with: {:?}, {} ({:?}), {} sample(s), step {:?}",
                    offer.backend,
                    offer.name,
                    offer.kind,
                    plan.samples.count(),
                    plan.step
                ),
                PlannedAdapter::NoneOffered => "no adapter was offered".to_owned(),
            },
            JournalEvent::StepTaken { step, why, avoid } => {
                format!("graphics step: {step:?} ({why:?}), avoid {avoid:?}")
            }
            JournalEvent::NoAdapter => "no adapter would draw into the window".to_owned(),
            JournalEvent::GraphicsAsked { backends, adapter } => {
                format!("asked by the environment: WGPU_BACKEND {backends:?}, WGPU_ADAPTER_NAME {adapter:?}")
            }
            JournalEvent::WindowRefused { offer, reason } => {
                format!("the window did not open on {:?} {}: {reason}", offer.backend, offer.name)
            }
            JournalEvent::FirstFrame => "the first frame is drawn".to_owned(),
            JournalEvent::DrewAWhile { frames } => format!("{frames} frames drawn"),
            JournalEvent::DeviceLost { reason } => format!("the graphics device was lost: {reason}"),
            JournalEvent::SurfaceFailed { kind, count } => {
                format!("the window could not get a frame ({kind}), {count} time(s)")
            }
            JournalEvent::Operation { name } => format!("operation: {}", name.0),
            JournalEvent::Document { path, autosave } => format!("document: {path:?}, autosave: {autosave:?}"),
            JournalEvent::Panicked { report } => format!("panicked (report {report:?})"),
            JournalEvent::FailedStart { reason } => format!("the window did not open: {reason}"),
            JournalEvent::SignalsUnheard => "the signals that end the process are not watched".to_owned(),
            JournalEvent::Unlocked => "the run could not hold its lock".to_owned(),
            JournalEvent::Ended { how } => format!("ended ({how:?})"),
        }
    }
}

/// The journal of this run, open for appending, and the lock that tells the run alive for as long as the journal is
/// held.
#[derive(Debug)]
pub struct Journal {
    path: PathBuf,
    file: File,
    written: u64,
    head: Vec<JournalEvent>,
    /// The run's lock; none where the system does not lock files.
    _lock: Option<RunLock>,
}

/// A refusal of a journal file.
fn journal_refusal(path: &Path) -> Refusal {
    Refusal::failed_at(Phrase::new(key!("diag-journal-not-written")), path)
}

/// The journal of a run that is over, as a start finds it.
#[derive(Clone, Debug)]
pub(crate) struct OverRun {
    /// The file.
    pub(crate) path: PathBuf,
    /// The run's lock file beside it, which nobody holds.
    pub(crate) lock: PathBuf,
    /// Its events, oldest first.
    pub(crate) events: Vec<JournalEvent>,
}

impl OverRun {
    /// When the run started; a journal torn before its first line sorts first.
    fn started(&self) -> Option<UnixSecs> {
        self.events.iter().find_map(|event| if let JournalEvent::Started { at, .. } = event { Some(*at) } else { None })
    }
}

/// The files in `folder` whose names end with `ending`, and with no longer ending of the journal's own.
fn files_ending(folder: &Path, ending: &str) -> Vec<PathBuf> {
    let Ok(entries) = std::fs::read_dir(folder) else { return Vec::new() };
    entries
        .filter_map(Result::ok)
        .map(|entry| entry.path())
        .filter(|path| path.is_file())
        .filter(|path| {
            path.file_name().and_then(|n| n.to_str()).is_some_and(|name| {
                name.ends_with(ending) && (ending == UNREPORTED_ENDING || !name.ends_with(UNREPORTED_ENDING))
            })
        })
        .collect()
}

impl Journal {
    /// The folder the journals of the runs of a home are kept in.
    #[must_use]
    pub fn folder_in(home: &Home) -> PathBuf {
        home.folder(Folder::Crashes).join(JOURNALS_FOLDER)
    }

    /// The journal of run `run` in a home.
    #[must_use]
    pub fn path_of(home: &Home, run: &RunId) -> PathBuf {
        Journal::file_in(&Journal::folder_in(home), run.as_str())
    }

    /// The journal of the run named `run` in the folder of journals.
    pub(crate) fn file_in(folder: &Path, run: &str) -> PathBuf {
        folder.join(format!("{run}{JOURNAL_ENDING}"))
    }

    /// The name a journal is set aside under when its report could not be written.
    pub(crate) fn set_aside_name(path: &Path) -> PathBuf {
        let stem = path.file_name().and_then(|n| n.to_str()).and_then(|n| n.strip_suffix(JOURNAL_ENDING)).unwrap_or("");
        path.with_file_name(format!("{stem}{UNREPORTED_ENDING}"))
    }

    /// The journals set aside by earlier starts whose reports could not be written.
    pub(crate) fn set_aside(home: &Home) -> Vec<PathBuf> {
        files_ending(&Journal::folder_in(home), UNREPORTED_ENDING)
    }

    /// The journals of every run of a home that is over, the oldest start first. The journals of runs still going (their
    /// lock held, whatever the journal says) are left out: they are those runs' own.
    pub(crate) fn over(home: &Home) -> Vec<OverRun> {
        let mut over: Vec<OverRun> = files_ending(&Journal::folder_in(home), JOURNAL_ENDING)
            .into_iter()
            .map(|path| OverRun { events: Journal::read(&path), lock: RunLock::beside(&path), path })
            .filter(|run| RunLock::hold_of(&run.lock).life() == RunLife::Over)
            .collect();
        over.sort_by(|a, b| a.started().cmp(&b.started()).then_with(|| a.path.cmp(&b.path)));
        over
    }

    /// The events of the run before: the journal of the run that started last among the runs that are over, oldest
    /// event first; none for a first start. Lines that do not parse are skipped: the last line of a process killed in
    /// the middle of a write is torn, and the rest of the journal still tells its story.
    #[must_use]
    pub fn previous(home: &Home) -> Vec<JournalEvent> {
        Journal::over(home).pop().map(|run| run.events).unwrap_or_default()
    }

    /// The events of a journal file, oldest first; none for a missing file.
    #[must_use]
    pub fn read(path: &Path) -> Vec<JournalEvent> {
        let Ok(text) = std::fs::read_to_string(path) else { return Vec::new() };
        text.lines().filter_map(|line| ron::from_str::<JournalEvent>(line).ok()).collect()
    }

    /// Begin the journal of run `run`, its first line the start of the run with the build and the process. The run's
    /// lock is taken first, so no start finds the journal of a run going without its lock held; the lock is held
    /// until the journal is dropped or the process ends. A lock the system does not give is noted
    /// ([`JournalEvent::Unlocked`]) and the journal is begun all the same. A journal that cannot be made takes its
    /// lock file away with it, so no lock file is left without a journal. The caller has already taken what the
    /// journals of the runs that are over said.
    ///
    /// # Errors
    /// A refusal when the folder of journals or the file cannot be made, or the first line cannot be written.
    pub fn begin(home: &Home, run: &RunId, build: BuildStamp) -> Result<Journal, Refusal> {
        let folder = Journal::folder_in(home);
        std::fs::create_dir_all(&folder).map_err(|_| journal_refusal(&folder))?;
        let lock_file = RunLock::file_in(&folder, run.as_str());
        let lock = RunLock::take(&lock_file);
        let path = Journal::path_of(home, run);
        let Ok(file) = File::create(&path) else {
            drop(lock);
            // A lock file this run made and nobody else holds; one that cannot be removed either is free, and the
            // start that finds it reads no journal beside it.
            let _gone = std::fs::remove_file(&lock_file);
            return Err(journal_refusal(&path));
        };
        let unlocked = lock.is_none();
        let mut journal = Journal { path, file, written: 0, head: Vec::new(), _lock: lock };
        journal.note(&JournalEvent::Started { at: UnixSecs::now(), build, process: ProcessMark::of_this_process() })?;
        if unlocked {
            journal.note(&JournalEvent::Unlocked)?;
        }
        Ok(journal)
    }

    /// The file this journal is written into.
    #[must_use]
    pub fn path(&self) -> &Path {
        &self.path
    }

    /// Add an event. Past [`JOURNAL_LIMIT`] the file is started over with its head events, so a long session cannot
    /// fill the disk and the ladder still reads what it needs.
    ///
    /// # Errors
    /// A refusal when the line cannot be written.
    pub fn note(&mut self, event: &JournalEvent) -> Result<(), Refusal> {
        let line = Journal::line_of(event, &self.path)?;
        let size = u64::try_from(line.len()).unwrap_or(u64::MAX);
        if self.written.saturating_add(size) > JOURNAL_LIMIT {
            self.start_over()?;
        }
        self.file.write_all(line.as_bytes()).map_err(|_| journal_refusal(&self.path))?;
        self.written = self.written.saturating_add(size);
        if event.is_head() {
            self.head.push(event.clone());
        }
        Ok(())
    }

    /// The bytes written since the file was last started.
    #[must_use]
    pub fn written(&self) -> u64 {
        self.written
    }

    /// One event as its line; an event that cannot be written is the refusal of the journal at `path`, said as every
    /// other failure of the journal is.
    fn line_of(event: &JournalEvent, path: &Path) -> Result<String, Refusal> {
        let mut line = ron::to_string(event).map_err(|_| journal_refusal(path))?;
        line.push('\n');
        Ok(line)
    }

    /// Empty the file in place and write the head events again: the same open file, so the journal never stands
    /// without its first line naming the process.
    fn start_over(&mut self) -> Result<(), Refusal> {
        self.file.set_len(0).map_err(|_| journal_refusal(&self.path))?;
        self.file.seek(SeekFrom::Start(0)).map_err(|_| journal_refusal(&self.path))?;
        self.written = 0;
        for event in &self.head {
            let line = Journal::line_of(event, &self.path)?;
            self.file.write_all(line.as_bytes()).map_err(|_| journal_refusal(&self.path))?;
            self.written = self.written.saturating_add(u64::try_from(line.len()).unwrap_or(u64::MAX));
        }
        Ok(())
    }
}

/// The frames drawn by this run, for the two events the ladder reads.
#[derive(Clone, Copy, Debug, Default)]
pub struct FrameMeter {
    frames: u32,
}

/// The frames of ten seconds at 60 frames a second: drawing that held this long is more likely to have been killed by
/// something else.
pub const DREW_A_WHILE_FRAMES: u32 = 600;

impl FrameMeter {
    /// Count a frame; the event to journal when this frame is the first or the six hundredth.
    pub fn tick(&mut self) -> Option<JournalEvent> {
        self.frames = self.frames.saturating_add(1);
        match self.frames {
            1 => Some(JournalEvent::FirstFrame),
            DREW_A_WHILE_FRAMES => Some(JournalEvent::DrewAWhile { frames: DREW_A_WHILE_FRAMES }),
            _ => None,
        }
    }
}

/// The failed frames seen per kind, so the journal holds the first of each and then every hundredth: a surface timing
/// out on every frame would otherwise fill the disk.
#[derive(Clone, Debug, Default)]
pub struct SurfaceTally {
    kinds: Vec<SurfaceCount>,
}

/// One kind of failed frame and how often it was seen.
#[derive(Clone, Debug)]
struct SurfaceCount {
    kind: String,
    seen: u64,
}

/// Every how many failures of one kind a line is written after the first.
const SURFACE_EVERY: u64 = 100;

impl SurfaceTally {
    /// Count a failed frame of `kind`; the event to journal when this is the first of its kind or a hundredth.
    pub fn seen(&mut self, kind: &str) -> Option<JournalEvent> {
        let seen = if let Some(count) = self.kinds.iter_mut().find(|count| count.kind == kind) {
            count.seen += 1;
            count.seen
        } else {
            self.kinds.push(SurfaceCount { kind: kind.to_owned(), seen: 1 });
            1
        };
        (seen == 1 || seen % SURFACE_EVERY == 0)
            .then(|| JournalEvent::SurfaceFailed { kind: kind.to_owned(), count: seen })
    }
}
