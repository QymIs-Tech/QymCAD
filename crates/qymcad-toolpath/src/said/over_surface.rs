//! What the strategies over a surface say as they refuse: the waterline, the pencil, the rows, the drawing and the
//! roughing by layers. The one job owned here.

use qymcad_math::Length;
use qymcad_phrase::{Arg, Phrase, Said, Tone, key};

use super::of;
use crate::{ParallelRefusal, PencilRefusal, ProjectRefusal, RoughRefusal, WaterlineRefusal};

/// The refusal of a part that stands in the way of the rapids over it.
fn over_retract(part: f64, feed: Length) -> Phrase {
    of(key!("toolpath-part-over-retract"), "part", Length::mm(part)).with("feed", Arg::length(feed.mm))
}

impl Said for WaterlineRefusal {
    fn phrase(&self) -> Phrase {
        match *self {
            WaterlineRefusal::Input(cause) => cause.phrase(),
            WaterlineRefusal::Stopped => Phrase::new(key!("toolpath-stopped")),
            WaterlineRefusal::Surface(cause) => cause.phrase(),
            WaterlineRefusal::NothingSteep { slopes } => Phrase::new(key!("toolpath-waterline-nothing-steep"))
                .with("from", Arg::Angle(slopes.from().to_degrees()))
                .with("to", Arg::Angle(slopes.to().to_degrees())),
            WaterlineRefusal::PieceNotLaid => Phrase::new(key!("toolpath-waterline-piece-not-laid")),
            WaterlineRefusal::PartOverRetract { part, feed } => over_retract(part, Length::mm(feed)),
            WaterlineRefusal::Move(cause) => cause.phrase(),
        }
    }

    fn tone(&self) -> Tone {
        match self {
            WaterlineRefusal::NothingSteep { .. }
            | WaterlineRefusal::PartOverRetract { .. }
            | WaterlineRefusal::Stopped => Tone::Refusal,
            WaterlineRefusal::PieceNotLaid => Tone::Error,
            WaterlineRefusal::Input(cause) => cause.tone(),
            WaterlineRefusal::Surface(cause) => cause.tone(),
            WaterlineRefusal::Move(cause) => cause.tone(),
        }
    }
}

impl Said for PencilRefusal {
    fn phrase(&self) -> Phrase {
        match *self {
            PencilRefusal::Input(cause) => cause.phrase(),
            PencilRefusal::Stopped => Phrase::new(key!("toolpath-stopped")),
            PencilRefusal::Surface(cause) => cause.phrase(),
            PencilRefusal::NoJoint { .. } => Phrase::new(key!("toolpath-pencil-no-joint")),
            PencilRefusal::PartOverRetract { part, feed } => over_retract(part, Length::mm(feed)),
            PencilRefusal::Move(cause) => cause.phrase(),
        }
    }

    fn tone(&self) -> Tone {
        match self {
            PencilRefusal::NoJoint { .. } | PencilRefusal::PartOverRetract { .. } | PencilRefusal::Stopped => {
                Tone::Refusal
            }
            PencilRefusal::Input(cause) => cause.tone(),
            PencilRefusal::Surface(cause) => cause.tone(),
            PencilRefusal::Move(cause) => cause.tone(),
        }
    }
}

impl Said for ParallelRefusal {
    fn phrase(&self) -> Phrase {
        match self {
            ParallelRefusal::NothingToCut => Phrase::new(key!("toolpath-parallel-nothing")),
            ParallelRefusal::TooManyRows { most } => {
                Phrase::new(key!("toolpath-parallel-too-many-rows")).with("most", Arg::count(*most))
            }
            ParallelRefusal::PartOverRetract { part, feed } => over_retract(*part, Length::mm(*feed)),
            ParallelRefusal::Surface(cause) => cause.phrase(),
            ParallelRefusal::Input(cause) => cause.phrase(),
            ParallelRefusal::Stopped => Phrase::new(key!("toolpath-stopped")),
            ParallelRefusal::Move(cause) => cause.phrase(),
        }
    }

