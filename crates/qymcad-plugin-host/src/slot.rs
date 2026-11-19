//! One loaded plugin, as the frame reaches it: its worker, its health, what it said, its late answers. The one job
//! owned here: every call of a plugin is queued to the plugin's own worker ([`crate::worker`]) and the frame waits for
//! it at most the frame's budget ([`crate::CallDeadlines::frame`]); an answer later than that is "still thinking" now
//! and arrives as an event matched by its ticket ([`crate::answer`]).
//!
//! Why a callback into the same plugin cannot deadlock, by structure:
//! - the plugin's store is owned by its worker thread, not guarded by a lock, so a call into the plugin holds no lock
//!   a door could need; every lock of the slot, the answers and the lanes is taken for a field read or write only;
//! - a call asked from the plugin's own worker (a door the program implements, called by the plugin, calling back
//!   into it) is queued behind the call running and not waited for at all: it answers "still thinking", runs when
//!   the call that asked it returns, and its answer arrives as an event;
//! - every other wait is bounded by the frame's budget, so two plugins whose doors call each other wait each other
//!   out within it;
//! - while the worker is still busy with a call the frame stopped waiting for, a new call queued behind it is not
//!   waited for at all: the frame pays the budget once for a thinking plugin, not once for every hook it asks.

use std::sync::mpsc::{self, Sender};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;

use qymcad_notice::Notice;
use qymcad_threads::{CallNumber, Numbers, ServiceHandle, ServiceName, service};
use wasmtime::Engine;

use crate::answer::{Arrived, Asked, Board, Handing, Heard, Lane, Late, Waited, Waiter, pair};
use crate::bindings::PluginPre;
use crate::state::{PluginState, Registration, Shelf};
use crate::worker::{CallWork, Errand, LiveCell, Runner, RunnerParts, StartFailed};
use crate::{Doors, HookName, PluginFault, PluginHealth, PluginLimits};

/// The name of a plugin's worker thread.
const WORKER: ServiceName = ServiceName::new("plugin-worker");

/// One loaded plugin.
pub(crate) struct PluginSlot {
    shelf: Arc<Shelf>,
    doors: Doors,
    budget: Duration,
    live: Arc<LiveCell>,
    board: Arc<Board>,
    numbers: Numbers,
    /// The head a wake queued and not run yet will tell: a head that moves again before the worker reaches the wake
    /// moves this head and queues nothing more, so the plugin is woken once per run of moves, at the last head.
    wake: Arc<Mutex<WakeAt>>,
    // Dropped before the worker: the queue closing ends the worker's loop at once, so its join does not wait.
    queue: Sender<Errand>,
    _worker: ServiceHandle,
}

/// Whether a wake of a plugin is queued and for which head.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum WakeAt {
    /// None is queued.
    Idle,
    /// One is queued, to tell the head of this revision number.
    Queued(u64),
}

/// The work of a wake telling the head of revision `rev`.
pub(crate) type WakeWork = fn(u64) -> Box<CallWork<()>>;

/// A plugin started for the first time, and what it registered.
pub(crate) struct Started {
    /// The plugin.
    pub(crate) slot: PluginSlot,
    /// What its start registered.
    pub(crate) found: Registration,
}

/// What a plugin is started from.
pub(crate) struct StartAsk<'a> {
    /// What it brought and was granted.
    pub(crate) shelf: Arc<Shelf>,
    /// The doors its calls end at.
    pub(crate) doors: Doors,
    /// Its caps.
    pub(crate) limits: PluginLimits,
    /// The engine.
    pub(crate) engine: &'a Engine,
    /// The component, linked.
    pub(crate) pre: PluginPre<PluginState>,
}

impl PluginSlot {
    /// Starts the plugin for the first time on a worker of its own: an instance, its start, what it registered. The
    /// loading thread waits for the start whole: loading is not a frame, and the start's deadline bounds it.
    pub(crate) fn start(ask: StartAsk<'_>) -> Result<Started, StartFailed> {
        let live = Arc::new(LiveCell::new());
        let parts = RunnerParts {
            shelf: Arc::clone(&ask.shelf),
            doors: ask.doors.clone(),
            limits: ask.limits,
            engine: ask.engine.clone(),
            pre: ask.pre,
            live: Arc::clone(&live),
        };
        let (queue, errands) = mpsc::channel::<Errand>();
        let runner = Runner::new(parts);
        let worker = service(WORKER, move |stop| runner.serve(&errands, stop))
            .map_err(|_| StartFailed::Fault(PluginFault::NoInstance))?;
        let (told, heard) = mpsc::channel();
        let errand: Errand = Box::new(move |runner: &mut Runner| {
            let _ = told.send(runner.first_start());
        });
        queue.send(errand).map_err(|_| StartFailed::Fault(PluginFault::NoInstance))?;
        let found = heard.recv().map_err(|_| StartFailed::Fault(PluginFault::NoInstance))??;
        let slot = PluginSlot {
            shelf: ask.shelf,
            doors: ask.doors,
            budget: ask.limits.deadlines.frame,
            live,
            board: Arc::new(Board::new()),
            numbers: Numbers::new(),
            wake: Arc::new(Mutex::new(WakeAt::Idle)),
            queue,
            _worker: worker,
        };
        Ok(Started { slot, found })
    }

