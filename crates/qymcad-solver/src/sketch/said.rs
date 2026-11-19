//! What the verdicts and refusals of the sketch solver say to the person.

use qymcad_phrase::{Arg, Phrase, Said, Tone, key};

use super::{PartFailure, SketchRefusal, SolveVerdict};

impl Said for SolveVerdict {
    fn phrase(&self) -> Phrase {
        match *self {
            SolveVerdict::Solved => Phrase::new(key!("sketch-solved")),
            SolveVerdict::NotSolved { residual } => {
                Phrase::new(key!("sketch-not-solved")).with("residual", Arg::length(residual))
            }
            SolveVerdict::OutOfTime { parts_left } => {
                Phrase::new(key!("sketch-out-of-time")).with("count", Arg::count(parts_left))
            }
            SolveVerdict::PartFailed { failure, .. } => failure.phrase(),
        }
    }

    fn tone(&self) -> Tone {
        match self {
            SolveVerdict::Solved => Tone::Done,
            SolveVerdict::NotSolved { .. } | SolveVerdict::OutOfTime { .. } => Tone::Warning,
            SolveVerdict::PartFailed { .. } => Tone::Error,
        }
    }
}

impl Said for PartFailure {
    fn phrase(&self) -> Phrase {
        match self {
            PartFailure::NotFinite => Phrase::new(key!("sketch-part-not-finite")),
            PartFailure::RadiusNotPositive => Phrase::new(key!("sketch-part-radius-not-positive")),
            PartFailure::Unwound => Phrase::new(key!("sketch-part-unwound")),
        }
    }

    fn tone(&self) -> Tone {
        match self {
            PartFailure::RadiusNotPositive => Tone::Refusal,
            PartFailure::NotFinite | PartFailure::Unwound => Tone::Error,
        }
    }
}

impl Said for SketchRefusal {
    fn phrase(&self) -> Phrase {
        match self {
            SketchRefusal::UnknownPoint { .. } => Phrase::new(key!("sketch-refused-unknown-point")),
            SketchRefusal::NoRadius { .. } => Phrase::new(key!("sketch-refused-no-radius")),
            SketchRefusal::UnreadableSpline { .. } => Phrase::new(key!("sketch-refused-unreadable-spline")),
            SketchRefusal::DuplicatePoint { .. } => Phrase::new(key!("sketch-refused-duplicate-point")),
            SketchRefusal::DuplicateRadius { .. } => Phrase::new(key!("sketch-refused-duplicate-radius")),
            SketchRefusal::RadiusWithoutPoint { .. } => Phrase::new(key!("sketch-refused-radius-without-point")),
            SketchRefusal::PointNotFinite { .. } => Phrase::new(key!("sketch-refused-point-not-finite")),
        }
    }

    fn tone(&self) -> Tone {
        match self {
            SketchRefusal::UnknownPoint { .. }
            | SketchRefusal::NoRadius { .. }
            | SketchRefusal::UnreadableSpline { .. }
            | SketchRefusal::DuplicatePoint { .. }
            | SketchRefusal::DuplicateRadius { .. }
            | SketchRefusal::RadiusWithoutPoint { .. }
            | SketchRefusal::PointNotFinite { .. } => Tone::Error,
        }
    }
}
