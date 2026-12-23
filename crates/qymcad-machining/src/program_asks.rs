//! WHAT A CHANGE OF A PROGRAM OR OF THE FOLDER OF PROGRAMS ASKS of the section, both ways: the request the window of
//! the programs makes, and its reading by the section into a record. The one job owned here: a program and a folder
//! put into a request and read back from it, one spelling for both ends.

use qymcad_cam::{CamSection, NcProgram, OperationId, ProgramNumber, ProgramOf, ProgramOps, ProgramsFolder, SetupId};
use qymcad_doc::{Name, Refusal, ValueInput};
use qymcad_phrase::{Phrase, Said, Tone, key};
use qymcad_tool::{BenchAsk, ChoiceKey, FieldKey, FieldSet, ModeIs, ModeKey, SectionRequest, WordsSet, WorkbenchId};
use qymcad_value::CountRange;

use crate::cam_step::CamStep;
use crate::named::{Named, ProgramSort, RowSort, SetupSort, chosen_in, every_named, named, put_of, request_on};
use crate::section::told;

/// The code of the list of the programs in their window: the rows of a program stand in it.
pub(crate) const TREE: &str = "programs-tree";
/// The field of the first number of a program.
const NUMBER: &str = "program-number";
/// The field of the name of a program.
const NAME: &str = "program-name";
/// The field of the folder of programs.
const FOLDER: &str = "programs-folder";
/// The group of what a program writes.
const OPS: &str = "program-ops";
/// The choice "the whole setup".
const WHOLE: &str = "whole";
/// The choice "the operations chosen".
const CHOSEN: &str = "chosen";

/// Why a request of a program does not read.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum ProgramSaid {
    /// No number, or one no program takes.
    NoNumber,
}

impl Said for ProgramSaid {
    fn phrase(&self) -> Phrase {
        match self {
            ProgramSaid::NoNumber => Phrase::new(key!("cam-program-number-typed")),
        }
    }

    fn tone(&self) -> Tone {
        match self {
            ProgramSaid::NoNumber => Tone::Refusal,
        }
    }
}

/// A program asked of the section: which, and what it is to be.
#[derive(Clone, Copy)]
pub(crate) struct ProgramSent<'a> {
    /// Which: the one made, or the whole setup it stands for - its first change makes it a record, as one step.
    pub(crate) of: ProgramOf,
    /// What it is to be.
    pub(crate) program: &'a NcProgram,
}

/// THE REQUEST THAT MAKES THE PROGRAM OF `sent` what it says, its operations named by their rows in `section`.
pub(crate) fn program_request(bench: &WorkbenchId, section: &CamSection, sent: ProgramSent<'_>) -> Option<BenchAsk> {
    let step = match sent.of {
        ProgramOf::Made(_) => CamStep::ChangeProgram,
        ProgramOf::Implicit(_) => CamStep::AddProgram,
    };
    let record = match sent.of {
        ProgramOf::Made(id) => put_of(Named { id, sort: ProgramSort::Program })?,
        ProgramOf::Implicit(setup) => put_of(Named { id: setup, sort: SetupSort::Setup })?,
    };
    let program = sent.program;
    let mut picks = vec![record];
    let choice = match &program.ops {
        ProgramOps::Whole => WHOLE,
        ProgramOps::Chosen(ids) => {
            let row = |id: &OperationId| Some(Named { id: *id, sort: RowSort::of(section.row(*id)?) });
            picks.extend(ids.iter().filter_map(row).filter_map(put_of));
            CHOSEN
        }
    };
    let choices = vec![ModeIs { group: ModeKey::new(OPS).ok()?, choice: ChoiceKey::new(choice).ok()? }];
    let values = vec![FieldSet {
        field: FieldKey::new(NUMBER).ok()?,
        input: ValueInput::Literal(f64::from(program.number.get())),
    }];
    let words = match &program.name {
        Some(Name::Given(text)) => vec![WordsSet { field: FieldKey::new(NAME).ok()?, text: text.clone() }],
        Some(Name::Auto(_)) | None => Vec::new(),
    };
    Some(BenchAsk::Section(SectionRequest { choices, values, words, ..request_on(bench, step, picks)? }))
}

/// THE PROGRAM A REQUEST ASKS of `held`: of the setup it names, or of the program it changes - whose setup it keeps.
///
/// # Errors
///
/// No setup or program named, no number or one no program takes.
pub(crate) fn program_asked(request: &SectionRequest, held: &CamSection) -> Result<NcProgram, Refusal> {
    let setup: SetupId = match named::<qymcad_cam::ProgramId>(request) {
        Ok(id) => {
            let gone = || told(&qymcad_cam::CamRefusal::NoSuchProgram { program: id });
            held.program(id).map(|program| program.setup).ok_or_else(gone)?
        }
        Err(_) => named(request)?,
    };
    let given = crate::section::typed(request, NUMBER, &ProgramSaid::NoNumber)?;
    let number = given
        .and_then(|number| qymcad_value::count_of(number, CountRange { min: 1, max: ProgramNumber::LAST }))
        .and_then(ProgramNumber::new)
        .ok_or_else(|| told(&ProgramSaid::NoNumber))?;
    let name = request.words.iter().find(|set| set.field.as_str() == NAME).map(|set| Name::Given(set.text.clone()));
    let ops = match chosen_in(&request.choices, OPS).map(|chosen| chosen.choice.as_str()) {
        Some(CHOSEN) => ProgramOps::Chosen(every_named(request)),
        Some(_) | None => ProgramOps::Whole,
    };
    Ok(NcProgram { name, setup, ops, number })
}

/// The request that makes `folder` the folder of programs.
pub(crate) fn folder_request(bench: &WorkbenchId, folder: &ProgramsFolder) -> Option<BenchAsk> {
    let words = vec![WordsSet { field: FieldKey::new(FOLDER).ok()?, text: String::from(folder.clone()) }];
    Some(BenchAsk::Section(SectionRequest { words, ..request_on(bench, CamStep::ChooseFolder, Vec::new())? }))
}

/// THE FOLDER A REQUEST ASKS, read as one typed is.
///
/// # Errors
///
/// None given, or one not beside the project.
pub(crate) fn folder_asked(request: &SectionRequest) -> Result<ProgramsFolder, Refusal> {
    let text = request.words.iter().find(|set| set.field.as_str() == FOLDER).map(|set| set.text.as_str());
    text.and_then(ProgramsFolder::parse).ok_or_else(|| told(&qymcad_cam::CamRefusal::FolderNotBeside))
}
