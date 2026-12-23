//! THE PROGRAMS OF THE SECTION: a named set of operations of one setup written into the folder of programs of the
//! document, one file an operation, numbered from the program's first number; and that folder, kept relative to the
//! project file so nothing of this machine is saved with the project. The one job owned here: the records of a
//! program and of the folder, their checks, and the programs of a section as they are written - the ones made and,
//! for a setup with none, the one that stands for the whole setup, numbered as a setup was written before programs
//! were records.

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Component, Path, PathBuf};

use qymcad_doc::Name;
use serde::{Deserialize, Serialize};

use crate::{CamRefusal, CamSection, CopyCut, OpCut, OperationId, SetupId};

/// The kind of the id of a program.
#[derive(Debug)]
pub enum ProgramRecord {}

/// The id of a program of the section.
pub type ProgramId = crate::CamId<ProgramRecord>;

/// The number before the first file of a setup with no program made: the file at the place `n` of the plan (from 1)
/// is `1000 + n`, clear of the numbers a controller keeps for its own (below 1000 on many).
const FIRST_IMPLICIT: u32 = 1000;

/// THE NUMBER A PROGRAM'S FIRST FILE IS WRITTEN UNDER (the O-word): 1 to 99 999. Made by [`ProgramNumber::new`].
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(try_from = "u32", into = "u32")]
pub struct ProgramNumber(u32);

impl ProgramNumber {
    /// The widest number a program is given: five digits, the widest O-word of the built-in controllers (Haas); a
    /// controller of four (Fanuc 0i) refuses past them in words of its own post.
    pub const LAST: u32 = 99_999;

    /// `number` when a program can take it.
    #[must_use]
    pub fn new(number: u32) -> Option<ProgramNumber> {
        (1..=ProgramNumber::LAST).contains(&number).then_some(ProgramNumber(number))
    }

    /// The number.
    #[must_use]
    pub fn get(self) -> u32 {
        self.0
    }

    /// The number of the file at `place` (from 0) of the program; `None` past the widest number.
    #[must_use]
    pub fn at(self, place: usize) -> Option<u32> {
        let place = u32::try_from(place).ok()?;
        self.0.checked_add(place).filter(|number| *number <= ProgramNumber::LAST)
    }

    /// THE NUMBER A NEW PROGRAM IS OFFERED beside `plans`, the programs of the section as they are written: past the
    /// last number of every file of them, so two programs never start on one number by themselves.
    #[must_use]
    pub fn after(plans: &[ProgramPlan]) -> ProgramNumber {
        let last = plans.iter().flat_map(|plan| plan.files.iter().filter_map(|file| file.number)).max();
        last.and_then(|last| ProgramNumber::new(last + 1))
            .or_else(|| ProgramNumber::new(FIRST_IMPLICIT + 1))
            .unwrap_or(ProgramNumber(ProgramNumber::LAST))
    }
}

impl TryFrom<u32> for ProgramNumber {
    type Error = ProgramUnread;

    fn try_from(number: u32) -> Result<ProgramNumber, ProgramUnread> {
        ProgramNumber::new(number).ok_or(ProgramUnread::Number { number })
    }
}

/// Why a program or the folder of programs written in a file does not read.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ProgramUnread {
    /// A number no program takes.
    Number {
        /// The number written.
        number: u32,
    },
    /// A folder that is not beside the project.
    Folder,
}

impl std::fmt::Display for ProgramUnread {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            ProgramUnread::Number { number } => {
                write!(f, "program number {number} is not 1 to {}", ProgramNumber::LAST)
            }
            ProgramUnread::Folder => write!(f, "the folder of programs is not one beside the project"),
        }
    }
}

impl From<ProgramNumber> for u32 {
    fn from(number: ProgramNumber) -> u32 {
        number.0
    }
}

/// Which operations of its setup a program writes.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum ProgramOps {
    /// Every operation worked of the setup, in the order of the plan: one added to the setup later is written too.
    Whole,
    /// These, in the order of the plan: an operation taken out of the plan or carried into another setup leaves the
    /// list by the same step.
    Chosen(Vec<OperationId>),
}

