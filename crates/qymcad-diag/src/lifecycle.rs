//! The start and the end of the process: the one owner of the journal, the panic hook and the signals.
//!
//! `main` calls [`Lifecycle::start`] first and [`Lifecycle::end`] on every way out. Between them the program tells the
//! lifecycle what it does ([`Lifecycle::note`]) and the lifecycle keeps the journal, the trail and the diagnostic
//! block. The only process-wide thing it installs is the panic hook, once for the process; it reaches the lifecycles
//! through a list of them, which keeps the state of each - and the lock of its journal - to the end of the process, as
//! a run is alive by its lock until its process exits. Everything else is owned by the value `main` holds.
//!
//! A panic is reported by the lifecycle started on the thread that panicked; one on a thread no lifecycle started on (a
//! worker) by every lifecycle that has not written its end. A program is one lifecycle, so its report is its own either
//! way; the checks run a program per check side by side in one process, and a check that fails panics on its own
//! thread. Reported behaviour: the hook was chained once per start, so a failed check left a report in the home of
//! every program started beside it, and their windows opened the window of a crash over the view.
//!
//! Reported behaviour: a system shutdown (SIGTERM) was reported as a crash at the next start, because `ended` was
//! written only after the window loop returned and nothing heard the signal. The signal is now heard on a service
//! thread of its own ([`qymcad_threads::service`]), which writes [`EndedBy::Signal`] at once and asks the window to
//! close; a second signal ends the process there and then. The lifecycle closes the signal source and joins that thread
//! when it ends.

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, Once, TryLockError};
use std::thread::ThreadId;

use qymcad_home::{Folder, Home, Refusal, RunId, UnixSecs};
use qymcad_kernel_port::KernelRefusal;
use qymcad_phrase::{LanguageCode, Phrase, key};
use qymcad_settings::GraphicsStep;

use crate::block::{DiagnosticBlock, OsLine, WindowSize};
use crate::graphics::StepWhy;
use crate::journal::{EndedBy, Journal, JournalEvent, OverRun};
use crate::report::{CrashCause, CrashReport, DocumentPaths, HomeMask, ReportFacts, Trail};
use crate::stamp::BuildStamp;

/// The exit code of a process ended by a second signal: 128 + 15, as a shell reports a process ended by SIGTERM. Only
/// the systems whose signals are heard end so.
#[cfg(unix)]
const SECOND_SIGNAL_EXIT: i32 = 143;

/// Whether the journal of the run is still written into.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Writes {
    /// Every event is written.
    Going,
    /// A line could not be written; no more are tried.
    Stopped,
}

/// What the lifecycle keeps between start and end.
struct DiagState {
    crashes: PathBuf,
    journal: Option<Journal>,
    /// Whether the journal is still written into.
    writes: Writes,
    trail: Trail,
    documents: DocumentPaths,
    block: DiagnosticBlock,
    mask: HomeMask,
    ended: Option<EndedBy>,
}

impl DiagState {
    /// Take an event into the trail, the paths and the block, and write it into the journal. A journal that cannot be
    /// written is no longer written rather than retried on every event: the run goes on without it. The journal is
    /// kept open all the same, as it holds the run's lock: a run whose disk is full still goes, and its autosave is
    /// still its own.
    fn note(&mut self, event: &JournalEvent) {
        match event {
            JournalEvent::Operation { name } => self.trail.push(name.clone()),
            JournalEvent::Document { path, autosave } => {
                self.documents = DocumentPaths { document: path.clone(), autosave: autosave.clone() };
            }
            JournalEvent::AdapterOffered { offer } => self.block.offers.push(offer.clone()),
            JournalEvent::Graphics { plan } => self.block.graphics = Some(plan.clone()),
            JournalEvent::Started { .. }
            | JournalEvent::StepTaken { .. }
            | JournalEvent::NoAdapter
            | JournalEvent::GraphicsAsked { .. }
            | JournalEvent::WindowRefused { .. }
            | JournalEvent::FirstFrame
            | JournalEvent::DrewAWhile { .. }
            | JournalEvent::DeviceLost { .. }
            | JournalEvent::SurfaceFailed { .. }
            | JournalEvent::Panicked { .. }
            | JournalEvent::FailedStart { .. }
            | JournalEvent::SignalsUnheard
            | JournalEvent::Unlocked
            | JournalEvent::Ended { .. } => {}
        }
        if self.writes == Writes::Going
            && let Some(journal) = &mut self.journal
            && journal.note(event).is_err()
        {
            self.writes = Writes::Stopped;
        }
    }

