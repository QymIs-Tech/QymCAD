//! How the failures of the budget are told to the person: a key per variant and its tone, every match exhaustive.

use qymcad_phrase::{Arg, Phrase, Said, Tone, key};

use crate::{ItemFailed, StartRefused};

impl Said for StartRefused {
    fn phrase(&self) -> Phrase {
        match self {
            StartRefused::NoThread { asked } => {
                Phrase::new(key!("threads-no-thread-started")).with("count", Arg::count(asked.get()))
            }
            // The name of a service is a word of the program, not of the person: it goes to the journal, not here.
            StartRefused::NoService { .. } => Phrase::new(key!("threads-no-service-started")),
        }
    }

    fn tone(&self) -> Tone {
        match self {
            StartRefused::NoThread { .. } | StartRefused::NoService { .. } => Tone::Error,
        }
    }
}

impl Said for ItemFailed {
    fn phrase(&self) -> Phrase {
        match self {
            ItemFailed::Panicked { index } => {
                Phrase::new(key!("threads-item-panicked")).with("index", Arg::place(*index))
            }
            ItemFailed::Unanswered { index } => {
                Phrase::new(key!("threads-item-unanswered")).with("index", Arg::place(*index))
            }
        }
    }

    fn tone(&self) -> Tone {
        match self {
            ItemFailed::Panicked { .. } | ItemFailed::Unanswered { .. } => Tone::Error,
        }
    }
}