/// A program of the section.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct NcProgram {
    /// The name typed; none while the setup's name stands for it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name: Option<Name>,
    /// The setup whose operations it writes: their work offset and their machine are the setup's.
    pub setup: SetupId,
    /// Which operations.
    pub ops: ProgramOps,
    /// The number of its first file; the next files count up from it.
    pub number: ProgramNumber,
}

/// How many folders up a folder of programs may climb: deeper is a folder of another tree, not one beside the project.
const MOST_UP: u8 = 8;

/// THE FOLDER THE PROGRAMS OF THE DOCUMENT ARE WRITTEN INTO, relative to the folder of the project file: `NC`,
/// `../out/NC`. Never absolute: a path of this machine is the person's own and does not travel with the project.
/// A folder chosen for the programs, and the folder of the project it is told against.
#[derive(Clone, Copy, Debug)]
pub struct FolderChosen<'a> {
    /// The folder of the project.
    pub project: &'a Path,
    /// The folder chosen.
    pub chosen: &'a Path,
}

/// Checked once where it enters.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(try_from = "String", into = "String")]
pub struct ProgramsFolder {
    /// How many folders up from the folder of the project.
    up: u8,
    /// The names down from there, each a plain name of a file.
    down: Vec<String>,
}

impl ProgramsFolder {
    /// The folder `text` names, `/` between its names; `None` for an absolute path, a drive, a climb after a name down
    /// or one past eight, or a name that is not a plain name of a file.
    #[must_use]
    pub fn parse(text: &str) -> Option<ProgramsFolder> {
        if text.starts_with(['/', '\\']) || text.contains(':') {
            return None;
        }
        let mut up = 0u8;
        let mut down = Vec::new();
        for name in text.split(['/', '\\']).filter(|name| !name.is_empty() && *name != ".") {
            if name == ".." {
                // a climb after a name down is a detour: refused, so one folder has one spelling
                if !down.is_empty() || up == MOST_UP {
                    return None;
                }
                up += 1;
            } else if qymcad_home::safe_file_stem(name).as_str() == name {
                down.push(name.to_owned());
            } else {
                return None;
            }
        }
        Some(ProgramsFolder { up, down })
    }

    /// The folder under `project`, the folder of the project file; `None` where it climbs past the root.
    #[must_use]
    pub fn under(&self, project: &Path) -> Option<PathBuf> {
        let mut at = project.to_path_buf();
        for _ in 0..self.up {
            at = at.parent()?.to_path_buf();
        }
        Some(self.down.iter().fold(at, |at, name| at.join(name)))
    }

    /// THE FOLDER `of.chosen` AS ONE BESIDE `of.project`: the names of the one chosen past the folders they share;
    /// `None` on another drive, past eight folders up, or for a name that is no plain name of a file.
    #[must_use]
    pub fn beside(of: FolderChosen<'_>) -> Option<ProgramsFolder> {
        let FolderChosen { project, chosen } = of;
        let ours: Vec<Component<'_>> = project.components().collect();
        let theirs: Vec<Component<'_>> = chosen.components().collect();
        let shared = ours.iter().zip(&theirs).take_while(|pair| pair.0 == pair.1).count();
        // nothing shared: another drive, or a relative path where an absolute one was given
        if shared == 0 {
            return None;
        }
        let up = u8::try_from(ours.len() - shared).ok().filter(|up| *up <= MOST_UP)?;
        let names = theirs.get(shared..)?.iter().map(|part| part.as_os_str().to_str().map(str::to_owned));
        let down = names.collect::<Option<Vec<String>>>()?;
        let folder = ProgramsFolder { up, down };
        // the names checked as a folder typed is
        ProgramsFolder::parse(&String::from(folder.clone())).filter(|parsed| *parsed == folder)
    }
}

impl TryFrom<String> for ProgramsFolder {
    type Error = ProgramUnread;

    fn try_from(text: String) -> Result<ProgramsFolder, ProgramUnread> {
        ProgramsFolder::parse(&text).ok_or(ProgramUnread::Folder)
    }
}