    /// Write the end once; a signal and the close that follows it do not write two.
    fn end(&mut self, how: EndedBy) {
        if self.ended.is_none() {
            self.ended = Some(how);
            self.note(&JournalEvent::Ended { how });
        }
    }

    /// The facts of a report of `cause` as things stand.
    fn facts(&self, cause: CrashCause) -> ReportFacts {
        ReportFacts {
            block: self.block.clone(),
            cause,
            trail: self.trail.clone(),
            documents: self.documents.clone(),
            at: UnixSecs::now(),
            mask: self.mask.clone(),
        }
    }
}

/// Whether the system asked the process to end.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EndAsked {
    /// Nobody asked.
    No,
    /// A signal asked; the window should close now, with no question about unsaved work.
    BySignal,
}

/// What the run before left: the run that started last among the runs that are over.
#[derive(Clone, Debug)]
pub struct PreviousRun {
    /// Its journal, oldest first; empty for a first start.
    pub events: Vec<JournalEvent>,
    /// The report written for it when it stopped without a word.
    pub report: Option<CrashReport>,
}

/// A started process.
pub struct Started {
    /// This run: names its journal and its autosave folder, and is what the session starts with.
    pub run: RunId,
    /// The lifecycle, held by `main` until the end.
    pub lifecycle: Lifecycle,
    /// What the run before left.
    pub previous: PreviousRun,
    /// What could not be done at start (a journal or a report not written), for the person to be told.
    pub refused: Vec<Refusal>,
}

/// The owner of the start and the end of the process.
pub struct Lifecycle {
    shared: Arc<Mutex<DiagState>>,
    end_asked: Arc<AtomicBool>,
    /// What hears the signals; none when they could not be heard. Dropped with the lifecycle, which ends its thread.
    hearing: Option<Hearing>,
}

/// A WRITER OF THE JOURNAL OF A RUN, handed to whatever writes it from beside the lifecycle ([`Lifecycle::sink`]).
#[derive(Clone)]
pub struct JournalSink {
    shared: Arc<Mutex<DiagState>>,
}

impl std::fmt::Debug for JournalSink {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str("JournalSink")
    }
}

impl JournalSink {
    /// Write `event` into the journal of the run.
    pub fn note(&self, event: &JournalEvent) {
        lock(&self.shared).note(event);
    }
}

/// The source of the signals and the service thread reading it. Dropped, it closes the source, which ends the reading
/// loop at once, and joins the thread.
#[cfg(unix)]
struct Hearing {
    source: signal_hook::iterator::Handle,
    listener: Option<qymcad_threads::ServiceHandle>,
}

/// How long the end of the lifecycle waits for the signal thread: closing its source wakes it at once; the wait is
/// bounded so a thread held up in the journal's lock by a stuck disk cannot hang the end of the process.
#[cfg(unix)]
const LISTENER_WAIT: std::time::Duration = std::time::Duration::from_secs(2);

#[cfg(unix)]
impl Drop for Hearing {
    fn drop(&mut self) {
        self.source.close();
        if let Some(listener) = self.listener.take() {
            // The thread's end is all that is asked; one that did not end in time is left to the end of the process.
            let _end = listener.stop_and_join(LISTENER_WAIT);
        }
    }
}

/// The flags the signals set: nothing runs to read them, so nothing is ended.
#[cfg(not(unix))]
struct Hearing;

/// The state behind a lock that a panic may have poisoned: the state is plain data, still whole.
fn lock<T>(shared: &Mutex<T>) -> MutexGuard<'_, T> {
    shared.lock().unwrap_or_else(std::sync::PoisonError::into_inner)
}

/// The refusal of a journal file that could not be set aside or cleared.
fn journal_kept(path: &Path) -> Refusal {
    Refusal::failed_at(Phrase::new(key!("diag-journal-not-written")), path)
}

/// Whether a journal needs a report of a silent death: it is not empty, and it holds no end (closed or signalled), no
/// panic (its hook wrote the report) and no failed start (reported at once).
fn needs_report(events: &[JournalEvent]) -> bool {
    !events.is_empty()
        && !events.iter().any(|event| {
            matches!(
                event,
                JournalEvent::Ended { .. } | JournalEvent::Panicked { .. } | JournalEvent::FailedStart { .. }
            )
        })
}

