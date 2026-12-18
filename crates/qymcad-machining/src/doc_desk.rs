//! The desk of a window of the Machining: what the window holds between frames - the row shown, the folds - kept for
//! one document and dropped when another is opened. The one job owned here: the desk read for the document a view
//! shows.

use std::sync::{Mutex, MutexGuard, PoisonError};

/// What a window holds between frames, for one document.
pub(crate) trait OfDocument {
    /// The document it was kept for.
    fn document(&self) -> u64;

    /// A fresh one for the document `document`.
    fn fresh(document: u64) -> Self;
}

/// THE DESK IN `held` FOR THE DOCUMENT `document`: as it stands when it was kept for it, else fresh - a window opened
/// on another document starts anew. One a panic left is read as it stands.
pub(crate) fn desk_of<D: OfDocument>(held: &Mutex<D>, document: u64) -> MutexGuard<'_, D> {
    let mut desk = held.lock().unwrap_or_else(PoisonError::into_inner);
    if desk.document() != document {
        *desk = D::fresh(document);
    }
    desk
}
