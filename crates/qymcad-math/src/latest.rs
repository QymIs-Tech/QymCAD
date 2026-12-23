//! The last values kept: a memory of answers worked out before, the one kept longest ago let go past a count. The one
//! job owned here: how many are held and which goes, so what remembers its last few answers holds no queue of its own.

use std::collections::VecDeque;

/// The last `MOST` values kept. Read from the latest to the one kept longest ago.
#[derive(Clone, Debug)]
pub struct Latest<T, const MOST: usize> {
    /// The latest first.
    kept: VecDeque<T>,
}

impl<T, const MOST: usize> Default for Latest<T, MOST> {
    fn default() -> Latest<T, MOST> {
        Latest { kept: VecDeque::new() }
    }
}

impl<T, const MOST: usize> Latest<T, MOST> {
    /// `value` kept as the latest, the ones past `MOST` let go.
    pub fn keep(&mut self, value: T) {
        self.kept.push_front(value);
        self.kept.truncate(MOST);
    }

    /// The latest value that is `same`, taken out: kept again it is the latest.
    pub fn take(&mut self, same: impl Fn(&T) -> bool) -> Option<T> {
        self.kept.iter().position(same).and_then(|at| self.kept.remove(at))
    }

    /// The values kept, the latest first.
    pub fn iter(&self) -> impl Iterator<Item = &T> {
        self.kept.iter()
    }

    /// The values kept, to change in place, the latest first.
    pub fn iter_mut(&mut self) -> impl Iterator<Item = &mut T> {
        self.kept.iter_mut()
    }

    /// How many are kept.
    #[must_use]
    pub fn count(&self) -> usize {
        self.kept.len()
    }

    /// Nothing kept any more.
    pub fn clear(&mut self) {
        self.kept.clear();
    }
}