/// The report of a run that stopped without a word, with its own trail and document paths.
fn report_silent_death(
    crashes: &Path,
    block: &DiagnosticBlock,
    events: &[JournalEvent],
) -> Result<CrashReport, Refusal> {
    let mut trail = Trail::default();
    let mut documents = DocumentPaths::default();
    for event in events {
        match event {
            JournalEvent::Operation { name } => trail.push(name.clone()),
            JournalEvent::Document { path, autosave } => {
                documents = DocumentPaths { document: path.clone(), autosave: autosave.clone() };
            }
            JournalEvent::Started { .. }
            | JournalEvent::AdapterOffered { .. }
            | JournalEvent::Graphics { .. }
            | JournalEvent::StepTaken { .. }
            | JournalEvent::NoAdapter
            | JournalEvent::GraphicsAsked { .. }
            | JournalEvent::WindowRefused { .. }
            | JournalEvent::FirstFrame
            | JournalEvent::DrewAWhile { .. }
            | JournalEvent::DeviceLost { .. }
            | JournalEvent::SurfaceFailed { .. }
            | JournalEvent::Panicked { .. }
            | JournalEvent::FailedStart { .. }
            | JournalEvent::SignalsUnheard
            | JournalEvent::Unlocked
            | JournalEvent::Ended { .. } => {}
        }
    }
    let facts = ReportFacts {
        block: block.clone(),
        cause: CrashCause::StoppedWithoutAWord { last: events.to_vec() },
        trail,
        documents,
        at: UnixSecs::now(),
        mask: HomeMask::of_this_user(),
    };
    CrashReport::write_in(crashes, &facts)
}

/// Reports the journal of a run that is over when it stopped without a word, and removes it; a journal whose report
/// could not be written is set aside for the next start. The report written, if any.
fn take_over_run(
    crashes: &Path,
    block: &DiagnosticBlock,
    run: &OverRun,
    refused: &mut Vec<Refusal>,
) -> Option<CrashReport> {
    // The lock of a run that is over is nobody's: removed first, so a journal set aside below leaves no lock behind.
    if run.lock.is_file() && std::fs::remove_file(&run.lock).is_err() {
        refused.push(journal_kept(&run.lock));
    }
    let mut report = None;
    if needs_report(&run.events) {
        match report_silent_death(crashes, block, &run.events) {
            Ok(written) => report = Some(written),
            Err(refusal) => {
                refused.push(refusal);
                let set_aside = Journal::set_aside_name(&run.path);
                if std::fs::rename(&run.path, &set_aside).is_err() {
                    refused.push(journal_kept(&set_aside));
                }
                return None;
            }
        }
    }
    if std::fs::remove_file(&run.path).is_err() {
        refused.push(journal_kept(&run.path));
    }
    report
}

/// What a panic said: a `&str` for a literal message, a `String` for a formatted one, nothing else has text.
fn panic_text(payload: &(dyn std::any::Any + Send)) -> String {
    payload
        .downcast_ref::<&str>()
        .map(|text| (*text).to_owned())
        .or_else(|| payload.downcast_ref::<String>().cloned())
        .unwrap_or_else(|| "(the panic carried no message)".to_owned())
}

impl Lifecycle {
    /// Start the process: report every run that is over and stopped without a word, begin this run's journal, install
    /// the panic hook and hear the signals that end the process.
    ///
    /// The journals of runs still going are not touched: they are those runs' own. The journal of a run that is over
    /// is removed once read, and kept until its report is written: when the report cannot be written (a full disk), the
    /// journal is set aside and the next start tries again, instead of being removed with the story lost.
    #[must_use]
    pub fn start(home: &Home, build: BuildStamp) -> Started {
        let crashes = home.folder(Folder::Crashes);
        let block = DiagnosticBlock::new(build.clone(), OsLine::of_this_machine());
        let mut refused = Vec::new();
        for set_aside in Journal::set_aside(home) {
            let older = Journal::read(&set_aside);
            if older.is_empty() {
                continue;
            }
            match report_silent_death(&crashes, &block, &older) {
                Ok(_) => {
                    if std::fs::remove_file(&set_aside).is_err() {
                        refused.push(journal_kept(&set_aside));
                    }
                }
                Err(refusal) => refused.push(refusal),
            }
        }
        let over = Journal::over(home);
        let last = over.len().checked_sub(1);
        let mut previous = PreviousRun { events: Vec::new(), report: None };
        for (index, run) in over.into_iter().enumerate() {
            let report = take_over_run(&crashes, &block, &run, &mut refused);
            if Some(index) == last {
                previous = PreviousRun { events: run.events, report };
            }
        }
        let run = RunId::of_this_process(UnixSecs::now());
        let journal = match Journal::begin(home, &run, build) {
            Ok(journal) => Some(journal),
            Err(refusal) => {
                refused.push(refusal);
                None
            }
        };
        let state = DiagState {
            crashes,
            journal,
            writes: Writes::Going,
            trail: Trail::default(),
            documents: DocumentPaths::default(),
            block,
            mask: HomeMask::of_this_user(),
            ended: None,
        };
        let mut lifecycle = Lifecycle {
            shared: Arc::new(Mutex::new(state)),
            end_asked: Arc::new(AtomicBool::new(false)),
            hearing: None,
        };
        lifecycle.install_panic_hook();
        lifecycle.hearing = lifecycle.hear_signals();
        if lifecycle.hearing.is_none() {
            lifecycle.note(&JournalEvent::SignalsUnheard);
        }
        Started { run, lifecycle, previous, refused }
    }

