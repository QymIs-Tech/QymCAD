//! AN INDEX OF THE RECORDS OF A STORE CAUGHT UP FROM STEP TO STEP through the log of the store
//! ([`Store::written_between`]): the records written read alone, every record where the log does not tell. The one job
//! owned here: which records an index reads again; what it holds of a record is its own ([`Learns`]).

use qymcad_doc::Store;
use qymcad_math::work::{WorkKind, did};

/// An index over records of the kind `T`.
pub(super) trait Learns<T>: Default {
    /// `record` taken into the index.
    fn learn(&mut self, record: &T);
    /// `record`, as the store described held it, taken out of the index.
    fn forget(&mut self, record: &T);
}

/// An index and the store it describes. It holds the store, so the next write into that store copies its table once -
/// one copy against the passes it spares.
#[derive(Clone, Debug)]
pub(super) struct Caught<T, I> {
    /// The store described, as it stood when the index was caught up.
    store: Store<T>,
    index: I,
}

/// How an index was brought up to a store.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum CaughtBy {
    /// The records the log names were read.
    Log,
    /// Every record was read: nothing was kept, or the log does not reach back.
    Whole,
}

/// An index standing at the store asked of.
#[derive(Clone, Copy, Debug)]
pub(super) struct UpToDate<'k, I> {
    /// The index.
    pub(super) index: &'k I,
    /// How it came there.
    pub(super) by: CaughtBy,
}

impl<T, I: Learns<T>> Caught<T, I> {
    /// THE INDEX OF `now`, caught up from `kept`, the one read before, where the logs of the two stores reach back to
    /// one store (the store read before, or a store both were copied from - a check settles a copy beside the run),
    /// else read whole; kept in `kept` for the next. Caught up through the log of `now` alone, an index read for a
    /// check's copy is read whole again for the run: 20 480 records a step among 4 096 rectangles.
    pub(super) fn up_to<'k>(kept: &'k mut Option<Caught<T, I>>, now: &Store<T>) -> UpToDate<'k, I> {
        let since = kept.take().and_then(|was| now.written_between(&was.store).known().map(|ids| Since { was, ids }));
        let Some(Since { mut was, ids }) = since else {
            did(WorkKind::RecordWalked, now.len());
            let mut index = I::default();
            for record in now.iter() {
                index.learn(record);
            }
            return UpToDate { index: &kept.insert(Caught { store: now.clone(), index }).index, by: CaughtBy::Whole };
        };
        did(WorkKind::RecordWalked, ids.len());
        for id in ids {
            if let Some(record) = was.store.get(id) {
                was.index.forget(record);
            }
            if let Some(record) = now.get(id) {
                was.index.learn(record);
            }
        }
        was.store = now.clone();
        UpToDate { index: &kept.insert(was).index, by: CaughtBy::Log }
    }
}

/// An index kept and the records written since the store it describes.
struct Since<T, I> {
    was: Caught<T, I>,
    ids: std::collections::BTreeSet<qymcad_doc::Id<T>>,
}