impl From<ProgramsFolder> for String {
    fn from(folder: ProgramsFolder) -> String {
        let up = std::iter::repeat_n("..".to_owned(), usize::from(folder.up));
        let names: Vec<String> = up.chain(folder.down).collect();
        if names.is_empty() { ".".to_owned() } else { names.join("/") }
    }
}

/// A program of the section as it is written: made, or standing for a whole setup with none made.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ProgramOf {
    /// A program made.
    Made(ProgramId),
    /// The whole setup, no program made of it.
    Implicit(SetupId),
}

/// One program as it is written, with the operations of its files in the order of the plan.
#[derive(Clone, Debug, PartialEq)]
pub struct ProgramPlan {
    /// Which.
    pub of: ProgramOf,
    /// Its setup.
    pub setup: SetupId,
    /// The operations written, worked and in the order they are cut ([`CamSection::cuts_in`]), each with its number.
    pub files: Vec<ProgramFile>,
}

/// One file of a program.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ProgramFile {
    /// The operation it writes.
    pub operation: OperationId,
    /// The copies of it: every one, or the one cut before the next operation of a whole part.
    pub cut: CopyCut,
    /// Its place among the operations of its program (a setup with none made: of its setup), from 0: the `NN` of its
    /// name.
    pub place: usize,
    /// Its O-number; `None` past the widest.
    pub number: Option<u32>,
}

/// An operation of a setup and where it stands, as a program numbers its files.
struct OpPlaced {
    id: OperationId,
    /// Its place among the operations of its setup, from 0, one left out counted.
    place: usize,
    /// Its place among the operations of the whole plan, from 0.
    in_plan: usize,
}

/// Change the program `id` to `program`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ProgramChangeAsk {
    /// Which.
    pub id: ProgramId,
    /// What it is now; its setup the one it had.
    pub program: NcProgram,
}

/// A program of the section and its id.
#[derive(Clone, Copy, Debug)]
pub struct ProgramEntry<'a> {
    /// Its id.
    pub id: ProgramId,
    /// The program.
    pub program: &'a NcProgram,
}

impl CamSection {
    /// THE PROGRAMS AS THEY ARE WRITTEN, setup by setup in the order of the setups: those made of a setup, or the one
    /// that stands for the whole setup when none is made of it. The one reading of which file holds which operation
    /// under which number, for the window, the writing and the setup sheet alike.
    #[must_use]
    pub fn program_plans(&self) -> Vec<ProgramPlan> {
        let placed = self.operations_placed();
        let mut past: usize = placed.values().map(Vec::len).sum();
        let mut plans = Vec::new();
        for setup in self.setups() {
            let operations = placed.get(&setup.id).map_or(&[][..], Vec::as_slice);
            let before = plans.len();
            for entry in self.programs_of(setup.id) {
                plans.push(self.plan_of(entry));
            }
            if plans.len() == before {
                plans.push(self.implicit_plan(setup.id, operations, &mut past));
            }
        }
        plans
    }

    /// The operations of every setup with their places, in one walk of the plan.
    fn operations_placed(&self) -> BTreeMap<SetupId, Vec<OpPlaced>> {
        let mut placed: BTreeMap<SetupId, Vec<OpPlaced>> = BTreeMap::new();
        let mut in_plan = 0;
        for row in self.rows() {
            let Some(entry) = row.operation() else { continue };
            let of_setup = placed.entry(entry.op.setup).or_default();
            of_setup.push(OpPlaced { id: entry.id, place: of_setup.len(), in_plan });
            in_plan += 1;
        }
        placed
    }

    /// THE NUMBER A NEW PROGRAM IS OFFERED ([`ProgramNumber::after`]) beside the programs of the section.
    #[must_use]
    pub fn next_program_number(&self) -> ProgramNumber {
        ProgramNumber::after(&self.program_plans())
    }