    /// Tell the lifecycle what the run does.
    pub fn note(&self, event: &JournalEvent) {
        self.sink().note(event);
    }

    /// A writer of the journal of this run that another thread may hold: the selector of the window's adapter, which
    /// the window's toolkit runs, writes what it chose before the window opens on it.
    #[must_use]
    pub fn sink(&self) -> JournalSink {
        JournalSink { shared: Arc::clone(&self.shared) }
    }

    /// Take the step of this run, as the ladder decided it, into the journal.
    #[must_use]
    pub fn take_step(&self, previous: &[JournalEvent]) -> GraphicsStep {
        let step = crate::graphics::GraphicsLadder::after(previous);
        let why = crate::graphics::GraphicsLadder::why(previous);
        let avoid = crate::graphics::GraphicsLadder::avoided(previous);
        self.note(&JournalEvent::StepTaken { step, why, avoid });
        step
    }

    /// Draw as usual from the next start: the journal is given the first step again, which the next start reads back.
    pub fn back_to_normal(&self) {
        self.note(&JournalEvent::StepTaken { step: GraphicsStep::AsChosen, why: StepWhy::BackToNormal, avoid: None });
    }

    /// The canvas of the current frame.
    pub fn window(&self, size: WindowSize) {
        lock(&self.shared).block.window = Some(size);
    }

    /// The interface language.
    pub fn language(&self, code: LanguageCode) {
        lock(&self.shared).block.language = Some(code);
    }

    /// A refusal of the kernel, kept for the block (the last twenty); never printed.
    pub fn kernel_refused(&self, refusal: KernelRefusal) {
        lock(&self.shared).block.note_refusal(refusal);
    }

    /// The diagnostic block as things stand: for the About window and the problem report.
    #[must_use]
    pub fn block(&self) -> DiagnosticBlock {
        lock(&self.shared).block.clone()
    }

    /// Write a report of `cause` now: a start that failed, a device lost. The cause is noted in the journal too.
    ///
    /// # Errors
    /// A refusal when the report cannot be written.
    pub fn report(&self, cause: CrashCause) -> Result<CrashReport, Refusal> {
        let mut state = lock(&self.shared);
        match &cause {
            CrashCause::FailedStart { reason } => state.note(&JournalEvent::FailedStart { reason: reason.clone() }),
            CrashCause::DeviceLost { reason } => state.note(&JournalEvent::DeviceLost { reason: reason.clone() }),
            CrashCause::Panic { .. } | CrashCause::StoppedWithoutAWord { .. } => {}
        }
        let facts = state.facts(cause);
        CrashReport::write_in(&state.crashes, &facts)
    }

    /// Whether a signal asked the process to end. Read once a frame by the window loop.
    #[must_use]
    pub fn end_asked(&self) -> EndAsked {
        if self.end_asked.load(Ordering::SeqCst) { EndAsked::BySignal } else { EndAsked::No }
    }

    /// End the process: the journal says how, and the next start writes no report for it.
    pub fn end(self, how: EndedBy) {
        lock(&self.shared).end(how);
    }

    /// Put this lifecycle on the list the panic hook reports to, the hook chained before the one installed at the
    /// first start of the process. Every lock the hook takes is taken with `try_lock`: the thread that panicked may
    /// hold it, and waiting would hang the process instead of letting it end. It never panics itself; a panic inside a
    /// panic hook aborts and loses even the default message.
    fn install_panic_hook(&self) {
        lock(&STARTED).push(Watched { thread: std::thread::current().id(), shared: Arc::clone(&self.shared) });
        HOOKED.call_once(|| {
            let earlier = std::panic::take_hook();
            std::panic::set_hook(Box::new(move |info| {
                report_panic(info);
                earlier(info);
            }));
        });
    }

