//! The program of an operation written for the controller of its setup: the path of the operation computed as the
//! preview and the view compute it ([`crate::path_view::path_of`]) and laid as the steps of a program - the tool,
//! the spindle, the moves, the spindle stopped - then written by the post as the text of one file, named by the
//! operation's place in the plan. The one job owned here: one operation made the bytes of one file the person chooses
//! where to write.

use qymcad_cam::{CamSection, OperationId, PathWork, ToolShape};
use qymcad_doc::Refusal;
use qymcad_home::Resource as _;
use qymcad_phrase::{Arg, DisplayName, Phrase, Said, ShownWords, Tone, key};
use qymcad_post::{Controller, Job, ProgramInfo, ProgramUnits, emit};
use qymcad_tool::{BenchFile, ShelfDoor};
use qymcad_toolpath::{ProgramWriter, Spindle, SpindleTurn, ToolChange};

use crate::named::{OperationSort, record_name};
use crate::section::told;

/// The O-word the operations are numbered from: the operation at the place `n` of the plan (from 1) is written as
/// program `FIRST_PROGRAM + n`, the first as 1001 - clear of the numbers a controller keeps for its own (below 1000
/// on many).
const FIRST_PROGRAM: u32 = 1000;

/// Why an operation is not written, beyond what its path, the post and the toolpath say.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum OutputSaid {
    /// The operation is no longer in the machining.
    NoOperation,
    /// No controller the program knows has the id its setup names.
    NoController,
}

impl Said for OutputSaid {
    fn phrase(&self) -> Phrase {
        match self {
            OutputSaid::NoOperation => Phrase::new(key!("cam-no-operation-picked")),
            OutputSaid::NoController => Phrase::new(key!("cam-no-controller")),
        }
    }

    fn tone(&self) -> Tone {
        match self {
            OutputSaid::NoOperation | OutputSaid::NoController => Tone::Refusal,
        }
    }
}

/// What a program is written with: the words its names are said in, and the shelf its controller is read from.
#[derive(Clone, Copy)]
pub(crate) struct Writing<'a> {
    /// The words of the program.
    pub(crate) words: &'a dyn ShownWords,
    /// The person's shelf: the controllers, built in and their own.
    pub(crate) shelves: &'a dyn ShelfDoor,
}

/// THE CONTROLLER OF THE ID `id` on the shelf, read by the one reader of its kind; `None` for an id no controller of
/// the shelf has.
fn controller_of(shelves: &dyn ShelfDoor, id: &qymcad_home::ResourceId) -> Option<Controller> {
    let item = shelves.items(qymcad_home::ResourceKind::Controller).iter().find(|item| item.id == *id)?;
    Controller::read(item.bytes.clone()).ok()
}

/// THE FILE OF THE OPERATION `operation` of `section`: its path computed, laid as a program - its cutter changed in,
/// the spindle on at its speed, the moves, the spindle off - written for the controller of its setup as the shelf
/// holds it, offered as `NN_<its name>` with the controller's extension, its names said in the words of `writing`.
///
/// # Errors
///
/// The operation or its controller is gone, its path refused, a value or a step the toolpath or the post refuses.
pub(crate) fn file_of(
    section: &CamSection,
    operation: OperationId,
    writing: Writing<'_>,
) -> Result<BenchFile, Refusal> {
    let words = writing.words;
    let gone = || told(&OutputSaid::NoOperation);
    let place = section.operations().position(|entry| entry.id == operation).ok_or_else(gone)?;
    let op = section.operation(operation).ok_or_else(gone)?;
    let path = crate::path_view::path_of(op, section)?;
    let setup = section.setup(op.setup).ok_or_else(gone)?;
    let values = op.kind.tool().map_err(|refusal| told(&refusal))?;
    let diameter = values.diameter;
    let size = Arg::length_digits(diameter.length().mm);
    let named = match values.shape {
        ToolShape::FlatEndMill => key!("cam-tool-flat-end-mill"),
        ToolShape::TwistDrill => key!("cam-tool-drill"),
    };
    let about = Phrase::new(named).with("diameter", size);
    let mut writer = ProgramWriter::new();
    writer.tool_change(ToolChange { number: values.number, about: DisplayName::Made(about), diameter });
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
    let controller =
        controller_of(writing.shelves, &setup.controller).ok_or_else(|| told(&OutputSaid::NoController))?;
    let code =
        emit(Job { program: &program, info: &info, names: words }, &controller).map_err(|refusal| told(&refusal))?;
    let stem = qymcad_home::safe_file_stem(&format!("{number:02}_{}", words.name(&name)));
    Ok(BenchFile {
        stem,
        extension: code.extension().to_owned(),
        kind: key!("cam-gcode-file"),
        bytes: code.text().as_bytes().to_vec(),
    })
}
