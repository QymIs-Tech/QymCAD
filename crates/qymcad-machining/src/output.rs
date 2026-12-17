//! The program of an operation written for the controller of its setup: the path of the operation computed as the
//! preview and the view compute it ([`crate::path_view::path_of`]) and laid as the steps of a program - the tool,
//! the spindle, the moves, the spindle stopped - then written by the post as the text of one file, named by the
//! operation's place in its setup. The one job owned here: one operation, or every operation of a setup, made the bytes
//! of the files the person chooses where to write.

use qymcad_cam::{CamSection, OperationDraft, OperationId, PathOf, PathWork, SetupId, StepWords, StepsAround};
use qymcad_doc::Refusal;
use qymcad_math::{Box3, tol};
use qymcad_phrase::{Arg, DisplayName, Key, Notice, Phrase, Said, ShownWords, Tone, key};
use qymcad_post::{Job, MachineCheck, ProgramInfo, ProgramUnits, emit};
use qymcad_tool::{BenchFile, ShelfDoor};
use qymcad_toolpath::{Coolant, Program, ProgramWriter, Spindle, SpindleTurn, ToolChange};

use crate::kit::{KitAt, KitRead, kit_of};
use crate::named::{operation_name, worked_named};
use crate::section::told;
use crate::stage::nothing_worked;

/// The O-word the operations are numbered from: the operation at the place `n` of the plan (from 1) is written as
/// program `FIRST_PROGRAM + n`, the first as 1001 - clear of the numbers a controller keeps for its own (below 1000
/// on many).
const FIRST_PROGRAM: u32 = 1000;

/// Why an operation is not written, beyond what its path, its kit, the post and the toolpath say.
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum OutputSaid {
    /// The operation is no longer in the machining.
    NoOperation,
    /// The operation is left out of the work.
    LeftOut,
    /// The setup has no operation to write.
    EmptySetup,
    /// Two cutters of the table have the number of the tool: the controller would change the wrong one in.
    NumberTwice {
        /// The number.
        number: u32,
    },
    /// An operation of the setup cuts an old copy of its part: written only when the person asks for that.
    OldCopy {
        /// What tells it.
        why: Phrase,
    },
    /// An operation of the setup is refused, so none of the setup is written.
    NotWritten {
        /// The operation, as its row of the plan names it.
        operation: Phrase,
        /// Why.
        why: Phrase,
    },
}

impl Said for OutputSaid {
    fn phrase(&self) -> Phrase {
        match self {
            OutputSaid::NoOperation => Phrase::new(key!("cam-write-no-operation")),
            OutputSaid::LeftOut => Phrase::new(key!("cam-write-left-out")),
            OutputSaid::EmptySetup => Phrase::new(key!("cam-setup-no-operations")),
            OutputSaid::NumberTwice { number } => {
                Phrase::new(key!("cam-write-number-twice")).with("number", Arg::count(*number))
            }
            OutputSaid::OldCopy { why } => {
                Phrase::new(key!("cam-write-old-copy")).with("why", Arg::Phrase(Box::new(why.clone())))
            }
            OutputSaid::NotWritten { operation, why } => Phrase::new(key!("cam-setup-not-written"))
                .with("operation", Arg::Phrase(Box::new(operation.clone())))
                .with("why", Arg::Phrase(Box::new(why.clone()))),
        }
    }

