//! HOW FAR THE WORK OF THE MACHINING HAS COME: nothing brought in, a part brought in, a setup made, an operation added.
//! The one job owned here: the stage of a section, and why a command is too early at it - for its button, its run and
//! the plan that leads the person on ([`crate::lead`]) alike.

use qymcad_cam::{CamSection, SetupId};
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

/// Why a command finds nothing to work on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum StageSaid {
    /// No part is brought in.
    NoPart,
    /// Every operation of the setup is left out.
    NothingWorked,
    /// No one row of the plan the command works on is selected.
    NotPicked,
}

impl Said for StageSaid {
    fn phrase(&self) -> Phrase {
        match self {
            StageSaid::NoPart => Phrase::new(key!("cam-lack-part")),
            StageSaid::NothingWorked => Phrase::new(key!("cam-nothing-worked")),
            StageSaid::NotPicked => Phrase::new(key!("cam-no-row-picked")),
        }
    }

    fn tone(&self) -> Tone {
        match self {
            StageSaid::NoPart | StageSaid::NothingWorked | StageSaid::NotPicked => Tone::Refusal,
        }
    }
}

/// Why nothing of the setup `setup` is cut when every operation of it is left out; `None` for a setup with one worked
/// or with none at all, whose caller says what to add.
pub(crate) fn nothing_worked(section: &CamSection, setup: SetupId) -> Option<Refusal> {
    let all_left = section.worked_in(setup).next().is_none() && section.operations_of(setup).next().is_some();
    all_left.then(|| told(&StageSaid::NothingWorked))
}

/// WHY THE COMMAND `command` IS TOO EARLY over `section`, in the words its tool refuses with; `None` when it may run. A
/// command not named here works on a part in a setup, as every operation does. "Write programs" writes the active
/// setup, so it waits for an operation there; "Simulate" runs on a setup with none: in hand it says what to do.
pub(crate) fn early(command: &str, section: &CamSection) -> Option<Refusal> {
    let stage = Stage::of(section);
    let active = section.active_setup().map(|active| active.id);
    let empty = || active.is_none_or(|active| section.worked_in(active).next().is_none());
    let no_setup = stage < Stage::SetUp;
    let lacks: &dyn Said = match command {
        crate::import_window::BRING_IN | crate::KITS | crate::machine_tool::TOOL => return None,
        _ if stage == Stage::Empty => &StageSaid::NoPart,
        crate::setup_tool::TOOL => return None,
        crate::manual_tool::TOOL if no_setup => &ManualSaid::NoSetup,
        crate::simulate_tool::TOOL if no_setup => &SimulateSaid::NoSetup,
        _ if no_setup => &SetupChoiceSaid::NoSetup,
        crate::WRITE if empty() => {
            let left = active.and_then(|active| nothing_worked(section, active));
            return Some(left.unwrap_or_else(|| told(&OutputSaid::EmptySetup)));
        }
        _ => return None,
    };
    Some(told(lacks))
}
