//! The worker of one plugin: the thread its store lives on and every call of it runs on. The one job owned here: run
//! the calls queued to the plugin one after another against its instance, made afresh when the last call dropped it,
//! each under its deadline and the store's caps; on a trap, a deadline passed or an answer the host cannot take drop
//! the instance and say the fault once.
//!
//! The store is a local of the worker's body, owned by that thread alone: no lock guards it, so no lock is held while
//! the plugin runs. What the frame reads of the plugin (its health, what it said) is behind [`Live`]'s lock, taken
//! for a field write before or after a call, never across one.

use std::sync::mpsc::{Receiver, RecvTimeoutError};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::thread::ThreadId;
use std::time::Duration;

use qymcad_notice::Notice;
use qymcad_phrase::{Arg, Phrase, Said, Tone, key};
use qymcad_threads::ServiceStop;
use wasmtime::component::ResourceTableError;
use wasmtime::{Engine, Store, Trap};

use crate::bindings::{Plugin, PluginPre};
use crate::state::{Calling, PluginState, Records, Registration, Shelf};
use crate::{AnswerFault, Doors, HookName, HostTrap, PluginFault, PluginHealth, PluginLimits, TrapKind};

/// How often an idle worker looks whether its owner asked it to stop. The queue's closing wakes it at once; this is
/// the bound for a stop asked while the queue is still open. 100 ms: a stop is asked only when the program ends.
const STOP_PACE: Duration = Duration::from_millis(100);

/// What the frame reads of a plugin while its worker runs it.
pub(crate) struct Live {
    /// Where it stands.
    pub(crate) health: PluginHealth,
    /// What it and its faults said and the host has not taken yet.
    pub(crate) said: Vec<Notice>,
    /// The thread of its worker, once the worker runs: a call asked from that thread is a callback from inside the
    /// plugin's own call, and is queued without a wait.
    pub(crate) worker: Option<ThreadId>,
}

/// [`Live`] behind its lock.
pub(crate) struct LiveCell {
    live: Mutex<Live>,
}

impl LiveCell {
    /// A plugin running, with nothing said and no worker yet.
    pub(crate) fn new() -> LiveCell {
        LiveCell { live: Mutex::new(Live { health: PluginHealth::Running, said: Vec::new(), worker: None }) }
    }

    /// The lock. Nothing runs under it but a field read or write, so a poisoned lock holds a whole state.
    pub(crate) fn lock(&self) -> MutexGuard<'_, Live> {
        self.live.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

/// A plugin's instance and the store it lives in.
struct Running {
    store: Store<PluginState>,
    plugin: Plugin,
}

/// An instance made and started, and what its start registered.
struct Fresh {
    running: Running,
    found: Registration,
}

/// Why a first start did not start.
pub(crate) enum StartFailed {
    /// A call failed.
    Fault(PluginFault),
    /// The plugin refused, in its own words.
    Refused(Phrase),
}

/// What a call answered: the hook's answer translated, or what of it the host could not take.
pub(crate) type Answered<R> = wasmtime::Result<Result<R, AnswerFault>>;

/// The work of one call: given the instance and its store, the answer. It is moved to the plugin's worker.
pub(crate) type CallWork<R> = dyn FnOnce(&Plugin, &mut Store<PluginState>) -> Answered<R> + Send;

/// One thing queued to a worker: a call with the end its answer is written to.
pub(crate) type Errand = Box<dyn FnOnce(&mut Runner) + Send>;

/// The kind of a trap, as the plugin's row tells it.
fn trap_kind(trap: Trap) -> TrapKind {
    if trap == Trap::StackOverflow {
        TrapKind::StackOverflow
    } else if trap == Trap::UnreachableCodeReached {
        TrapKind::Unreachable
    } else if trap == Trap::MemoryOutOfBounds || trap == Trap::TableOutOfBounds || trap == Trap::HeapMisaligned {
        TrapKind::OutOfBounds
    } else if trap == Trap::IntegerDivisionByZero
        || trap == Trap::IntegerOverflow
        || trap == Trap::BadConversionToInteger
    {
        TrapKind::Arithmetic
    } else {
        TrapKind::Other
    }
}

/// The fault of a call that failed with `error`.
fn fault_of(error: &wasmtime::Error, call: HookName) -> PluginFault {
    if let Some(trap) = error.downcast_ref::<Trap>() {
        return if *trap == Trap::Interrupt {
            PluginFault::OutOfTime { call }
        } else {
            PluginFault::Trapped { call, trap: trap_kind(*trap) }
        };
    }
    if let Some(host) = error.downcast_ref::<HostTrap>() {
        return PluginFault::BadAnswer { call, what: host.what };
    }
    if error.downcast_ref::<ResourceTableError>().is_some() {
        return PluginFault::BadAnswer { call, what: AnswerFault::Handle };
    }
    PluginFault::Trapped { call, trap: TrapKind::Other }
}

/// What a worker is made of: the plugin, its doors and caps, the engine and the pre-linked component.
pub(crate) struct RunnerParts {
    /// What it brought and was granted.
    pub(crate) shelf: Arc<Shelf>,
    /// The doors its calls end at.
    pub(crate) doors: Doors,
    /// Its caps.
    pub(crate) limits: PluginLimits,
    /// The engine.
    pub(crate) engine: Engine,
    /// The component, linked.
    pub(crate) pre: PluginPre<PluginState>,
    /// What the frame reads of it.
    pub(crate) live: Arc<LiveCell>,
}

/// The side of a plugin that lives on its worker.
pub(crate) struct Runner {
    parts: RunnerParts,
    running: Option<Running>,
}

impl Runner {
    /// A runner of `parts`, with no instance yet.
    pub(crate) fn new(parts: RunnerParts) -> Runner {
        Runner { parts, running: None }
    }

