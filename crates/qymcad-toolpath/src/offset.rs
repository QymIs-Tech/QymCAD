//! The work offset of a setup: which of the controller's offsets (`G54`, `G55`, ...) holds its zero. The one job owned
//! here: the number of an offset, from 1, never 0 - one value for the setup that keeps it and the post that writes it.

use serde::{Deserialize, Serialize};

/// The work offset of a setup, counted from 1 (`G54`). Made by [`WorkOffset::new`]; a value read from a file is
/// checked by [`WorkOffset::whole`] where it enters.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct WorkOffset {
    index: u16,
}

impl WorkOffset {
    /// The first work offset (`G54`).
    pub const FIRST: WorkOffset = WorkOffset { index: 1 };

    /// The work offset of `index`, from 1; none for zero.
    #[must_use]
    pub fn new(index: u16) -> Option<WorkOffset> {
        (index > 0).then_some(WorkOffset { index })
    }

    /// The index, from 1.
    #[must_use]
    pub fn index(self) -> u16 {
        self.index
    }

    /// Whether it holds what [`WorkOffset::new`] checks: what a value read from a file must hold.
    #[must_use]
    pub fn whole(self) -> bool {
        self.index > 0
    }
}
