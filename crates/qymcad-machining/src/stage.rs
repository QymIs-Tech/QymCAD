//! HOW FAR THE WORK OF THE MACHINING HAS COME: nothing brought in, a part brought in, a setup made, an operation added.
//! The one job owned here: the stage of a section, and why a command is too early at it - for its button, its run and
//! the plan that leads the person on ([`crate::lead`]) alike.

use qymcad_cam::CamSection;
use qymcad_doc::Refusal;
use qymcad_phrase::{Phrase, Said, Tone, key};

use crate::manuals::ManualSaid;
use crate::op_setup::SetupChoiceSaid;
use crate::output::OutputSaid;
use crate::section::told;
use crate::simulate_tool::SimulateSaid;

/// How far the work has come, each stage holding what those before it ask.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum Stage {
    /// No part is brought in.
    Empty,
    /// A part is brought in, no setup made.
    BroughtIn,
    /// A setup is made, no operation added.
    SetUp,
    /// An operation stands in the plan.
    Planned,
}

impl Stage {
    /// The stage of `section`.
    pub(crate) fn of(section: &CamSection) -> Stage {
        if section.parts().next().is_none() {
            Stage::Empty
        } else if section.setups().next().is_none() {
            Stage::BroughtIn
        } else if section.operations().next().is_none() {
            Stage::SetUp
        } else {
            Stage::Planned
        }
    }
}

/// Why a command finds no part to work on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum StageSaid {
    /// No part is brought in.
    NoPart,
}

impl Said for StageSaid {
    fn phrase(&self) -> Phrase {
        match self {
            StageSaid::NoPart => Phrase::new(key!("cam-lack-part")),
        }
    }

    fn tone(&self) -> Tone {
        match self {
            StageSaid::NoPart => Tone::Refusal,
        }
    }
}

/// WHY THE COMMAND `command` IS TOO EARLY over `section`, in the words its tool refuses with; `None` when it may run. A
/// command not named here works on a part in a setup, as every operation does. "Write programs" writes the active
/// setup, so it waits for an operation there; "Simulate" runs on a setup with none: in hand it says what to do.
pub(crate) fn early(command: &str, section: &CamSection) -> Option<Refusal> {
    let stage = Stage::of(section);
    let empty = || section.active_setup().is_none_or(|active| section.operations_of(active.id).next().is_none());
    let no_setup = stage < Stage::SetUp;
    let lacks: &dyn Said = match command {
        crate::bring_in::TOOL | crate::KITS => return None,
        _ if stage == Stage::Empty => &StageSaid::NoPart,
        crate::setup_tool::TOOL => return None,
        crate::manual_tool::TOOL if no_setup => &ManualSaid::NoSetup,
        crate::simulate_tool::TOOL if no_setup => &SimulateSaid::NoSetup,
        _ if no_setup => &SetupChoiceSaid::NoSetup,
        crate::WRITE if empty() => &OutputSaid::EmptySetup,
        _ => return None,
    };
    Some(told(lacks))
}
