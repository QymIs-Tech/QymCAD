//! How a job that ended without an output, and a stop that was refused, are told to the person: a key per variant
//! with the kind of the job as a nested phrase, and a tone. Every match is exhaustive.

use qymcad_phrase::{Arg, Phrase, Said, Tone, key};

use crate::{JobKind, StopRefused, Unfinished};

/// The kind of a job as the `job` argument of a phrase.
fn job(kind: JobKind) -> Arg {
    Arg::Phrase(Box::new(kind.name()))
}

impl Said for Unfinished {
    fn phrase(&self) -> Phrase {
        match self {
            Unfinished::Stopped { kind } => Phrase::new(key!("job-stopped")).with("job", job(*kind)),
            Unfinished::Panicked { kind } => Phrase::new(key!("job-panicked")).with("job", job(*kind)),
            Unfinished::NotRun { kind } => Phrase::new(key!("job-not-run")).with("job", job(*kind)),
        }
    }

    fn tone(&self) -> Tone {
        match self {
            Unfinished::Stopped { .. } => Tone::Info,
            Unfinished::Panicked { .. } | Unfinished::NotRun { .. } => Tone::Error,
        }
    }
}

impl Said for StopRefused {
    fn phrase(&self) -> Phrase {
        match self {
            StopRefused::NotStoppable { kind } => Phrase::new(key!("job-not-stoppable")).with("job", job(*kind)),
            StopRefused::NotRunning => Phrase::new(key!("job-not-running")),
        }
    }

    fn tone(&self) -> Tone {
        match self {
            StopRefused::NotStoppable { .. } | StopRefused::NotRunning => Tone::Refusal,
        }
    }
}