    /// The body of the worker: runs the errands queued, in order, until the queue closes or a stop is asked.
    pub(crate) fn serve(mut self, errands: &Receiver<Errand>, stop: &ServiceStop) {
        self.parts.live.lock().worker = Some(std::thread::current().id());
        loop {
            match errands.recv_timeout(STOP_PACE) {
                Ok(errand) => errand(&mut self),
                Err(RecvTimeoutError::Timeout) => {
                    if stop.asked() {
                        return;
                    }
                }
                Err(RecvTimeoutError::Disconnected) => return,
            }
        }
    }

    /// A fresh instance, started. What its start registers is kept or dropped as `records` says.
    fn instance(&self, records: Records) -> Result<Fresh, StartFailed> {
        let parts = &self.parts;
        let state = PluginState::new(Arc::clone(&parts.shelf), parts.doors.clone(), &parts.limits);
        let mut store = Store::new(&parts.engine, state);
        store.limiter(|state| &mut state.limits);
        store.epoch_deadline_callback(|mut state| Ok(state.data_mut().deadline_passed()));
        store.set_epoch_deadline(parts.limits.ticks(HookName::Start.kind()));
        store.data_mut().begin_call(HookName::Start.kind());
        let plugin =
            parts.pre.instantiate(&mut store).map_err(|error| StartFailed::Fault(fault_of(&error, HookName::Start)))?;
        store.data_mut().calling = Calling::Start(records);
        store.data_mut().begin_call(HookName::Start.kind());
        let started = plugin.qymcad_plugin_lifecycle().call_start(&mut store);
        store.data_mut().calling = Calling::Idle;
        store.data_mut().abort_step();
        let said = std::mem::take(&mut store.data_mut().said);
        parts.live.lock().said.extend(said);
        match started {
            Ok(Ok(())) => {
                let found = std::mem::take(&mut store.data_mut().found);
                Ok(Fresh { running: Running { store, plugin }, found })
            }
            Ok(Err(refusal)) => {
                let said = store
                    .data()
                    .scope()
                    .refusal(&refusal)
                    .map_or_else(|| Phrase::new(key!("plugin-start-refused-unreadable")), |refusal| refusal.phrase());
                Err(StartFailed::Refused(said))
            }
            Err(error) => Err(StartFailed::Fault(fault_of(&error, HookName::Start))),
        }
    }

    /// The first start of the plugin: an instance, its start, what it registered.
    pub(crate) fn first_start(&mut self) -> Result<Registration, StartFailed> {
        let fresh = self.instance(Records::Kept)?;
        self.running = Some(fresh.running);
        Ok(fresh.found)
    }

    /// Runs `work` against the instance, made afresh when the last call dropped it, under the deadline of `call`. A
    /// failure drops the instance and is said once.
    ///
    /// # Errors
    ///
    /// The fault of the call; the instance is dropped.
    pub(crate) fn run<R>(&mut self, call: HookName, work: Box<CallWork<R>>) -> Result<R, PluginFault> {
        let mut running = match self.running.take() {
            Some(running) => running,
            None => match self.instance(Records::Dropped) {
                Ok(fresh) => fresh.running,
                Err(failed) => {
                    let fault = match failed {
                        StartFailed::Fault(fault) => fault,
                        StartFailed::Refused(_) => PluginFault::NoInstance,
                    };
                    self.faulted(fault);
                    return Err(fault);
                }
            },
        };
        let kind = call.kind();
        running.store.set_epoch_deadline(self.parts.limits.ticks(kind));
        running.store.data_mut().calling = Calling::Running(kind);
        running.store.data_mut().begin_call(kind);
        let answer = work(&running.plugin, &mut running.store);
        running.store.data_mut().calling = Calling::Idle;
        running.store.data_mut().abort_step();
        let said = std::mem::take(&mut running.store.data_mut().said);
        let fault = match answer {
            Ok(Ok(answer)) => {
                let mut live = self.parts.live.lock();
                live.said.extend(said);
                live.health = PluginHealth::Running;
                drop(live);
                self.running = Some(running);
                return Ok(answer);
            }
            Ok(Err(what)) => PluginFault::BadAnswer { call, what },
            Err(error) => fault_of(&error, call),
        };
        drop(running);
        self.parts.live.lock().said.extend(said);
        self.faulted(fault);
        Err(fault)
    }

    /// Marks the plugin faulted and says so, once for this fault.
    fn faulted(&self, fault: PluginFault) {
        let phrase = Phrase::new(key!("plugin-faulted"))
            .with("plugin", Arg::Text(self.parts.shelf.manifest.id.0.clone()))
            .with("fault", Arg::Phrase(Box::new(fault.phrase())));
        let mut live = self.parts.live.lock();
        live.health = PluginHealth::Faulted(fault);
        live.said.push(Notice { tone: Tone::Error, phrase });
    }
}
