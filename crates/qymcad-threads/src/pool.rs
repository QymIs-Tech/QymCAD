//! The pool of long-lived workers, its owner and its handle. The one job owned here: run a task on a thread of the
//! budget, and end every such thread before the program ends.

use std::fmt;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::sync::Arc;
use std::thread::{Builder, JoinHandle};
use std::time::{Duration, Instant};

use crate::permits::{Open, Shared, Task};
use crate::ticket::{Outcome, call};
use crate::{ServiceName, ThreadCount, Ticket};

/// How long a pool dropped without [`ThreadPool::close`] waits for its workers: as long as the end of the program
/// waits for a rebuild. A process ended with a thread still inside the kernel ran the kernel's static destructors
/// under it. Reported behaviour: of 40 programs ended during a rebuild, 5 hung and 1 ended with SIGABRT.
const DROPPED_POOL_WAIT: Duration = Duration::from_secs(120);

/// The pool could not be started.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StartRefused {
    /// The system started not one of the workers asked for.
    NoThread {
        /// The workers asked for.
        asked: ThreadCount,
    },
    /// The system refused the thread of a service ([`crate::service`]).
    NoService {
        /// The service.
        name: ServiceName,
    },
}

/// How the end of a pool went.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Closed {
    /// Every worker ended and was joined.
    AllJoined,
    /// The time ran out with workers still in a task; they are left to end on their own.
    Left {
        /// The workers still running.
        running: usize,
    },
}

/// How much of the budget is held now, for the harness and the problem report.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Usage {
    /// Permits held: threads computing for the program besides the window's own.
    pub held: usize,
    /// The budget.
    pub threads: ThreadCount,
    /// Tasks queued for a worker.
    pub queued: usize,
}

/// The owner of the pool: made once at the start of the program, closed once at its end. Not cloned; it hands out
/// [`ThreadBudget`] handles.
pub struct ThreadPool {
    shared: Arc<Shared>,
    workers: Vec<JoinHandle<()>>,
}

/// THE thread budget: a handle to the one pool, cloned cheaply and handed to whoever computes in parallel. Holding a
/// handle does not keep the workers alive; the [`ThreadPool`] does.
#[derive(Clone)]
pub struct ThreadBudget {
    shared: Arc<Shared>,
}

impl fmt::Debug for ThreadBudget {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("ThreadBudget").field("threads", &self.threads()).finish_non_exhaustive()
    }
}

impl ThreadPool {
    /// The pool of `threads` workers and as many permits. A worker the system refuses to start is left out: the
    /// permits stay as many as the budget, so fewer workers only queue jobs longer.
    ///
    /// # Errors
    ///
    /// [`StartRefused::NoThread`] when not one worker started.
    pub fn start(threads: ThreadCount) -> Result<ThreadPool, StartRefused> {
        let shared = Arc::new(Shared::new(threads));
        let mut workers = Vec::with_capacity(threads.get());
        for index in 0..threads.get() {
            let mine = Arc::clone(&shared);
            shared.lock().alive += 1;
            match Builder::new()
                .stack_size(crate::THREAD_STACK)
                .name(format!("qymcad-worker-{index}"))
                .spawn(move || work(&mine))
            {
                Ok(handle) => workers.push(handle),
                Err(_) => shared.lock().alive -= 1,
            }
        }
        if workers.is_empty() {
            return Err(StartRefused::NoThread { asked: threads });
        }
        Ok(ThreadPool { shared, workers })
    }

    /// A handle to hand down.
    #[must_use]
    pub fn budget(&self) -> ThreadBudget {
        ThreadBudget { shared: Arc::clone(&self.shared) }
    }

    /// End the pool: no task is taken any more, queued tasks are dropped (their tickets say [`crate::Taken::Dropped`]),
    /// and every worker is waited for at most `within` after its task in hand. The job runner waits for its jobs before
    /// this, so at the end of the program nothing is left queued.
    #[must_use]
    pub fn close(mut self, within: Duration) -> Closed {
        self.shut(within)
    }

