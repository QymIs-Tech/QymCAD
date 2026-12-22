//! The program of an operation written for the controller of its setup: the path of the operation computed as the
//! preview and the view compute it and laid as the steps of a program - the tool, the spindle, the moves, the spindle
//! stopped - then written by the post as the text of one file, named and numbered by its place in its program
//! ([`qymcad_cam::CamSection::program_plans`]). The one job owned here: the bytes of the file of one operation.

use qymcad_cam::{
    Before, CamSection, OperationDraft, OperationId, PathOf, PathWork, StepWords, StepsAround, ZeroHeight,
};
use qymcad_doc::Refusal;
use qymcad_math::{Box3, tol};
use qymcad_phrase::{Arg, DisplayName, Key, Phrase, Said, ShownWords, Tone, key};
use qymcad_post::{Job, MachineCheck, ProgramInfo, ProgramUnits, emit};
use qymcad_tool::BenchFile;
use qymcad_toolpath::{Coolant, Program, ProgramWriter, Spindle, ToolChange};

use crate::kit::KitRead;
use crate::named::operation_name;
use crate::section::told;

/// WHERE A FILE STANDS AMONG THE FILES OF ITS PROGRAM: its place, the `NN` of its name, and its O-number.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Numbered {
    /// Its place among the files of the program, from 0.
    pub(crate) place: usize,
    /// Its O-number.
    pub(crate) number: u32,
}

/// The place and the number of the file of `operation` in the first program of `section` that writes it; `None` for an
/// operation no program writes: left out, or gone.
pub(crate) fn numbered_of(section: &CamSection, operation: OperationId) -> Option<Numbered> {
    let file =
        section.program_plans().into_iter().flat_map(|plan| plan.files).find(|file| file.operation == operation)?;
    Some(Numbered { place: file.place, number: file.number? })
}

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
    /// Paths of the programs strike a clamp or a part: written only when the person asks for that.
    Clashes {
        /// The operations, as their rows of the plan name them.
        operations: Vec<Phrase>,
        /// What the first of them strikes, in words.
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
            OutputSaid::Clashes { operations, why } => Phrase::new(key!("cam-write-clashes"))
                .with(
                    "operations",
                    Arg::List(operations.iter().map(|name| Arg::Phrase(Box::new(name.clone()))).collect()),
                )
                .with("why", Arg::Phrase(Box::new(why.clone()))),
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
            | OutputSaid::Clashes { .. }
            | OutputSaid::NotWritten { .. } => Tone::Refusal,
        }
    }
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

/// What is said to the operator around the tool change of a program.
#[derive(Clone, Copy)]
struct Around<'a> {
    /// The steps done by hand around the operation.
    steps: &'a StepsAround,
    /// Where the tool is touched off for its Z zero.
    touch: ZeroHeight,
    /// How the machine changes a tool; `None` for a setup of no machine.
    change: Option<qymcad_post::ToolChange>,
}

impl Around<'_> {
    /// What the operator reads before the change of the tool `number`: the steps done by hand before the operation, a
    /// tool changed by hand to be touched off for its Z, on the faced floor where the setup asks it.
    fn notes(self, number: u32) -> Vec<DisplayName> {
        let mut notes: Vec<DisplayName> =
            self.steps.before.iter().map(|words| by_hand(key!("cam-before-this"), words)).collect();
        match self.change {
            Some(qymcad_post::ToolChange::ByHand) => {
                let phrase = Phrase::new(key!("cam-change-by-hand")).with("number", Arg::count(number));
                notes.push(DisplayName::Made(phrase));
            }
            Some(qymcad_post::ToolChange::Changer { .. }) | None => {}
        }
        match self.touch {
            ZeroHeight::OnFaced => notes.push(DisplayName::Made(Phrase::new(key!("cam-touch-on-faced")))),
            ZeroHeight::AsSet => {}
        }
        notes
    }
}

