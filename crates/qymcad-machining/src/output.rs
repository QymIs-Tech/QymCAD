//! The program of an operation written for the controller of its setup: the path of the operation computed as the
//! preview and the view compute it ([`crate::contour_tool::path_of`]) and laid as the steps of a program - the tool,
//! the spindle, the moves, the spindle stopped - then written by the post as the text of one file, named by the
//! operation's place in the plan. The one job owned here: one operation made the bytes of one file the person chooses
//! where to write.

use qymcad_cam::{CamSection, OperationId, OperationKind};
use qymcad_doc::Refusal;
use qymcad_phrase::{Arg, DisplayName, Phrase, Said, ShownWords, Tone, key};
use qymcad_post::{Job, ProgramInfo, ProgramUnits, built_in_controller, emit};
use qymcad_tool::BenchFile;
use qymcad_toolpath::{ProgramWriter, Spindle, SpindleTurn, ToolChange, ToolDiameter};

use crate::contours::ContourAsked;
use crate::named::record_name;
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

/// THE FILE OF THE OPERATION `operation` of `section`: its path computed, laid as a program - its cutter changed in,
/// the spindle on at its speed, the moves, the spindle off - written for the controller of its setup, offered as
/// `NN_<its name>` with the controller's extension. `words` says the names in the words of the program.
///
/// # Errors
///
/// The operation or its controller is gone, its path refused, a value or a step the toolpath or the post refuses.
pub(crate) fn file_of(
    section: &CamSection,
    operation: OperationId,
    words: &dyn ShownWords,
) -> Result<BenchFile, Refusal> {
    let gone = || told(&OutputSaid::NoOperation);
    let place = section.operations().position(|entry| entry.id == operation).ok_or_else(gone)?;
    let op = section.operation(operation).ok_or_else(gone)?;
    let OperationKind::Contour(record) = &op.kind;
    let asked = ContourAsked { setup: op.setup, record: record.clone() };
    let path = crate::contour_tool::path_of(&asked, section)?;
    let setup = section.setup(op.setup).ok_or_else(gone)?;
    let values = record.job_values().map_err(|refusal| told(&refusal))?;
    let diameter = record.cutter.size.diameter;
    let about = Phrase::new(key!("cam-tool-flat-end-mill")).with("diameter", Arg::length_digits(diameter.mm));
    let mut writer = ProgramWriter::new();
    let diameter = ToolDiameter::new(diameter).map_err(|refusal| told(&refusal))?;
    writer.tool_change(ToolChange { number: values.number, about: DisplayName::Made(about), diameter });
    let spindle = Spindle::On { speed: values.spindle, turn: SpindleTurn::Clockwise };
    writer.spindle(spindle).map_err(|refusal| told(&refusal))?;
    writer.toolpath(&path.toolpath).map_err(|refusal| told(&refusal))?;
    writer.spindle(Spindle::Off).map_err(|refusal| told(&refusal))?;
    let program = writer.finish();
    let name = DisplayName::Made(record_name::<OperationId>(place));
    let number = qymcad_value::count32(place + 1);
    let info = ProgramInfo {
        name: name.clone(),
        number: FIRST_PROGRAM.saturating_add(number),
        units: ProgramUnits::Millimetres,
        offset: setup.offset,
    };
    let controller = built_in_controller(&setup.controller).ok_or_else(|| told(&OutputSaid::NoController))?;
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
