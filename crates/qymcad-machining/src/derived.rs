//! A VALUE THE MACHINING HAS COMPUTED OFF THE WINDOW'S THREAD, as a frame finds it: the path of an operation, the run
//! of a setup. The one job owned here: the seat of derived values asked under a key ([`DerivedFacts::derived`]) and its
//! answer read back as the value it is, or the words of why there is none.

use std::any::Any;

use qymcad_ops::{DeriveAsk, DerivedAnswer, DerivedFacts, Keeps};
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
    read_back(facts.derived(ask), unfinished)
}

/// A value asked for by its key alone.
#[derive(Clone, Copy)]
pub(crate) struct KnownAsk {
    /// The key.
    pub(crate) key: u128,
    /// How long it is kept.
    pub(crate) keeps: Keeps,
    /// The words for a job that ended with nothing.
    pub(crate) unfinished: Key,
}

/// THE VALUE OF `ask` IF IT WAS ASKED BEFORE ([`seen`]), landed or on its way; `None` for one never asked: only then
/// is what it is computed from gathered.
pub(crate) fn seen_before<T: Any + Clone + Send + Sync>(facts: &dyn DerivedFacts, ask: KnownAsk) -> Option<Seen<T>> {
    facts.derived_known(ask.key, ask.keeps).map(|answer| read_back(answer, ask.unfinished))
}

/// The answer of the seat read back as the `T` it is.
fn read_back<T: Any + Clone + Send + Sync>(answer: DerivedAnswer, unfinished: Key) -> Seen<T> {
    let unfinished = || Seen::Refused(Phrase::new(unfinished));
    match answer {
        DerivedAnswer::Ready(value) => {
            value.downcast::<T>().map_or_else(|_| unfinished(), |value| Seen::Ready(T::clone(&value)))
        }
        DerivedAnswer::Waiting => Seen::Waiting,
        DerivedAnswer::Refused(phrase) => Seen::Refused(phrase),
        DerivedAnswer::Unfinished => unfinished(),
    }
}
