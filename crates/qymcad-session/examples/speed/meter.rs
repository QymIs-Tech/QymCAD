//! The cost of a work as the counters of the system read it: the wall clock less the share of it the threads of the
//! process stood ready with no processor free. On a machine shared with other builds (a load of 4 to 25 on 20
//! threads while these numbers were taken) the wall clock carries the other work's share; `work` does not.
//!
//! The rule is the one the numbers of the released program were taken by, so the two sides compare: the threads'
//! `schedstat` (nanoseconds run, nanoseconds ready on a queue), the process's own processor time from `/proc/self/stat`
//! (it keeps the threads that ended), and the work as the wall scaled by run / (run + waited). A work under two ticks of
//! that count (20 ms) is read as its wall.

use std::fs;
use std::time::{Duration, Instant};

/// A work shorter than this many milliseconds of processor time is read as its wall: the count of the process runs in
/// ticks of 10 ms.
const PROCESS_TICK_FLOOR: Duration = Duration::from_millis(20);

/// The time one thread ran and stood ready, from its `schedstat`.
struct ThreadTime {
    id: String,
    ran: Duration,
    waited: Duration,
}

/// The counters and the clock at one instant.
struct Reading {
    at: Instant,
    threads: Vec<ThreadTime>,
    process: Option<Duration>,
}

/// Which end of a measure a reading is: at the start the counters are read first, at the end the clock first, so a
/// thread taken off its processor between the two never has its wait charged as work.
#[derive(Clone, Copy)]
enum Moment {
    Start,
    End,
}

/// What a work cost.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Cost {
    /// On the wall clock.
    pub(crate) wall: Duration,
    /// The wall less the share the threads stood waiting for a processor.
    pub(crate) work: Duration,
    /// Processor time of the whole process.
    pub(crate) cpu: Duration,
    /// Time the threads stood ready with no processor.
    pub(crate) waited: Duration,
}

/// A measure started.
pub(crate) struct Meter {
    from: Reading,
}

fn thread_time(id: String, path: &str) -> Option<ThreadTime> {
    let text = fs::read_to_string(path).ok()?;
    let mut fields = text.split_whitespace().map(str::parse::<u64>);
    let ran = fields.next()?.ok()?;
    let waited = fields.next()?.ok()?;
    Some(ThreadTime { id, ran: Duration::from_nanos(ran), waited: Duration::from_nanos(waited) })
}

/// User and system time of the process, in ticks of 1/100 s.
fn process_time() -> Option<Duration> {
    let stat = fs::read_to_string("/proc/self/stat").ok()?;
    let fields: Vec<&str> = stat.rsplit(')').next()?.split_whitespace().collect();
    let ticks = fields.get(11)?.parse::<u64>().ok()? + fields.get(12)?.parse::<u64>().ok()?;
    Some(Duration::from_millis(ticks * 10))
}

fn read(when: Moment) -> Reading {
    let clock_first = Instant::now();
    let threads = fs::read_dir("/proc/self/task")
        .map(|dir| {
            dir.flatten()
                .filter_map(|e| {
                    let id = e.file_name().to_string_lossy().into_owned();
                    thread_time(id, &format!("{}/schedstat", e.path().display()))
                })
                .collect()
        })
        .unwrap_or_default();
    let process = process_time();
    let at = match when {
        Moment::Start => Instant::now(),
        Moment::End => clock_first,
    };
    Reading { at, threads, process }
}

impl Meter {
    /// A measure from now.
    pub(crate) fn start() -> Meter {
        Meter { from: read(Moment::Start) }
    }

    /// The cost from the start to now.
    pub(crate) fn cost(&self) -> Cost {
        let to = read(Moment::End);
        let wall = to.at.duration_since(self.from.at);
        let (Some(from_cpu), Some(to_cpu)) = (self.from.process, to.process) else {
            return Cost { wall, work: wall, cpu: wall, waited: Duration::ZERO };
        };
        let before = |id: &str| self.from.threads.iter().find(|t| t.id == id);
        let waited: Duration = to
            .threads
            .iter()
            .map(|t| t.waited.saturating_sub(before(&t.id).map_or(Duration::ZERO, |b| b.waited)))
            .sum();
        let ran_threads: Duration =
            to.threads.iter().map(|t| t.ran.saturating_sub(before(&t.id).map_or(Duration::ZERO, |b| b.ran))).sum();
        let cpu = to_cpu.saturating_sub(from_cpu);
        let ran = cpu.max(ran_threads);
        let work = if ran < PROCESS_TICK_FLOOR {
            wall
        } else {
            wall.mul_f64(ran.as_secs_f64() / (ran + waited).as_secs_f64())
        };
        Cost { wall, work, cpu, waited }
    }
}

/// The load of the last minute, as the system reports it.
pub(crate) fn load() -> String {
    fs::read_to_string("/proc/loadavg")
        .ok()
        .and_then(|l| l.split_whitespace().next().map(str::to_owned))
        .unwrap_or_else(|| "?".to_owned())
}

/// A value of `/proc/self/status` in kB (`VmRSS:`, `VmHWM:`).
pub(crate) fn status_kb(key: &str) -> u64 {
    fs::read_to_string("/proc/self/status")
        .unwrap_or_default()
        .lines()
        .find(|l| l.starts_with(key))
        .and_then(|l| l.split_whitespace().nth(1))
        .and_then(|v| v.parse().ok())
        .unwrap_or(0)
}
