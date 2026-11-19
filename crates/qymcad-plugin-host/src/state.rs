//! What one plugin's store holds: its caps, its handles, the call running, what its start registered, what it said,
//! the pace of its journal, the step of the document it holds open and what the call running waited on the network.
//! The one job owned here: the host side of a plugin's calls reads and writes only this, so every interface the
//! plugin was granted sees the same plugin.

use std::collections::BTreeSet;
use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, Instant};

use qymcad_notice::Notice;
use qymcad_phrase::PluginId;
use qymcad_tool::{CardSpec, CommandRow, Owned, PanelSpec, ToolSpec};
use wasmtime::component::ResourceTable;
use wasmtime::{StoreLimits, UpdateDeadline};
use wasmtime_wasi::{WasiCtx, WasiCtxView, WasiView};

use crate::bindings::wit_uit;
use crate::ops::OpenStep;
use crate::stdio::wasi_of;
use crate::wire::{BenchDecl, Scope};
use crate::{CallDeadlines, CallKind, Capability, Doors, Granted, NET_WAIT_SECONDS, PluginManifest, TICK};

/// What a plugin brought and was granted: fixed for as long as it is loaded.
pub(crate) struct Shelf {
    /// Its manifest.
    pub(crate) manifest: PluginManifest,
    /// What the person granted this build of it.
    pub(crate) granted: Granted,
    /// The capabilities it asked for and was granted: the interfaces in its linker, the one set a check of what the
    /// plugin may do reads.
    pub(crate) linked: BTreeSet<Capability>,
    /// The names of the icons of its archive that passed the check.
    pub(crate) icons: BTreeSet<String>,
    /// The codes of the help articles of its archive, in English.
    pub(crate) articles: BTreeSet<String>,
}

/// What the plugin's start registered, checked one by one as it came.
#[derive(Default)]
pub(crate) struct Registration {
    /// Its workbenches.
    pub(crate) benches: Vec<BenchDecl>,
    /// Its commands.
    pub(crate) commands: Vec<CommandRow>,
    /// Its tools, with the reference its hooks are called by.
    pub(crate) tools: Vec<RegisteredTool>,
    /// Its panels.
    pub(crate) panels: Vec<Owned<PanelSpec>>,
    /// Its cards.
    pub(crate) cards: Vec<Owned<CardSpec>>,
    /// What was refused, in words, for the plugin's row of the settings.
    pub(crate) refused: Vec<Notice>,
}

/// A tool a plugin registered.
#[derive(Clone)]
pub(crate) struct RegisteredTool {
    /// The tool, as data.
    pub(crate) spec: ToolSpec,
    /// The reference its hooks are called by.
    pub(crate) wit: wit_uit::ToolRef,
}

/// Whether what a start registers is kept: the first start's is; a start of an instance made afresh after a fault
/// registers again what the registry already holds, and that is dropped.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Records {
    /// Kept.
    Kept,
    /// Dropped.
    Dropped,
}

/// The call running in the store.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Calling {
    /// None: the host itself (an instance being made).
    Idle,
    /// `lifecycle.start`: the one place registrations are taken.
    Start(Records),
    /// Any other hook, of this kind.
    Running(CallKind),
}

/// Whether the plugin is woken when the head moves.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Following {
    /// It is.
    On,
    /// It is not.
    Off,
}

/// The pace of a plugin's journal: at most [`LINES_PER_SECOND`] lines a second, whichever way the plugin writes them (its
/// `log` calls, its standard output and its standard error share one count, so a plugin writing through all three is
/// held to the same pace as one writing through one). A clone counts with the one it was cloned from.
#[derive(Clone)]
pub(crate) struct JournalPace {
    counted: Arc<Mutex<Counted>>,
}

/// What a pace counted.
struct Counted {
    /// When the second being counted began.
    since: Instant,
    /// The lines written in it.
    written: u32,
    /// The lines dropped since the last line written.
    dropped: u64,
}

impl JournalPace {
    /// A pace with nothing written yet.
    pub(crate) fn new() -> JournalPace {
        JournalPace { counted: Arc::new(Mutex::new(Counted { since: Instant::now(), written: 0, dropped: 0 })) }
    }

    /// Whether one more line goes into the journal now: the lines dropped since the last one written when it does
    /// (each line says how many went before it), `None` when the second being counted is full and the line is dropped
    /// and counted.
    pub(crate) fn admit(&self) -> Option<u64> {
        let mut counted = self.counted.lock().unwrap_or_else(PoisonError::into_inner);
        let now = Instant::now();
        if now.duration_since(counted.since) >= Duration::from_secs(1) {
            counted.since = now;
            counted.written = 0;
        }
        if counted.written >= LINES_PER_SECOND {
            counted.dropped = counted.dropped.saturating_add(1);
            return None;
        }
        counted.written = counted.written.saturating_add(1);
        Some(std::mem::take(&mut counted.dropped))
    }
}

/// The most lines a plugin writes to the journal in a second; past it lines are counted and dropped, so a plugin
/// in a loop cannot fill the journal of a problem report (100: a busy plugin's worst second of tracing measured
/// below 40).
pub(crate) const LINES_PER_SECOND: u32 = 100;