    fn tone(&self) -> Tone {
        match self {
            ParallelRefusal::NothingToCut
            | ParallelRefusal::TooManyRows { .. }
            | ParallelRefusal::Stopped
            | ParallelRefusal::PartOverRetract { .. } => Tone::Refusal,
            ParallelRefusal::Surface(cause) => cause.tone(),
            ParallelRefusal::Input(cause) => cause.tone(),
            ParallelRefusal::Move(cause) => cause.tone(),
        }
    }
}

impl Said for ProjectRefusal {
    fn phrase(&self) -> Phrase {
        match self {
            ProjectRefusal::NoChains => Phrase::new(key!("toolpath-profile-no-chains")),
            ProjectRefusal::OffPart => Phrase::new(key!("toolpath-project-off-part")),
            ProjectRefusal::PartOverRetract { part, feed } => over_retract(*part, Length::mm(*feed)),
            ProjectRefusal::Surface(cause) => cause.phrase(),
            ProjectRefusal::Input(cause) => cause.phrase(),
            ProjectRefusal::Stopped => Phrase::new(key!("toolpath-stopped")),
            ProjectRefusal::Move(cause) => cause.phrase(),
        }
    }

    fn tone(&self) -> Tone {
        match self {
            ProjectRefusal::NoChains
            | ProjectRefusal::OffPart
            | ProjectRefusal::Stopped
            | ProjectRefusal::PartOverRetract { .. } => Tone::Refusal,
            ProjectRefusal::Surface(cause) => cause.tone(),
            ProjectRefusal::Input(cause) => cause.tone(),
            ProjectRefusal::Move(cause) => cause.tone(),
        }
    }
}

impl Said for RoughRefusal {
    fn phrase(&self) -> Phrase {
        match *self {
            RoughRefusal::Stopped => Phrase::new(key!("toolpath-stopped")),
            RoughRefusal::NothingToCut => Phrase::new(key!("toolpath-rough-nothing-to-cut")),
            RoughRefusal::NotReached { diameter } => of(key!("toolpath-rough-not-reached"), "diameter", diameter),
            RoughRefusal::FineStepPastStep { fine, step } => Phrase::new(key!("toolpath-rough-fine-step-past-step"))
                .with("fine", Arg::length(fine.mm))
                .with("step", Arg::length(step.mm)),
            RoughRefusal::TooManyLevels { most } => {
                Phrase::new(key!("toolpath-rough-too-many-levels")).with("most", Arg::count(most))
            }
            RoughRefusal::StepoverLeavesRidges { stepover, most } => {
                of(key!("toolpath-rough-stepover-leaves-ridges"), "stepover", stepover)
                    .with("most", Arg::length(most.mm))
            }
            RoughRefusal::PartOverRetract { part, feed } => over_retract(part, Length::mm(feed)),
            RoughRefusal::Surface(cause) => cause.phrase(),
            RoughRefusal::Pocket(cause) => cause.phrase(),
            RoughRefusal::Input(cause) => cause.phrase(),
            RoughRefusal::Move(cause) => cause.phrase(),
        }
    }

    fn tone(&self) -> Tone {
        match self {
            RoughRefusal::NothingToCut
            | RoughRefusal::NotReached { .. }
            | RoughRefusal::FineStepPastStep { .. }
            | RoughRefusal::TooManyLevels { .. }
            | RoughRefusal::Stopped
            | RoughRefusal::PartOverRetract { .. }
            | RoughRefusal::StepoverLeavesRidges { .. } => Tone::Refusal,
            RoughRefusal::Surface(cause) => cause.tone(),
            RoughRefusal::Pocket(cause) => cause.tone(),
            RoughRefusal::Input(cause) => cause.tone(),
            RoughRefusal::Move(cause) => cause.tone(),
        }
    }
}
