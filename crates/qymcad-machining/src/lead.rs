//! THE PLAN THAT LEADS: while no operation stands in it, the plan of work shows the way from a part to a program - what
//! is done marked, the next step as its buttons, the steps after it in words; with operations, the two buttons every
//! change is followed by. The one job owned here: those rows by the stage of the work ([`Stage`]); a button runs the
//! command of the bar.

use qymcad_cam::CamSection;
use qymcad_phrase::{Notice, Phrase, Tone, key};
use qymcad_tool::kit::builtin;
use qymcad_tool::{ButtonDoes, ButtonRow, ButtonsRow, CommandId, IconRef, UiRow, WorkbenchId};

use crate::command::CommandHead;
use crate::stage::{Stage, early};

/// The commands of the step the work over `section` stands at that may run: "Write programs" waits for an operation in
/// the active setup.
fn next(section: &CamSection) -> Vec<CommandHead> {
    let mut heads = match Stage::of(section) {
        Stage::Empty => vec![crate::import_window::HEAD],
        Stage::BroughtIn => vec![crate::setup_tool::HEAD],
        Stage::SetUp => vec![
            crate::cut_tool::FACE_HEAD,
            crate::cut_tool::CONTOUR_HEAD,
            crate::cut_tool::POCKET_HEAD,
            crate::cut_tool::SLOT_HEAD,
            crate::engrave_tool::HEAD,
            crate::engrave_tool::V_CARVE_HEAD,
            crate::chamfer_tool::HEAD,
            crate::drill_tool::HEAD,
            crate::find_tool::HEAD,
        ],
        Stage::Planned => vec![crate::simulate_tool::HEAD, crate::WRITE_HEAD],
    };
    heads.retain(|head| early(head.code, section).is_none());
    heads
}

/// The buttons of the commands `heads` of `bench` on one line.
fn buttons(heads: Vec<CommandHead>, bench: &WorkbenchId) -> UiRow {
    let button = |head: CommandHead| {
        let command = qymcad_value::Code::new(head.code).ok()?;
        Some(ButtonRow {
            word: builtin(head.word),
            icon: Some(IconRef::Builtin(head.icon)),
            does: ButtonDoes::Command(CommandId { bench: bench.clone(), command }),
            hint: None,
            can: qymcad_tool::ButtonCan::Pressable,
        })
    };
    UiRow::Buttons(ButtonsRow { buttons: heads.into_iter().filter_map(button).collect() })
}

/// THE FIRST STEP OF ALL, while no machine was ever chosen: the word of it and its button.
pub(crate) fn machine(bench: &WorkbenchId) -> Vec<UiRow> {
    let words = UiRow::Note(Phrase::new(key!("cam-lead-machine")));
    vec![words, buttons(vec![crate::machine_tool::HEAD], bench)]
}

/// THE ROWS THAT LEAD ON over `section`: what is done, the step now with its buttons, what comes after.
pub(crate) fn rows(section: &CamSection, bench: &WorkbenchId) -> Vec<UiRow> {
    let stage = Stage::of(section);
    let done = |word| UiRow::Say(Notice { tone: Tone::Done, phrase: Phrase::new(word) });
    let words = |word| UiRow::Note(Phrase::new(word));
    let mut rows = Vec::new();
    if stage == Stage::Empty {
        rows.push(words(key!("cam-plan-no-parts")));
    } else if stage < Stage::Planned {
        rows.push(done(key!("cam-lead-brought")));
    }
    if stage == Stage::SetUp {
        rows.push(done(key!("cam-lead-set-up")));
    }
    if stage == Stage::Planned {
        rows.push(buttons(next(section), bench));
        return rows;
    }
    // the steps after the first: the one the work stands at over its buttons, the later ones under them
    let mut later = [
        key!("cam-lead-next-setup"),
        key!("cam-lead-next-cut"),
        key!("cam-lead-next-check"),
        key!("cam-lead-next-write"),
    ]
    .into_iter();
    let now = match stage {
        Stage::Empty | Stage::Planned => None,
        Stage::BroughtIn => later.next(),
        Stage::SetUp => later.nth(1),
    };
    rows.extend(now.map(words));
    rows.push(buttons(next(section), bench));
    rows.extend(later.map(words));
    rows
}