/// The time a call waited on the network: the package does not charge it to the call's deadline. When the deadline
/// passes, the store's epoch callback gives the waits not yet given back to the deadline, so a call stopped is one
/// that ran its own code past its deadline, and never one that only waited for an answer.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Waits {
    /// Waited and not yet given back to the deadline.
    unpaid: Duration,
    /// Given back in this call so far.
    forgiven: Duration,
}

impl Waits {
    /// Nothing waited: what every call starts with.
    pub(crate) const NONE: Waits = Waits { unpaid: Duration::ZERO, forgiven: Duration::ZERO };

    /// The call waited `wait` on the network.
    pub(crate) fn waited(&mut self, wait: Duration) {
        self.unpaid = self.unpaid.saturating_add(wait);
    }

    /// What the deadline does when it passes: it is moved on by the waits not yet given back, in ticks rounded up,
    /// and the call is stopped when there are none. A call is given back at most one wait of the network
    /// ([`NET_WAIT_SECONDS`]) in all, so a plugin fetching in a loop is still stopped.
    pub(crate) fn forgive(&mut self) -> UpdateDeadline {
        let room = Duration::from_secs(u64::from(NET_WAIT_SECONDS)).saturating_sub(self.forgiven);
        let given = self.unpaid.min(room);
        self.unpaid = Duration::ZERO;
        self.forgiven = self.forgiven.saturating_add(given);
        let ticks = u64::try_from(given.as_millis().div_ceil(TICK.as_millis().max(1))).unwrap_or(u64::MAX);
        if ticks == 0 { UpdateDeadline::Interrupt } else { UpdateDeadline::Continue(ticks) }
    }
}

/// The data of one plugin's store.
pub(crate) struct PluginState {
    /// What it brought and was granted.
    pub(crate) shelf: Arc<Shelf>,
    /// The doors its calls end at.
    pub(crate) doors: Doors,
    /// Its caps.
    pub(crate) limits: StoreLimits,
    /// The handles it holds: views and steps.
    pub(crate) table: ResourceTable,
    /// The call running.
    pub(crate) calling: Calling,
    /// What its start registered.
    pub(crate) found: Registration,
    /// What it said through `ui.say`, for the board.
    pub(crate) said: Vec<Notice>,
    /// The pace of its journal.
    pub(crate) journal: JournalPace,
    /// The step of the document it holds open.
    pub(crate) step: Option<OpenStep>,
    /// Whether it is woken when the head moves.
    pub(crate) following: Following,
    /// How long its calls and its steps may run.
    pub(crate) deadlines: CallDeadlines,
    /// How many steps it opened.
    steps: u64,
    /// What the call running waited on the network.
    pub(crate) waits: Waits,
    /// When the call running ends: its deadline, moved on by the waits given back to it. A sleep of the plugin ends
    /// there at the latest ([`crate::clock`]).
    pub(crate) call_ends: Instant,
    /// Where the plugin's monotonic clock counts from.
    pub(crate) clock_from: Instant,
    /// Its WASI context: nothing of the machine but the clocks, the random numbers and its own lines of the journal
    /// ([`crate::stdio`]).
    wasi: WasiCtx,
}

impl WasiView for PluginState {
    fn ctx(&mut self) -> WasiCtxView<'_> {
        WasiCtxView { ctx: &mut self.wasi, table: &mut self.table }
    }
}

impl PluginState {
    /// The state of a store made for `shelf`, under `limits`.
    pub(crate) fn new(shelf: Arc<Shelf>, doors: Doors, limits: &crate::PluginLimits) -> PluginState {
        let pace = JournalPace::new();
        let journal = shelf.linked.contains(&Capability::Log).then_some(&doors.journal);
        let wasi = wasi_of(&shelf.manifest.id, journal, &pace);
        PluginState {
            shelf,
            doors,
            limits: limits.store_limits(),
            table: ResourceTable::new(),
            calling: Calling::Idle,
            found: Registration::default(),
            said: Vec::new(),
            journal: pace,
            step: None,
            following: Following::Off,
            deadlines: limits.deadlines,
            steps: 0,
            waits: Waits::NONE,
            call_ends: Instant::now(),
            clock_from: Instant::now(),
            wasi,
        }
    }

    /// A call of `kind` begins now: nothing waited yet, and its end its deadline from now.
    pub(crate) fn begin_call(&mut self, kind: CallKind) {
        self.waits = Waits::NONE;
        self.call_ends = Instant::now() + self.deadlines.of(kind);
    }

    /// What the deadline of the call running does when its epoch passes ([`Waits::forgive`]); moved on, the end of the
    /// call moves with it.
    pub(crate) fn deadline_passed(&mut self) -> UpdateDeadline {
        let update = self.waits.forgive();
        if let UpdateDeadline::Continue(ticks) = update {
            self.call_ends = Instant::now() + TICK.saturating_mul(qymcad_value::count32(ticks));
        }
        update
    }

    /// The number of the next step the plugin opens.
    pub(crate) fn next_step(&mut self) -> u64 {
        self.steps = self.steps.saturating_add(1);
        self.steps
    }

    /// The plugin.
    pub(crate) fn plugin(&self) -> &PluginId {
        &self.shelf.manifest.id
    }

    /// What its values are read against.
    pub(crate) fn scope(&self) -> Scope<'_> {
        Scope { plugin: &self.shelf.manifest.id, words: self.doors.words.as_ref() }
    }
}
