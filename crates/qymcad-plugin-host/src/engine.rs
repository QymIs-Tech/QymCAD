//! The one engine every plugin runs on and the limits each plugin's store runs under. The one job owned here: a call
//! of a plugin ends - by its own return, by its deadline, or by its memory cap - so no plugin can freeze or swell the
//! program.
//!
//! Deadlines are epochs: one service thread ticks the engine every [`TICK`], and each call is given its deadline in
//! ticks before it starts, so a runaway loop traps with `Trap::Interrupt` within one tick of its deadline. Memory is
//! a cap of the store: a `memory.grow` past it answers -1 to the plugin, which is the plugin's to handle, not a trap.

use std::time::Duration;

use qymcad_threads::{Paused, ServiceHandle, ServiceName, StartRefused, service};
use wasmtime::{Config, Engine, StoreLimits, StoreLimitsBuilder};

use crate::CallKind;

/// The pace of the epoch: the finest a deadline can be. 10 ms: the epoch check costs a load and a compare per loop
/// head and call, and a tick this fine keeps a 200 ms hook deadline within 5 % of its length.
pub const TICK: Duration = Duration::from_millis(10);

/// The name of the thread that ticks the epoch.
const TICKER: ServiceName = ServiceName::new("plugin-epoch");

/// How long a call may run, by its kind.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CallDeadlines {
    /// A hook of a tool, a claim, a card or a panel: called on an event while the person waits for the frame.
    pub hook: Duration,
    /// A start, a wake, an action of a command, an event of a row: called once per press.
    pub action: Duration,
    /// How long the frame waits for the answer of any call before it goes on with "still thinking": the call runs on
    /// to its own deadline on the plugin's worker, and its answer arrives as an event.
    pub frame: Duration,
}

impl CallDeadlines {
    /// 200 ms for a hook: past it the person sees the tool lag behind; 5000 ms for an action: a step that builds a
    /// few bodies through the kernel fits in it; 8 ms for the frame: half of a frame at 60 Hz, the other half left
    /// for drawing, and above the 1 ms a hook of a small plugin takes, instance and copies across the boundary
    /// included.
    pub const FACTORY: CallDeadlines = CallDeadlines {
        hook: Duration::from_millis(200),
        action: Duration::from_millis(5000),
        frame: Duration::from_millis(8),
    };

    /// The deadline of a call of `kind`.
    #[must_use]
    pub fn of(self, kind: CallKind) -> Duration {
        match kind {
            CallKind::Hook => self.hook,
            CallKind::Action => self.action,
        }
    }
}

/// The caps of one plugin's store.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PluginLimits {
    /// The most linear memory the plugin may hold, in bytes.
    pub memory_bytes: usize,
    /// The most core instances its component may make. A component of one core module makes up to three: the module
    /// and the two shims that lower its imports.
    pub instances: usize,
    /// The most tables.
    pub tables: usize,
    /// The most elements of one table.
    pub table_elements: usize,
    /// The most linear memories.
    pub memories: usize,
    /// How long its calls may run.
    pub deadlines: CallDeadlines,
}

impl PluginLimits {
    /// 128 MiB of memory: a plugin that keeps a copy of a large sketch and its own tables fits; 16 core instances,
    /// 16 tables of 100 000 elements and 2 memories: far above what one component of a few modules makes.
    pub const FACTORY: PluginLimits = PluginLimits {
        memory_bytes: 128 << 20,
        instances: 16,
        tables: 16,
        table_elements: 100_000,
        memories: 2,
        deadlines: CallDeadlines::FACTORY,
    };

    /// The store limits of these caps.
    pub(crate) fn store_limits(&self) -> StoreLimits {
        StoreLimitsBuilder::new()
            .memory_size(self.memory_bytes)
            .instances(self.instances)
            .tables(self.tables)
            .table_elements(self.table_elements)
            .memories(self.memories)
            .build()
    }

    /// The deadline of a call of `kind`, in ticks of the epoch: at least one.
    pub(crate) fn ticks(&self, kind: CallKind) -> u64 {
        let ticks = self.deadlines.of(kind).as_millis() / TICK.as_millis().max(1);
        u64::try_from(ticks).unwrap_or(u64::MAX).max(1)
    }
}

/// Why the engine could not be made.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum EngineRefusal {
    /// The compiler refused the configuration of this machine.
    NoEngine,
    /// The system refused the ticker thread.
    NoTicker(StartRefused),
}

/// The engine and the thread that ticks its epoch. Dropped, the ticker is asked to stop and joined.
pub(crate) struct Ticked {
    engine: Engine,
    _ticker: ServiceHandle,
}

impl Ticked {
    /// The engine, with its ticker started.
    pub(crate) fn start() -> Result<Ticked, EngineRefusal> {
        let mut config = Config::new();
        config.epoch_interruption(true);
        config.wasm_component_model(true);
        let engine = Engine::new(&config).map_err(|_| EngineRefusal::NoEngine)?;
        let ticking = engine.clone();
        let ticker = service(TICKER, move |stop| {
            while stop.pause(TICK) == Paused::Elapsed {
                ticking.increment_epoch();
            }
        })
        .map_err(EngineRefusal::NoTicker)?;
        Ok(Ticked { engine, _ticker: ticker })
    }

    /// The engine.
    pub(crate) fn engine(&self) -> &Engine {
        &self.engine
    }
}
