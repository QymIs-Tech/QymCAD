//! The monotonic clock of WASI as a plugin reads it. The one job owned here: a sleep of a plugin ends, at the latest,
//! at the end of the call it sleeps in.
//!
//! A call's deadline is an epoch: it stops the plugin's own code, which checks the epoch at every loop head and call,
//! but not a wait inside the host. WASI's own clock sleeps as long as it is asked (`subscribe-duration`, then `poll`),
//! so a plugin asking for an hour would hold its worker an hour past its deadline, and every call queued behind it.
//! Here the pollable of a sleep is ready at what was asked or at the end of the call, whichever comes first; the
//! plugin's code then runs on into the passed epoch and is stopped as a runaway loop is. A plugin reading the clock
//! in a loop (`now` until a time comes) is its own code running and is stopped by the epoch alone.

use std::time::{Duration, Instant};

use wasmtime::component::Resource;
use wasmtime_wasi::p2::bindings::clocks::monotonic_clock;
use wasmtime_wasi::p2::{DynPollable, Pollable, subscribe};

use crate::state::PluginState;

/// The finest step the clock tells, in nanoseconds: the machine's monotonic clock counts nanoseconds.
const RESOLUTION_NANOS: u64 = 1;

/// A sleep of a plugin: ready when it ends.
struct Sleep {
    until: tokio::time::Instant,
}

#[wasmtime_wasi::async_trait]
impl Pollable for Sleep {
    async fn ready(&mut self) {
        tokio::time::sleep_until(self.until).await;
    }
}

/// The nanoseconds of `span`, held at the largest the clock counts.
fn nanos(span: Duration) -> u64 {
    u64::try_from(span.as_nanos()).unwrap_or(u64::MAX)
}

impl PluginState {
    /// A sleep until `asked` (`None`: past what the clock counts), ended at the end of the call running.
    fn sleep(&mut self, asked: Option<Instant>) -> wasmtime::Result<Resource<DynPollable>> {
        let until = asked.map_or(self.call_ends, |asked| asked.min(self.call_ends));
        let sleep = self.table.push(Sleep { until: tokio::time::Instant::from_std(until) })?;
        subscribe(&mut self.table, sleep)
    }
}

impl monotonic_clock::Host for PluginState {
    fn now(&mut self) -> wasmtime::Result<monotonic_clock::Instant> {
        Ok(nanos(self.clock_from.elapsed()))
    }

    fn resolution(&mut self) -> wasmtime::Result<monotonic_clock::Duration> {
        Ok(RESOLUTION_NANOS)
    }

    fn subscribe_instant(&mut self, when: monotonic_clock::Instant) -> wasmtime::Result<Resource<DynPollable>> {
        let asked = self.clock_from.checked_add(Duration::from_nanos(when));
        self.sleep(asked)
    }

    fn subscribe_duration(&mut self, span: monotonic_clock::Duration) -> wasmtime::Result<Resource<DynPollable>> {
        let asked = Instant::now().checked_add(Duration::from_nanos(span));
        self.sleep(asked)
    }
}