    fn shut(&mut self, within: Duration) -> Closed {
        let until = Instant::now() + within;
        let mut state = self.shared.lock();
        state.open = Open::Closing;
        let dropped: Vec<Task> = state.tasks.drain(..).collect();
        self.shared.wake();
        while state.alive > 0 && Instant::now() < until {
            state = self.shared.wait_until(state, until);
        }
        let running = state.alive;
        drop(state);
        // Dropping the queued tasks outside the lock: each drops its reply, which writes its ticket.
        drop(dropped);
        let workers = std::mem::take(&mut self.workers);
        if running > 0 {
            return Closed::Left { running };
        }
        for worker in workers {
            // A worker's loop catches the unwind of every task, so a join that reports one has nothing to add.
            let _unwound = worker.join();
        }
        Closed::AllJoined
    }
}

impl Drop for ThreadPool {
    fn drop(&mut self) {
        if !self.workers.is_empty() {
            let _closed = self.shut(DROPPED_POOL_WAIT);
        }
    }
}

/// The loop of one worker: wait for a task and a free permit together, run the task holding the permit, give it back.
fn work(shared: &Shared) {
    loop {
        let mut state = shared.lock();
        let task = loop {
            if state.open == Open::Closing {
                break None;
            }
            if state.free > 0
                && let Some(task) = state.tasks.pop_front()
            {
                state.free -= 1;
                break Some(task);
            }
            state = shared.wait(state);
        };
        let Some(task) = task else {
            state.alive -= 1;
            drop(state);
            shared.wake();
            return;
        };
        drop(state);
        task();
        shared.give_back(1);
    }
}

impl ThreadBudget {
    /// The budget.
    #[must_use]
    pub fn threads(&self) -> ThreadCount {
        self.shared.threads()
    }

    /// How much of the budget is held now.
    #[must_use]
    pub fn usage(&self) -> Usage {
        let state = self.shared.lock();
        let threads = self.shared.threads();
        Usage { held: threads.get() - state.free, threads, queued: state.tasks.len() }
    }

    /// Run `task` on a worker of the pool when one is free and a permit with it, in the order tasks were started. The
    /// task's unwind is caught and answered as [`crate::Taken::Panicked`]. A task must not wait for the ticket of
    /// another task: with every permit held by such waiters nothing would run.
    #[must_use = "the ticket is the only way to the task's answer"]
    pub fn run<T, F>(&self, task: F) -> Ticket<T>
    where
        T: Send + 'static,
        F: FnOnce() -> T + Send + 'static,
    {
        let made = call();
        let reply = made.reply;
        let boxed: Task = Box::new(move || {
            // A task whose ticket was abandoned while it was queued is not run: its answer is wanted by no one.
            if reply.abandoned() {
                return;
            }
            let outcome = match catch_unwind(AssertUnwindSafe(task)) {
                Ok(value) => Outcome::Returned(value),
                Err(_) => Outcome::Unwound,
            };
            reply.answer(outcome);
        });
        let mut state = self.shared.lock();
        match state.open {
            Open::Yes => {
                state.tasks.push_back(boxed);
                drop(state);
                self.shared.wake();
            }
            Open::Closing => {
                drop(state);
                // Dropped unrun: its reply answers the ticket as dropped.
                drop(boxed);
            }
        }
        made.ticket
    }

    /// The size the kernel's own thread pool is set to when a call holds this budget whole: the whole budget. The kernel
    /// runs its own parallel algorithms only under a [`crate::WholeLease`], so its threads and the program's never
    /// compute at once beyond the budget.
    #[must_use]
    pub fn occt_share(&self) -> ThreadCount {
        self.shared.threads()
    }

    /// The shared state, for the map of this crate.
    pub(crate) fn shared(&self) -> &Shared {
        &self.shared
    }

    /// The shared state, owned, for a lease that outlives the borrow of the handle.
    pub(crate) fn shared_arc(&self) -> Arc<Shared> {
        Arc::clone(&self.shared)
    }
}