    /// Hear SIGTERM, SIGINT and SIGHUP on a service thread of its own: the first writes the end and asks the window to
    /// close, a second ends the process. None when the source or the thread could not be made.
    #[cfg(unix)]
    fn hear_signals(&self) -> Option<Hearing> {
        use signal_hook::consts::{SIGHUP, SIGINT, SIGTERM};
        let mut signals = signal_hook::iterator::Signals::new([SIGTERM, SIGINT, SIGHUP]).ok()?;
        let source = signals.handle();
        let shared = Arc::clone(&self.shared);
        let end_asked = Arc::clone(&self.end_asked);
        // The loop ends when the source is closed, which the end of the lifecycle does before it joins the thread.
        let listener = qymcad_threads::service(qymcad_threads::ServiceName::new("signals"), move |_stop| {
            for _signal in signals.forever() {
                if end_asked.swap(true, Ordering::SeqCst) {
                    std::process::exit(SECOND_SIGNAL_EXIT);
                }
                lock(&shared).end(EndedBy::Signal);
            }
        });
        if let Ok(listener) = listener {
            Some(Hearing { source, listener: Some(listener) })
        } else {
            source.close();
            None
        }
    }

    /// Hear Ctrl+C and termination: the flag asks the window to close, and the window loop ends the lifecycle with
    /// [`EndedBy::Signal`]. The close of the console window is not heard here.
    #[cfg(windows)]
    fn hear_signals(&self) -> Option<Hearing> {
        use signal_hook::consts::{SIGINT, SIGTERM};
        signal_hook::flag::register(SIGINT, Arc::clone(&self.end_asked)).ok()?;
        signal_hook::flag::register(SIGTERM, Arc::clone(&self.end_asked)).ok()?;
        Some(Hearing)
    }

    /// No signal source is known on this system.
    #[cfg(not(any(unix, windows)))]
    fn hear_signals(&self) -> Option<Hearing> {
        None
    }
}

/// A lifecycle as the panic hook reaches it: the thread it was started on and its state.
struct Watched {
    thread: ThreadId,
    shared: Arc<Mutex<DiagState>>,
}

/// The panic hook installed, once for the process.
static HOOKED: Once = Once::new();

/// Every lifecycle started in this process, which the panic hook reports to.
static STARTED: Mutex<Vec<Watched>> = Mutex::new(Vec::new());

/// The lock of `mutex` for the panic hook, taken when it is poisoned too; `None` while another thread holds it.
fn try_take<T>(mutex: &Mutex<T>) -> Option<MutexGuard<'_, T>> {
    match mutex.try_lock() {
        Ok(guard) => Some(guard),
        Err(TryLockError::Poisoned(poisoned)) => Some(poisoned.into_inner()),
        Err(TryLockError::WouldBlock) => None,
    }
}

/// A report and a journal line of the panic `info` for the lifecycle started on the thread that panicked, else for
/// every lifecycle that has not written its end.
fn report_panic(info: &std::panic::PanicHookInfo<'_>) {
    let Some(started) = try_take(&STARTED) else { return };
    let here = std::thread::current().id();
    let own: Vec<Arc<Mutex<DiagState>>> =
        started.iter().filter(|watched| watched.thread == here).map(|watched| Arc::clone(&watched.shared)).collect();
    let told = if own.is_empty() { started.iter().map(|watched| Arc::clone(&watched.shared)).collect() } else { own };
    drop(started);
    let place = info.location().map(|at| format!("{}:{}:{}", at.file(), at.line(), at.column()));
    let message = panic_text(info.payload());
    let mut backtrace = None;
    for state in &told {
        let Some(mut state) = try_take(state) else { continue };
        if state.ended.is_some() {
            continue;
        }
        let backtrace = backtrace.get_or_insert_with(|| std::backtrace::Backtrace::force_capture().to_string());
        let cause = CrashCause::Panic { message: message.clone(), place: place.clone(), backtrace: backtrace.clone() };
        let facts = state.facts(cause);
        let report = CrashReport::write_in(&state.crashes, &facts).ok().map(|written| written.file);
        state.note(&JournalEvent::Panicked { report });
    }
}