    fn tone(&self) -> Tone {
        match self {
            OutputSaid::NoOperation
            | OutputSaid::LeftOut
            | OutputSaid::EmptySetup
            | OutputSaid::NumberTwice { .. }
            | OutputSaid::OldCopy { .. }
            | OutputSaid::NotWritten { .. } => Tone::Refusal,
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

/// The note `key` holding the words of a manual step, as a program says it.
fn by_hand(key: Key, words: &StepWords) -> DisplayName {
    DisplayName::Made(Phrase::new(key).with("words", Arg::Text(words.as_str().to_owned())))
}

/// The work of `path` written into `writer` between the spindle on and off: its moves or its cycles under `coolant`,
/// which is turned off after them.
///
/// # Errors
///
/// A step of the program it refuses.
fn work_in(writer: &mut ProgramWriter, coolant: Coolant, path: &PathOf) -> Result<(), Refusal> {
    if coolant != Coolant::Off {
        writer.coolant(coolant);
    }
    match &path.work {
        PathWork::Moves(toolpath) => writer.toolpath(toolpath).map_err(|refusal| told(&refusal))?,
        PathWork::Cycles(drilled) => {
            for cycle in &drilled.cycles {
                writer.drill(cycle.clone(), drilled.feeds).map_err(|refusal| told(&refusal))?;
            }
        }
    }
    if coolant != Coolant::Off {
        writer.coolant(Coolant::Off);
    }
    Ok(())
}

/// THE PROGRAM OF `op` along its path: what is done by hand before it, its tool changed in, the spindle on at its
/// speed, the coolant it asks, the moves, the coolant and the spindle off, what is done by hand after the last
/// operation of a setup.
///
/// # Errors
///
/// A value the toolpath does not take, a step of the program it refuses.
fn program_of(op: &OperationDraft, path: &PathOf, steps: &StepsAround) -> Result<Program, Refusal> {
    let values = op.kind.tool(&op.tool).map_err(|refusal| told(&refusal))?;
    // the tool said by its one name: its own, else its kind, diameter and flutes
    let about = qymcad_tooling::shown_tool(&op.tool.record);
    let mut writer = ProgramWriter::new();
    for words in &steps.before {
        writer.note(by_hand(key!("cam-before-this"), words));
    }
    writer.tool_change(ToolChange { number: values.number, about, diameter: values.diameter });
    let spindle = Spindle::On { speed: values.spindle, turn: SpindleTurn::Clockwise };
    writer.spindle(spindle).map_err(|refusal| told(&refusal))?;
    work_in(&mut writer, op.coolant, path)?;
    writer.spindle(Spindle::Off).map_err(|refusal| told(&refusal))?;
    for words in &steps.after {
        writer.note(by_hand(key!("cam-after-this"), words));
    }
    Ok(writer.finish())
}

/// `program` along `path` held against the machine of `kit`, when the setup names one.
///
/// # Errors
///
/// What the machine cannot run.
fn fits_machine(kit: &KitRead, program: &Program, path: &PathOf) -> Result<(), Refusal> {
    let Some(machine) = &kit.machine else { return Ok(()) };
    // the box of the path as the view draws it, cycles spelt out, in the frame of the setup
    let reach = Box3::of_points(path.drawn(tol::SAG_MAX).into_iter().flat_map(|run| run.points));
    machine.refused(&MachineCheck { program, reach }).map_or(Ok(()), |refusal| Err(told(&refusal)))
}

/// What the file of an operation is made from: its path, the machine and the controller it is written for, the words
/// its names are said in.
#[derive(Clone, Copy)]
pub(crate) struct FileFrom<'a> {
    /// The path of the operation.
    pub(crate) path: &'a PathOf,
    /// The machine and the controller.
    pub(crate) kit: &'a KitRead,
    /// The words of the program.
    pub(crate) words: &'a dyn ShownWords,
}

/// THE FILE OF THE OPERATION `operation` of `section` along its path, for the machine and the controller given: laid as
/// a program ([`program_of`]), offered as `NN_<its name>`, `NN` its place in its setup, with the controller's
/// extension; held against the machine first, when there is one. The one making of a file of an operation: the file
/// written and the sample shown for a controller being edited are the same bytes.
///
/// # Errors
///
/// The operation is gone, two cutters have the number of its tool, a value or a step the toolpath or the post refuses,
/// a program that does not fit the machine.
pub(crate) fn file_from(
    section: &CamSection,
    operation: OperationId,
    from: FileFrom<'_>,
) -> Result<BenchFile, Refusal> {
    let gone = || told(&OutputSaid::NoOperation);
    let place = section.operations().position(|entry| entry.id == operation).ok_or_else(gone)?;
    let held = section.operation(operation).ok_or_else(gone)?;
    let in_setup = section.operations_of(held.setup).position(|entry| entry.id == operation).ok_or_else(gone)?;
    let op = crate::path_view::held_draft(held, section)?;
    if section.number_shared(held.tool).is_some() {
        return Err(told(&OutputSaid::NumberTwice { number: op.tool.number }));
    }
    let setup = section.setup(op.setup).ok_or_else(gone)?;
    let program = program_of(&op, from.path, &section.steps_around(operation))?;
    let name = DisplayName::Made(operation_name(place, held));
    let number = qymcad_value::count32(place + 1);
    let info = ProgramInfo {
        name: name.clone(),
        number: FIRST_PROGRAM.saturating_add(number),
        units: ProgramUnits::Millimetres,
        offset: setup.offset,
    };
    fits_machine(from.kit, &program, from.path)?;
    let code = emit(Job { program: &program, info: &info, names: from.words }, &from.kit.controller)
        .map_err(|refusal| told(&refusal))?;
    let stem = qymcad_home::safe_file_stem(&format!("{:02}_{}", in_setup + 1, from.words.name(&name)));
    Ok(BenchFile {
        stem,
        extension: code.extension().to_owned(),
        kind: key!("cam-gcode-file"),
        bytes: code.text().as_bytes().to_vec(),
    })
}

/// THE FILE OF THE OPERATION `operation` of `section` as it is written: its path computed, for the machine and the
/// controller of its setup ([`kit_of`]), made by [`file_from`].
///
/// # Errors
///
/// The operation or its kit is gone, its path refused, what [`file_from`] refuses.
pub(crate) fn file_of(
    section: &CamSection,
    operation: OperationId,
    writing: Writing<'_>,
) -> Result<BenchFile, Refusal> {
    let gone = || told(&OutputSaid::NoOperation);
    let op = crate::path_view::held_draft(section.operation(operation).ok_or_else(gone)?, section)?;
    if section.worked().all(|entry| entry.id != operation) {
        return Err(told(&OutputSaid::LeftOut));
    }
    let path = crate::path_view::path_of(&op, section)?;
    let setup = section.setup(op.setup).ok_or_else(gone)?;
    let kit = kit_of(&setup.kit, KitAt { setup: op.setup, sides: writing.sides, shelves: writing.shelves })?;
    file_from(section, operation, FileFrom { path: &path, kit: &kit, words: writing.words })
}

/// THE FILES OF EVERY OPERATION WORKED OF `setup`, each as [`file_of`] makes it, in the order they are cut: all of them
/// or none is made, so no program of a setup is written while one of them is refused.
///
/// # Errors
///
/// The setup has no operation; the first operation refused, named, with why.
pub(crate) fn files_of(section: &CamSection, setup: SetupId, writing: Writing<'_>) -> Result<Vec<BenchFile>, Refusal> {
    let mut files = Vec::new();
    for named in worked_named(section, setup) {
        files.push(file_of(section, named.entry.id, writing).map_err(|refusal| {
            told(&OutputSaid::NotWritten { operation: named.name, why: Notice::of(&refusal).phrase })
        })?);
    }
    if files.is_empty() {
        return Err(nothing_worked(section, setup).unwrap_or_else(|| told(&OutputSaid::EmptySetup)));
    }
    Ok(files)
}
