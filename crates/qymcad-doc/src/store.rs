//! A store of records of one kind, ordered by id. Readable by everyone through `&Store<T>`; writable only inside an
//! [`crate::Edit`], whose store guards reach the `pub(crate)` methods. Stores are shared between revisions through
//! `Arc` and copied only when an edit first touches them, so an undo step costs the stores it changed, not the whole
//! document.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::{Arc, Weak};

use serde::{Deserialize, Serialize};

use crate::Id;

/// Records of one kind by id.
#[derive(Debug, Serialize, Deserialize)]
#[serde(bound(serialize = "T: Serialize", deserialize = "T: Deserialize<'de>"))]
pub struct Store<T> {
    items: Arc<BTreeMap<Id<T>, T>>,
    /// What was written into the store since the stores it was copied from: not saved, not compared.
    #[serde(skip, default = "Log::unknown")]
    log: Log<T>,
}

/// THE WRITES OF A STORE SINCE THE STORES IT WAS COPIED FROM: a stretch for every copy, from the store copied (held
/// weak, so the log keeps no revision alive) and the ids written since. A store copied on its first write opens a
/// stretch; a store whose records were written with no id, or built afresh, knows nothing of what changed.
#[derive(Debug)]
enum Log<T> {
    /// The stretches, the oldest first, at most [`LOG_STRETCHES`].
    Since(Vec<Stretch<T>>),
    /// Written with no id, or built afresh.
    Unknown,
}

/// One stretch of a log: the store copied, and the ids written into the copy.
#[derive(Debug)]
struct Stretch<T> {
    from: Weak<BTreeMap<Id<T>, T>>,
    ids: BTreeSet<Id<T>>,
}

/// How many copies a log reaches back over: a revision, the draft of an edit, the sketch an operation took out of it,
/// and a few steps of a gesture laid on each other.
const LOG_STRETCHES: usize = 8;

impl<T> Clone for Log<T> {
    fn clone(&self) -> Log<T> {
        match self {
            Log::Since(stretches) => Log::Since(
                stretches.iter().map(|s| Stretch { from: Weak::clone(&s.from), ids: s.ids.clone() }).collect(),
            ),
            Log::Unknown => Log::Unknown,
        }
    }
}

impl<T> Log<T> {
    /// The log of a store read from a file or built afresh: nothing is known of what changed.
    fn unknown() -> Log<T> {
        Log::Unknown
    }
}

/// What was written into a store since another ([`Store::written_since`]).
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Written<T> {
    /// Nothing: the two are the same shared value.
    Nothing,
    /// The records of these ids, added, changed or taken out.
    Ids(BTreeSet<Id<T>>),
    /// Not known: the store was built afresh, written with no id, or copied from another than the one asked of.
    Unknown,
}

impl<T> Clone for Store<T> {
    fn clone(&self) -> Store<T> {
        Store { items: Arc::clone(&self.items), log: self.log.clone() }
    }
}

impl<T> Default for Store<T> {
    fn default() -> Store<T> {
        Store { items: Arc::new(BTreeMap::new()), log: Log::Unknown }
    }
}

impl<T> PartialEq for Store<T>
where
    T: PartialEq,
{
    fn eq(&self, other: &Store<T>) -> bool {
        // one shared value is the same records: none is compared (a sketch of 8 000 points a step leaves alone is one
        // shared value)
        Arc::ptr_eq(&self.items, &other.items) || self.items == other.items
    }
}

impl<T> Store<T> {
    /// The record with this id, if it exists.
    #[must_use]
    pub fn get(&self, id: Id<T>) -> Option<&T> {
        self.items.get(&id)
    }

    /// Whether a record with this id exists.
    #[must_use]
    pub fn contains(&self, id: Id<T>) -> bool {
        self.items.contains_key(&id)
    }

    /// All records, in id order.
    pub fn iter(&self) -> impl Iterator<Item = &T> {
        self.items.values()
    }

    /// The greatest id held, read off the end of the ordered records without a walk; `None` for an empty store.
    #[must_use]
    pub fn last_id(&self) -> Option<Id<T>> {
        self.items.keys().next_back().copied()
    }

    /// All ids, in order.
    pub fn ids(&self) -> impl Iterator<Item = Id<T>> + '_ {
        self.items.keys().copied()
    }

    /// The number of records.
    #[must_use]
    pub fn len(&self) -> usize {
        self.items.len()
    }

    /// Whether the store is empty.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.items.is_empty()
    }

    /// Whether two stores are the same shared value (no edit touched either since they were cloned).
    #[must_use]
    pub fn shares(&self, other: &Store<T>) -> bool {
        Arc::ptr_eq(&self.items, &other.items)
    }

    /// WHAT WAS WRITTEN INTO THIS STORE SINCE `base`, a store it was copied from: nothing where the two are one shared
    /// value, the ids written where the store's log reaches back to `base`, else not known. A reader that is told
    /// the ids reads them instead of comparing the two stores record by record.
    #[must_use]
    pub fn written_since(&self, base: &Store<T>) -> Written<T> {
        if self.shares(base) {
            return Written::Nothing;
        }
        let Log::Since(stretches) = &self.log else { return Written::Unknown };
        let Some(start) = stretches.iter().position(|s| std::ptr::eq(s.from.as_ptr(), Arc::as_ptr(&base.items))) else {
            return Written::Unknown;
        };
        Written::Ids(stretches[start..].iter().flat_map(|s| s.ids.iter().copied()).collect())
    }
}

impl<T: Clone> Store<T> {
    /// The records, to change with no id told: the log of writes knows nothing of what changed after it.
    pub(crate) fn map_mut(&mut self) -> &mut BTreeMap<Id<T>, T> {
        self.log = Log::Unknown;
        Arc::make_mut(&mut self.items)
    }

    /// The records, to change the one of `id` (add, change or take out): the id goes into the log of writes, a new
    /// stretch opened where the records are shared and are copied now.
    pub(crate) fn map_mut_at(&mut self, id: Id<T>) -> &mut BTreeMap<Id<T>, T> {
        let shared = Arc::strong_count(&self.items) > 1 || Arc::weak_count(&self.items) > 0;
        if shared {
            let opened = Stretch { from: Arc::downgrade(&self.items), ids: BTreeSet::new() };
            match &mut self.log {
                Log::Since(stretches) => {
                    if stretches.len() >= LOG_STRETCHES {
                        let _oldest = stretches.remove(0);
                    }
                    stretches.push(opened);
                }
                Log::Unknown => self.log = Log::Since(vec![opened]),
            }
        }
        if let Log::Since(stretches) = &mut self.log
            && let Some(last) = stretches.last_mut()
        {
            let _new = last.ids.insert(id);
        }
        Arc::make_mut(&mut self.items)
    }
}
