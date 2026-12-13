//! The program of an operation written for the controller of its setup: the path of the operation computed as the
//! preview and the view compute it ([`crate::path_view::path_of`]) and laid as the steps of a program - the tool,
//! the spindle, the moves, the spindle stopped - then written by the post as the text of one file, named by the
//! operation's place in the plan. The one job owned here: one operation made the bytes of one file the person chooses
//! where to write.

use qymcad_cam::{CamSection, OperationId, PathWork};
use qymcad_doc::Refusal;
use qymcad_math::{Box3, tol};
use qymcad_phrase::{DisplayName, Phrase, Said, ShownWords, Tone, key};
use qymcad_post::{Job, MachineCheck, ProgramInfo, ProgramUnits, emit};
use qymcad_tool::{BenchFile, ShelfDoor};
use qymcad_toolpath::{ProgramWriter, Spindle, SpindleTurn, ToolChange};

use crate::kit::{KitAt, kit_of};
use crate::named::{OperationSort, record_name};
use crate::section::told;

/// The O-word the operations are numbered from: the operation at the place `n` of the plan (from 1) is written as
/// program `FIRST_PROGRAM + n`, the first as 1001 - clear of the numbers a controller keeps for its own (below 1000
/// on many).
const FIRST_PROGRAM: u32 = 1000;

/// Why an operation is not written, beyond what its path, its kit, the post and the toolpath say.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum OutputSaid {
    /// The operation is no longer in the machining.
    NoOperation,
}

impl Said for OutputSaid {
    fn phrase(&self) -> Phrase {
        match self {
            OutputSaid::NoOperation => Phrase::new(key!("cam-no-operation-picked")),
        }
    }

    fn tone(&self) -> Tone {
        match self {
            OutputSaid::NoOperation => Tone::Refusal,
        }
    }
}

/// What a program is written with: the words its names are said in, the section that keeps the copies of the machines
/// of its setups, and the shelf the controller of a setup of no machine is read from.
#[derive(Clone, Copy)]
pub(crate) struct Writing<'a> {
    /// The words of the program.
    pub(crate) words: &'a dyn ShownWords,
    /// The section of the document: the side files of the copies.
    pub(crate) sides: Option<&'a qymcad_doc::Section>,
    /// The person's shelf: the controllers, built in and their own.
    pub(crate) shelves: &'a dyn ShelfDoor,
}

/// THE FILE OF THE OPERATION `operation` of `section`: its path computed, laid as a program - its cutter changed in,
/// the spindle on at its speed, the moves, the spindle off - written for the controller of its setup as the shelf
/// holds it, offered as `NN_<its name>` with the controller's extension, its names said in the words of `writing`;
/// held against the machine of its setup first, when the setup names one.
///
/// # Errors
///
/// The operation or its kit is gone, its path refused, a value or a step the toolpath or the post refuses, a program
/// that does not fit the machine.
pub(crate) fn file_of(
    section: &CamSection,
    operation: OperationId,
    writing: Writing<'_>,
) -> Result<BenchFile, Refusal> {
    let words = writing.words;
    let gone = || told(&OutputSaid::NoOperation);
    let place = section.operations().position(|entry| entry.id == operation).ok_or_else(gone)?;
    let held = section.operation(operation).ok_or_else(gone)?;
    let op = crate::path_view::held_draft(held, section)?;
    let path = crate::path_view::path_of(&op, section)?;
    let setup = section.setup(op.setup).ok_or_else(gone)?;
    let values = op.kind.tool(&op.tool).map_err(|refusal| told(&refusal))?;
    let diameter = values.diameter;
    // the tool said by its one name: its own, else its kind, diameter and flutes
    let about = qymcad_tooling::shown_tool(&op.tool.record);
    let mut writer = ProgramWriter::new();
    writer.tool_change(ToolChange { number: values.number, about, diameter });
    let spindle = Spindle::On { speed: values.spindle, turn: SpindleTurn::Clockwise };
    writer.spindle(spindle).map_err(|refusal| told(&refusal))?;
    match &path.work {
        PathWork::Moves(toolpath) => writer.toolpath(toolpath).map_err(|refusal| told(&refusal))?,
        PathWork::Cycles(drilled) => {
            for cycle in &drilled.cycles {
                writer.drill(cycle.clone(), drilled.feeds).map_err(|refusal| told(&refusal))?;
            }
        }
    }
    writer.spindle(Spindle::Off).map_err(|refusal| told(&refusal))?;
    let program = writer.finish();
    let name = DisplayName::Made(record_name::<OperationId>(place, OperationSort::of(&op.kind)));
    let number = qymcad_value::count32(place + 1);
    let info = ProgramInfo {
        name: name.clone(),
        number: FIRST_PROGRAM.saturating_add(number),
        units: ProgramUnits::Millimetres,
        offset: setup.offset,
    };
    let kit = kit_of(&setup.kit, KitAt { setup: op.setup, sides: writing.sides, shelves: writing.shelves })?;
    if let Some(machine) = &kit.machine {
        // the box of the path as the view draws it, cycles spelt out, in the frame of the setup
        let reach = Box3::of_points(path.drawn(tol::SAG_MAX).into_iter().flat_map(|run| run.points));
        if let Some(refusal) = machine.refused(&MachineCheck { program: &program, reach }) {
            return Err(told(&refusal));
        }
    }
    let code = emit(Job { program: &program, info: &info, names: words }, &kit.controller)
        .map_err(|refusal| told(&refusal))?;
    let stem = qymcad_home::safe_file_stem(&format!("{number:02}_{}", words.name(&name)));
    Ok(BenchFile {
        stem,
        extension: code.extension().to_owned(),
        kind: key!("cam-gcode-file"),
        bytes: code.text().as_bytes().to_vec(),
    })
}
