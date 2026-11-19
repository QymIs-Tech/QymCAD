//! Where the session writes the breadcrumbs of a run: the name of every operation it opens and where the open
//! document and its autosave live, so a crash report says what the person was doing and where the work is.
//!
//! The session holds a [`JournalSink`], never the lifecycle itself: the program owns the start and the end of the
//! process, and hands the session the sink the lifecycle writes through.

use std::sync::Arc;

use qymcad_diag::{JournalEvent, Lifecycle};

/// What receives the events of the session.
pub trait JournalSink {
    /// Takes one event.
    fn note(&self, event: &JournalEvent);
}

impl JournalSink for Lifecycle {
    fn note(&self, event: &JournalEvent) {
        Lifecycle::note(self, event);
    }
}

/// A sink shared with its owner: the program keeps the lifecycle to end the process with, the session writes through
/// the same one.
impl<T: JournalSink + ?Sized> JournalSink for Arc<T> {
    fn note(&self, event: &JournalEvent) {
        T::note(self, event);
    }
}

/// A sink that keeps nothing: for checks that read the session alone.
#[derive(Clone, Copy, Debug, Default)]
pub struct NoJournal;

impl JournalSink for NoJournal {
    fn note(&self, _event: &JournalEvent) {}
}
