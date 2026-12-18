//! The ids of the records of the CAM section - parts, setups, operations - and the counter that gives them. The one
//! job owned here: an id of one kind of record, given once by its counter and never again, so an operation of a later
//! step that names a removed record names nothing rather than another one. An id is written as its number alone.

use std::cmp::Ordering;
use std::fmt;
use std::hash::{Hash, Hasher};
use std::marker::PhantomData;

use serde::{Deserialize, Serialize};

/// The id of a record of the kind `K` ([`PartRecord`], [`SetupRecord`], [`OperationRecord`]).
#[derive(Serialize, Deserialize)]
#[serde(bound = "")]
pub struct CamId<K> {
    raw: u64,
    #[serde(skip)]
    kind: PhantomData<fn() -> K>,
}

/// The kind of the id of a part brought in.
#[derive(Debug)]
pub enum PartRecord {}

/// The kind of the id of a setup.
#[derive(Debug)]
pub enum SetupRecord {}

/// The kind of the id of an operation.
#[derive(Debug)]
pub enum OperationRecord {}

/// The kind of the id of a tool of the table of tools.
#[derive(Debug)]
pub enum ToolKind {}

/// The id of a part brought into the CAM.
pub type PartCopyId = CamId<PartRecord>;
/// The id of a setup.
pub type SetupId = CamId<SetupRecord>;
/// The id of an operation.
pub type OperationId = CamId<OperationRecord>;
/// The id of a tool of the table of tools.
pub type CamToolId = CamId<ToolKind>;

impl<K> CamId<K> {
    /// The number of the id.
    #[must_use]
    pub fn raw(self) -> u64 {
        self.raw
    }

    /// The id of the number `raw`, as a row of the plan or an item laid in the view names it back.
    #[must_use]
    pub fn of_raw(raw: u64) -> CamId<K> {
        CamId { raw, kind: PhantomData }
    }
}

impl<K> Clone for CamId<K> {
    fn clone(&self) -> CamId<K> {
        *self
    }
}

impl<K> Copy for CamId<K> {}

impl<K> PartialEq for CamId<K> {
    fn eq(&self, other: &CamId<K>) -> bool {
        self.raw == other.raw
    }
}

impl<K> Eq for CamId<K> {}

impl<K> PartialOrd for CamId<K> {
    fn partial_cmp(&self, other: &CamId<K>) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

impl<K> Ord for CamId<K> {
    fn cmp(&self, other: &CamId<K>) -> Ordering {
        self.raw.cmp(&other.raw)
    }
}

impl<K> Hash for CamId<K> {
    fn hash<H: Hasher>(&self, state: &mut H) {
        self.raw.hash(state);
    }
}

impl<K> fmt::Debug for CamId<K> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "#{}", self.raw)
    }
}

/// THE COUNTER OF THE IDS OF ONE KIND: the next id it gives, past every id it gave. Written as that number alone.
#[derive(Serialize, Deserialize)]
#[serde(bound = "", transparent)]
pub(crate) struct IdCounter<K> {
    next: u64,
    #[serde(skip)]
    kind: PhantomData<fn() -> K>,
}

impl<K> IdCounter<K> {
    /// The id it gives next.
    pub(crate) fn next(&self) -> CamId<K> {
        CamId::of_raw(self.next)
    }

    /// A fresh id, the counter moved past it; `None` when every id was given.
    pub(crate) fn fresh(&mut self) -> Option<CamId<K>> {
        let id = self.next();
        self.next = self.next.checked_add(1)?;
        Some(id)
    }

    /// Whether it gave no id yet: what a section writes no field for.
    pub(crate) fn untouched(&self) -> bool {
        self.next == 0
    }

    /// Whether `id` is one the counter gave: below the next.
    pub(crate) fn gave(&self, id: CamId<K>) -> bool {
        id.raw < self.next
    }
}

impl<K> Default for IdCounter<K> {
    fn default() -> IdCounter<K> {
        IdCounter { next: 0, kind: PhantomData }
    }
}

impl<K> Clone for IdCounter<K> {
    fn clone(&self) -> IdCounter<K> {
        IdCounter { next: self.next, kind: PhantomData }
    }
}

impl<K> PartialEq for IdCounter<K> {
    fn eq(&self, other: &IdCounter<K>) -> bool {
        self.next == other.next
    }
}

impl<K> fmt::Debug for IdCounter<K> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "next #{}", self.next)
    }
}
