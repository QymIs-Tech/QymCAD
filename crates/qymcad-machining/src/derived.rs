//! A VALUE THE MACHINING HAS COMPUTED OFF THE WINDOW'S THREAD, as a frame finds it: the path of an operation, the run
//! of a setup. The one job owned here: the seat of derived values asked under a key ([`DerivedFacts::derived`]) and its
//! answer read back as the value it is, or the words of why there is none.

use std::any::Any;

use qymcad_ops::{DeriveAsk, DerivedAnswer, DerivedFacts};
use qymcad_phrase::{Key, Phrase};

/// A value computed off the window's thread, as a frame finds it.
#[derive(Clone, Debug)]
pub(crate) enum Seen<T> {
    /// Computed.
    Ready(T),
    /// Being computed.
    Waiting,
    /// Not computed, for this reason.
    Refused(Phrase),
}

/// THE VALUE ASKED UNDER `ask`, whose job gives a `T`: computed once for its key, read by every frame after; the words
/// `unfinished` for a job that ended with nothing.
pub(crate) fn seen<T: Any + Clone + Send + Sync>(
    facts: &dyn DerivedFacts,
    ask: &DeriveAsk<'_>,
    unfinished: Key,
) -> Seen<T> {
    let unfinished = || Seen::Refused(Phrase::new(unfinished));
    match facts.derived(ask) {
        DerivedAnswer::Ready(value) => {
            value.downcast::<T>().map_or_else(|_| unfinished(), |value| Seen::Ready(T::clone(&value)))
        }
        DerivedAnswer::Waiting => Seen::Waiting,
        DerivedAnswer::Refused(phrase) => Seen::Refused(phrase),
        DerivedAnswer::Unfinished => unfinished(),
    }
}
