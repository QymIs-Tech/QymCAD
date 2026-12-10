//! THE POOL MOVED: the program started its pool again with another size (the person changed how many cores a rebuild
//! takes), and the session goes onto the new one before the old one ends. Its jobs, its settle, its rebuild and a new
//! kernel session run on the new pool; every exact shape the old kernel session held is saved and loaded into the new
//! one when something wants it, as a document opened from its bundle loads its shapes, so nothing is built again and
//! the meshes, names and states stay as they were.
//!
//! Nothing moves while a job runs: a job holds the thread it has on the old pool and lands there, so the program keeps
//! the old pool until a move is done.

use std::sync::Arc;

use qymcad_jobs::RunMode;
use qymcad_ops::OpsSettle;
use qymcad_threads::ThreadBudget;

use crate::session::Session;

/// What asking the session to move to another pool did.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PoolMove {
    /// The session runs on the new pool; the old one may end.
    Moved,
    /// A job runs on the old pool: nothing moved, and the old pool must stay until a later move is done.
    Busy,
}

impl Session {
    /// THE SETTLE OF EVERY EDIT FROM NOTHING: no sketch keeps its solved parts, its problem or its regions from one run
    /// to the next ([`OpsSettle::forgetting`]) - the whole path a check runs beside a session that keeps them, to read
    /// the two documents alike. A move of the pool gives the settle that keeps them again.
    pub fn settle_from_nothing(&mut self) {
        self.settle = OpsSettle::forgetting(self.threads.clone());
        self.host.rebuilder.read_marks(self.settle.solved_marks());
    }

    /// How many threads the sketch solves of the session spread over: the cores of the setting the pool was made with.
    #[must_use]
    pub fn solve_threads(&self) -> qymcad_threads::ThreadCount {
        self.settle.solve_threads()
    }

    /// Moves the session onto `threads`, the budget of the program's new pool. See the module documentation.
    pub fn threads_changed(&mut self, threads: ThreadBudget) -> PoolMove {
        if !self.jobs.running().is_empty() {
            return PoolMove::Busy;
        }
        let held = self.host.rebuilder.held_in_kernel();
        // a shape that does not save is built again by the next run, as a body whose blob would not load; a kernel a
        // job still holds (a cancelled run whose step does not hear the stop) is not waited on
        let saved = match self.host.kernel.save_bodies_if_free(&held) {
            qymcad_rebuild::SaveTry::Saved(saved) => saved.unwrap_or_default(),
            qymcad_rebuild::SaveTry::Busy => return PoolMove::Busy,
        };
        if self.host.rebuilder.kernel_moved(threads.clone(), saved.clone()).is_err() {
            return PoolMove::Busy;
        }
        let mut blobs = self.host.blobs.as_ref().clone();
        blobs.blobs.retain(|kept| saved.blobs.iter().all(|moved| moved.body != kept.body));
        blobs.blobs.extend(saved.blobs);
        self.host.blobs = Arc::new(blobs);
        self.threads = threads.clone();
        self.settle = OpsSettle::new(threads.clone());
        self.host.rebuilder.read_marks(self.settle.solved_marks());
        self.host.kernel = self.env().kernel();
        if matches!(self.jobs.mode(), RunMode::Threads { .. }) {
            self.jobs.run_on(RunMode::Threads { budget: threads });
        }
        PoolMove::Moved
    }
}