    /// The number of the next call.
    fn number(&self) -> CallNumber {
        self.numbers.next()
    }

    /// How long a call asked from this thread is waited for: the frame's budget; nothing on the plugin's own
    /// worker, where the call asking is the one the queued call waits behind; nothing while the worker is still
    /// busy with a call the frame stopped waiting for, which the queued call waits behind too.
    fn wait_here(&self) -> Duration {
        let own = self.live.lock().worker == Some(std::thread::current().id());
        if own || self.board.thinking() { Duration::ZERO } else { self.budget }
    }

    /// Queues `work` as the call `call`; its answer goes to the waiter answered, a late answer as `late` says. A
    /// call whose asker moved on before it ran is not run.
    fn post<R: Send + 'static>(&self, call: HookName, work: Box<CallWork<R>>, late: Late<R>) -> Waiter<R> {
        let ends = pair(self.number(), late, Arc::clone(&self.board));
        let reply = ends.reply;
        let errand: Errand = Box::new(move |runner: &mut Runner| {
            if reply.abandoned() {
                return;
            }
            let outcome = runner.run(call, work);
            reply.answer(outcome);
        });
        // A worker gone drops the errand, and with it the reply: the waiter hears the plugin is gone.
        let _ = self.queue.send(errand);
        ends.waiter
    }

    /// Asks the hook `call` of a lane for `input`: the answer when it comes within the budget, else "still thinking"
    /// with the lane's last answer. The call awaited for the same input is waited for again instead of asked twice;
    /// the one awaited for another input is dropped, its answer stale.
    pub(crate) fn ask<K, R>(
        &self,
        lane: &Lane<K, R>,
        input: K,
        call: HookName,
        work: impl FnOnce() -> Box<CallWork<R>>,
    ) -> Heard<R>
    where
        K: PartialEq,
        R: Clone + Send + 'static,
    {
        let mut asked = match lane.take_same(&input) {
            Some(asked) => asked,
            None => Asked { input, held: self.post(call, work(), Late::Kept) },
        };
        match asked.held.wait(self.wait_here()) {
            Waited::Answered(outcome) => {
                if let Ok(answer) = &outcome {
                    lane.heard(answer);
                }
                Heard::Now(outcome)
            }
            Waited::Late => Heard::Thinking { last: lane.late(asked) },
        }
    }

    /// Calls `call` once, for an action whose every call is meant (a press of a command): the answer within the
    /// budget, else "still thinking" now and `hand` of its answer as the event when it comes.
    pub(crate) fn hand<R: Send + 'static>(&self, call: HookName, work: Box<CallWork<R>>, hand: Handing<R>) -> Heard<R> {
        let mut waiter = self.post(call, work, Late::Handed(hand));
        match waiter.wait(self.wait_here()) {
            Waited::Answered(outcome) => Heard::Now(outcome),
            Waited::Late => {
                waiter.let_go();
                Heard::Thinking { last: None }
            }
        }
    }

    /// Wakes the plugin for the head of revision `rev`, on its own worker, waiting for nothing. Wakes merge: while
    /// one is queued and not run yet, a later head only moves the head it will tell.
    pub(crate) fn wake(&self, rev: u64, work: WakeWork) {
        {
            let mut at = self.wake.lock().unwrap_or_else(PoisonError::into_inner);
            let queued = matches!(*at, WakeAt::Queued(_));
            *at = WakeAt::Queued(rev);
            if queued {
                return;
            }
        }
        let at = Arc::clone(&self.wake);
        let errand: Errand = Box::new(move |runner: &mut Runner| {
            let told = std::mem::replace(&mut *at.lock().unwrap_or_else(PoisonError::into_inner), WakeAt::Idle);
            if let WakeAt::Queued(rev) = told {
                let _ = runner.run(HookName::Wake, work(rev));
            }
        });
        let _ = self.queue.send(errand);
    }

    /// Where the plugin stands.
    pub(crate) fn health(&self) -> PluginHealth {
        self.live.lock().health
    }

    /// What the plugin and its faults said since the last time this was asked.
    pub(crate) fn take_said(&self) -> Vec<Notice> {
        std::mem::take(&mut self.live.lock().said)
    }

    /// The late answers that arrived since the last time this was asked.
    pub(crate) fn take_arrived(&self) -> Vec<Arrived> {
        self.board.take_arrived()
    }

    /// What it brought and was granted.
    pub(crate) fn shelf(&self) -> &Shelf {
        &self.shelf
    }

    /// The doors its calls end at.
    pub(crate) fn doors(&self) -> &Doors {
        &self.doors
    }
}