/// THE PROGRAM OF `op` along its path: what is done by hand before it and what the operator is told before the tool
/// change - a tool changed by hand touched off for its Z, on the faced floor where the setup asks it -, its tool
/// changed in, the spindle on at its speed, the coolant it asks, the moves, the coolant and the spindle off, what is
/// done by hand after the last operation of a setup. The words stand before the change: the pause of a change by hand
/// is where the operator reads them.
///
/// # Errors
///
/// A value the toolpath does not take, a step of the program it refuses.
fn program_of(op: &OperationDraft, path: &PathOf, around: Around<'_>) -> Result<Program, Refusal> {
    let values = op.kind.tool(&op.tool).map_err(|refusal| told(&refusal))?;
    // the tool said by its one name: its own, else its kind, diameter and flutes
    let about = qymcad_tooling::shown_tool(&op.tool.record);
    let mut writer = ProgramWriter::new();
    for note in around.notes(values.number.get()) {
        writer.note(note);
    }
    writer.tool_change(ToolChange { number: values.number, about, diameter: values.diameter });
    let spindle = Spindle::On { speed: values.spindle, turn: op.kind.spindle_turn(op.turn) };
    writer.spindle(spindle).map_err(|refusal| told(&refusal))?;
    work_in(&mut writer, op.coolant, path)?;
    writer.spindle(Spindle::Off).map_err(|refusal| told(&refusal))?;
    for words in &around.steps.after {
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

/// THE NAME OF THE FILE of the operation shown as `shown`, standing `place`-th in its program from 0, without its
/// extension: `NN_<its name>`.
pub(crate) fn file_stem(place: usize, shown: &str) -> qymcad_home::FileStem {
    qymcad_home::safe_file_stem(&format!("{:02}_{shown}", place + 1))
}

/// THE FILE OF THE OPERATION `operation` of `section` along its path, for the machine and the controller given: laid as
/// a program ([`program_of`]), offered as `NN_<its name>`, `NN` its place `at` in its program, numbered by `at`, with
/// the controller's extension; held against the machine first, when there is one. The one making of a file of an
/// operation: the file written and the sample shown for a controller being edited are the same bytes.
///
/// # Errors
///
/// The operation is gone, two cutters have the number of its tool, a value or a step the toolpath or the post refuses,
/// a program that does not fit the machine.
pub(crate) fn file_from(
    section: &CamSection,
    operation: OperationId,
    at: Numbered,
    from: FileFrom<'_>,
) -> Result<BenchFile, Refusal> {
    let gone = || told(&OutputSaid::NoOperation);
    let place = section.operations().position(|entry| entry.id == operation).ok_or_else(gone)?;
    let held = section.operation(operation).ok_or_else(gone)?;
    let op = crate::path_view::held_draft(held, section)?;
    if section.number_shared(held.tool).is_some() {
        return Err(told(&OutputSaid::NumberTwice { number: op.tool.number }));
    }
    let setup = section.setup(op.setup).ok_or_else(gone)?;
    let touch = section.touched_off(op.setup, Before::Op(operation)).map_err(|refusal| told(&refusal))?;
    let steps = section.steps_around(operation);
    let change = from.kit.machine.as_deref().map(qymcad_post::Machine::tool_change);
    let program = program_of(&op, from.path, Around { steps: &steps, touch, change })?;
    let name = DisplayName::Made(operation_name(place, held));
    let info =
        ProgramInfo { name: name.clone(), number: at.number, units: ProgramUnits::Millimetres, offset: setup.offset };
    fits_machine(from.kit, &program, from.path)?;
    let code = emit(Job { program: &program, info: &info, names: from.words }, &from.kit.controller)
        .map_err(|refusal| told(&refusal))?;
    let stem = file_stem(at.place, &from.words.name(&name));
    Ok(BenchFile {
        stem,
        extension: code.extension().to_owned(),
        kind: key!("cam-gcode-file"),
        bytes: code.text().as_bytes().to_vec(),
    })
}
