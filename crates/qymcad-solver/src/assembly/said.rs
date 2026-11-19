//! What the verdicts and refusals of the assembly solver say to the person.

use qymcad_phrase::{Arg, Phrase, Said, Tone, key};

use super::{AsmRefusal, AsmVerdict, PullOutcome};

impl Said for AsmVerdict {
    fn phrase(&self) -> Phrase {
        match *self {
            AsmVerdict::Held => Phrase::new(key!("assembly-held")),
            AsmVerdict::NotHeld { residual } => {
                Phrase::new(key!("assembly-not-held")).with("residual", Arg::length(residual))
            }
            AsmVerdict::Stuck => Phrase::new(key!("assembly-stuck")),
        }
    }

    fn tone(&self) -> Tone {
        match self {
            AsmVerdict::Held => Tone::Done,
            AsmVerdict::NotHeld { .. } => Tone::Warning,
            AsmVerdict::Stuck => Tone::Error,
        }
    }
}

impl Said for PullOutcome {
    fn phrase(&self) -> Phrase {
        match self {
            PullOutcome::Moved => Phrase::new(key!("assembly-pull-moved")),
            PullOutcome::Held => Phrase::new(key!("assembly-pull-held")),
            PullOutcome::Grounded => Phrase::new(key!("assembly-pull-grounded")),
            PullOutcome::UnknownBody => Phrase::new(key!("assembly-pull-unknown-body")),
        }
    }

    fn tone(&self) -> Tone {
        match self {
            PullOutcome::Moved => Tone::Done,
            PullOutcome::Held | PullOutcome::Grounded => Tone::Info,
            PullOutcome::UnknownBody => Tone::Error,
        }
    }
}

impl Said for AsmRefusal {
    fn phrase(&self) -> Phrase {
        match self {
            AsmRefusal::UnknownBody { .. } => Phrase::new(key!("assembly-refused-unknown-body")),
            AsmRefusal::OneBody { .. } => Phrase::new(key!("assembly-refused-one-body")),
            AsmRefusal::NotOfSlot { .. } => Phrase::new(key!("assembly-refused-not-of-slot")),
            AsmRefusal::LooseRelation { .. } => Phrase::new(key!("assembly-refused-loose-relation")),
            AsmRefusal::DuplicateBody { .. } => Phrase::new(key!("assembly-refused-duplicate-body")),
        }
    }

    fn tone(&self) -> Tone {
        match self {
            AsmRefusal::OneBody { .. } | AsmRefusal::NotOfSlot { .. } | AsmRefusal::LooseRelation { .. } => {
                Tone::Refusal
            }
            AsmRefusal::UnknownBody { .. } | AsmRefusal::DuplicateBody { .. } => Tone::Error,
        }
    }
}