    /// Why `program` may not stand in the section: its setup gone, a blank name, none chosen, a chosen row not an
    /// operation of its setup.
    pub(crate) fn program_refused(&self, program: &NcProgram) -> Option<CamRefusal> {
        if self.setup(program.setup).is_none() {
            return Some(CamRefusal::NoSuchSetup { setup: program.setup });
        }
        if let Some(refusal) = crate::rows::name_refused(program.name.as_ref()) {
            return Some(refusal);
        }
        match &program.ops {
            ProgramOps::Whole => None,
            ProgramOps::Chosen(ids) if ids.is_empty() => Some(CamRefusal::ProgramEmpty),
            ProgramOps::Chosen(ids) => ids.iter().find_map(|id| match self.operation(*id) {
                Some(op) if op.setup == program.setup => None,
                Some(_) => Some(CamRefusal::OperationNotOfSetup { operation: *id, setup: program.setup }),
                None => Some(CamRefusal::NoSuchOperation { operation: *id }),
            }),
        }
    }

    /// Why the program of `ask` may not be changed so: gone, as asked already, moved to another setup, or refused as
    /// it stands.
    pub(crate) fn program_change_refused(&self, ask: &ProgramChangeAsk) -> Option<CamRefusal> {
        match self.program(ask.id) {
            None => Some(CamRefusal::NoSuchProgram { program: ask.id }),
            Some(held) if *held == ask.program => Some(CamRefusal::ProgramUnchanged { program: ask.id }),
            Some(held) if held.setup != ask.program.setup => Some(CamRefusal::ProgramSetupChanged { program: ask.id }),
            Some(_) => self.program_refused(&ask.program),
        }
    }

    /// The programs made of `setup`.
    pub fn programs_of(&self, setup: SetupId) -> impl Iterator<Item = ProgramEntry<'_>> {
        self.programs().filter(move |entry| entry.program.setup == setup)
    }
}

impl CamSection {
    /// The whole setup `setup` of `operations` written as a setup was before programs were records, so no file of a
    /// project changes name or number: `NN` its place among the operations of the setup (one left out counted), the
    /// O-number `1000 + n`, `n` its place in the whole plan (from 1). A setup cut by whole parts has more files than
    /// operations: `NN` is the place of the file in the order cut, and a copy past the first takes the next number past
    /// `past`, the numbers of the plan given so far.
    fn implicit_plan(&self, setup: SetupId, operations: &[OpPlaced], past: &mut usize) -> ProgramPlan {
        let cuts = self.cuts_in(setup);
        let by_parts = cuts.iter().any(|cut| cut.cut != CopyCut::Every);
        let places: BTreeMap<OperationId, &OpPlaced> = operations.iter().map(|op| (op.id, op)).collect();
        let files = cuts.iter().enumerate().filter_map(|(at, OpCut { operation, cut })| {
            let op = places.get(operation)?;
            let numbered = match cut {
                CopyCut::Every | CopyCut::At(0) => op.in_plan,
                CopyCut::At(_) => {
                    *past += 1;
                    *past - 1
                }
            };
            let number = u32::try_from(numbered + 1).ok().and_then(|n| FIRST_IMPLICIT.checked_add(n));
            let place = if by_parts { at } else { op.place };
            Some(ProgramFile { operation: *operation, cut: *cut, place, number })
        });
        ProgramPlan { of: ProgramOf::Implicit(setup), setup, files: files.collect() }
    }

    /// The program `entry` as it is written.
    fn plan_of(&self, entry: ProgramEntry<'_>) -> ProgramPlan {
        let ProgramEntry { id, program } = entry;
        let chosen: Option<BTreeSet<OperationId>> = match &program.ops {
            ProgramOps::Whole => None,
            ProgramOps::Chosen(ids) => Some(ids.iter().copied().collect()),
        };
        let cuts = self.cuts_among(program.setup, |id| chosen.as_ref().is_none_or(|chosen| chosen.contains(&id)));
        let files = cuts.into_iter().enumerate().map(|(place, OpCut { operation, cut })| ProgramFile {
            operation,
            cut,
            place,
            number: program.number.at(place),
        });
        ProgramPlan { of: ProgramOf::Made(id), setup: program.setup, files: files.collect() }
    }
}
