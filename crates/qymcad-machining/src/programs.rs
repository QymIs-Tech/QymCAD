//! THE PROGRAMS OF THE DOCUMENT AS THEY WOULD BE WRITTEN NOW, made off the window's thread, and how each file stands in
//! the folder of programs. The one job owned here: the files of every program
//! ([`qymcad_cam::CamSection::program_plans`]) made by the one making of a file ([`crate::output::file_from`]) in a job
//! of the seat of derived values, keyed by what they are made of; then, by a second, small job, each held against the
//! file of its name on the disk. A frame reads both and never computes a path or a program itself.
//!
//! Two values, not one: the bytes change with the document, the state on the disk with the disk; a file written
//! changes only its mark, so only the comparison runs again.

use std::any::Any;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use qymcad_cam::{CamSection, OperationId, ProgramOf, ProgramPlan, SetupId};
use qymcad_doc::{Refusal, Section};
use qymcad_home::{FileMark, OnDisk, WrittenLedger};
use qymcad_math::Fnv128;
use qymcad_ops::{Derive, DeriveAsk, Keeps};
use qymcad_phrase::{Arg, Notice, Phrase, ShownWords, key};
use qymcad_tool::{BenchFile, BenchView, ShelfDoor};

use crate::derived::{Seen, seen};
use crate::kit::{KitAt, KitFrom, KitRead, kit_of, shelf_in};
use crate::kit_text::KitKind;
use crate::output::{FileFrom, Numbered, file_from};
use crate::path_view::{PathFound, path_seen};
use crate::row_state::LostRead;

/// What tells the files of the programs apart from another value the Machining derives; one set is kept at a time.
const MADE_TAG: &str = "machining-programs";
/// What tells the state of the files on the disk apart; one kept at a time.
const DISK_TAG: &str = "machining-programs-disk";

/// One file of a program, made.
#[derive(Clone, Debug)]
pub(crate) struct FileMade {
    /// The operation it writes.
    pub(crate) operation: OperationId,
    /// What it is, or why it is not written.
    pub(crate) made: Result<MadeBytes, Phrase>,
}

/// The bytes of a file and its lines, for writing and for the view of its text.
#[derive(Clone, Debug)]
pub(crate) struct MadeBytes {
    /// The file as it is offered: name, extension, kind, bytes.
    pub(crate) file: Arc<BenchFile>,
    /// Its O-number.
    pub(crate) number: u32,
    /// Its lines without their ends.
    pub(crate) lines: Arc<[String]>,
}

/// One program, made: its files in their order.
#[derive(Clone, Debug)]
pub(crate) struct ProgramMade {
    /// Which.
    pub(crate) of: ProgramOf,
    /// Its files.
    pub(crate) files: Vec<FileMade>,
}

/// The programs made, and the key they were made under: what the state on the disk is keyed by in turn.
#[derive(Clone, Debug)]
pub(crate) struct ProgramsMade {
    /// The key.
    pub(crate) key: u128,
    /// The programs, in the order of [`qymcad_cam::CamSection::program_plans`].
    pub(crate) programs: Arc<[ProgramMade]>,
}

/// How one file stands in the folder of programs.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum FileStands {
    /// Written: the file there holds what would be written now.
    Written,
    /// Out of date: the file there holds what the program wrote there before a change; written again with no question.
    OutOfDate,
    /// Changed outside the program: the file there holds bytes the program did not write last - edited by hand, or
    /// another's file of the same name; written over only after a yes.
    ChangedOutside,
    /// Never written: no file of its name there.
    NotWritten,
    /// Refused: it would not be written ([`FileMade::made`] says why).
    Refused,
    /// No folder to look in: none chosen, or the project never saved.
    NoFolder,
}

/// The path of an operation the programs write, or why there is none: a refused path refuses its file, not the window.
#[derive(Clone)]
struct OperationPath {
    operation: OperationId,
    path: Result<Arc<PathFound>, Phrase>,
}

/// THE PATHS OF EVERY OPERATION `plans` WRITE, as the view computed them; waiting while one is still computed.
fn paths(lost: LostRead<'_>, plans: &[ProgramPlan]) -> Seen<Vec<OperationPath>> {
    let mut found = Vec::new();
    for file in plans.iter().flat_map(|plan| &plan.files) {
        let Some(entry) = lost.section.operation_entry(file.operation) else { continue };
        let path = match path_seen(entry.op, lost.section, lost.facts) {
            Seen::Ready(path) => Ok(path),
            Seen::Waiting => return Seen::Waiting,
            Seen::Refused(why) => Err(lost.refused_said(entry, why)),
        };
        found.push(OperationPath { operation: file.operation, path });
    }
    Seen::Ready(found)
}

/// Where the programs are made from beside the section: the side files of its copies and the shelf.
#[derive(Clone, Copy)]
pub(crate) struct ProgramsFrom<'a> {
    /// The section as the document keeps it.
    pub(crate) sides: Option<&'a Section>,
    /// The person's shelf.
    pub(crate) shelves: &'a dyn ShelfDoor,
}

/// THE PROGRAMS OF `section` MADE, as a frame finds them: ready, being made, or refused whole.
pub(crate) fn programs_seen(section: &CamSection, from: ProgramsFrom<'_>, view: &BenchView<'_>) -> Seen<ProgramsMade> {
    let plans = section.program_plans();
    let lost = LostRead { section, sides: from.sides, facts: view.facts };
    let paths = match paths(lost, &plans) {
        Seen::Ready(paths) => paths,
        Seen::Waiting => return Seen::Waiting,
        Seen::Refused(why) => return Seen::Refused(why),
    };
    let mut hash = Fnv128::new();
    hash.bytes(MADE_TAG.as_bytes());
    // the document tells the paths, the tools, the names, the numbers and the setups
    hash.bytes(&view.key.bits().to_le_bytes());
    // the names in a program are said in the language the program is read in
    hash.bytes(view.words.say(&Phrase::new(key!("cam-programs-title"))).as_bytes());
    shelf_in(&mut hash, from.shelves, &KitKind::ALL);
    let key = hash.value();
    let make = || -> Arc<dyn Derive> {
        // the kits are read when the programs are made, not every frame
        let kits = plans
            .iter()
            .map(|plan| SetupKit {
                setup: plan.setup,
                kit: kit_of(
                    section,
                    KitAt { setup: plan.setup, from: KitFrom { sides: from.sides, shelves: from.shelves } },
                ),
            })
            .collect();
        Arc::new(Making {
            section: section.clone(),
            plans: plans.clone(),
            paths: paths.clone(),
            kits,
            words: view.words.owned(),
        })
    };
    let asked = DeriveAsk { key, make: &make, keeps: Keeps::Last(MADE_TAG) };
    match seen::<Arc<[ProgramMade]>>(view.facts, &asked, key!("cam-programs-unfinished")) {
        Seen::Ready(programs) => Seen::Ready(ProgramsMade { key, programs }),
        Seen::Waiting => Seen::Waiting,
        Seen::Refused(why) => Seen::Refused(why),
    }
}

/// The kit of a setup, or why it does not read.
struct SetupKit {
    setup: SetupId,
    kit: Result<KitRead, Refusal>,
}

/// The programs made off the window's thread.
struct Making {
    section: CamSection,
    plans: Vec<ProgramPlan>,
    paths: Vec<OperationPath>,
    kits: Vec<SetupKit>,
    words: Arc<dyn ShownWords + Send + Sync>,
}

impl Making {
    /// The file of `file` of `plan`, or why it is not written.
    fn file(&self, plan: &ProgramPlan, file: qymcad_cam::ProgramFile) -> Result<MadeBytes, Phrase> {
        let said = |refusal: &Refusal| Notice::of(refusal).phrase;
        let number = file.number.ok_or_else(|| Phrase::new(key!("cam-program-number-past")))?;
        let gone = || Phrase::new(key!("cam-write-no-operation"));
        let kit = self.kits.iter().find(|kit| kit.setup == plan.setup).ok_or_else(gone)?;
        let kit = kit.kit.as_ref().map_err(said)?;
        let path = self.paths.iter().find(|path| path.operation == file.operation).ok_or_else(gone)?;
        let path = path.path.as_ref().map_err(Phrase::clone)?;
        let from = FileFrom { path: &path.path, kit, words: self.words.as_ref() };
        let at = Numbered { place: file.place, number };
        let made = file_from(&self.section, file.operation, at, from).map_err(|refusal| said(&refusal))?;
        let lines = String::from_utf8_lossy(&made.bytes).lines().map(str::to_owned).collect();
        Ok(MadeBytes { file: Arc::new(made), number, lines })
    }
}

impl Derive for Making {
    fn derive(&self) -> Result<Arc<dyn Any + Send + Sync>, Phrase> {
        let mut made: Vec<ProgramMade> = Vec::with_capacity(self.plans.len());
        let mut taken = Taken::default();
        for plan in &self.plans {
            let files = plan
                .files
                .iter()
                .map(|file| FileMade {
                    operation: file.operation,
                    made: self.file(plan, *file).and_then(|bytes| taken.take(bytes)),
                })
                .collect();
            made.push(ProgramMade { of: plan.of, files });
        }
        let made: Arc<[ProgramMade]> = made.into();
        Ok(Arc::new(made))
    }
}

/// The names and the numbers of the files made before: one folder holds one file of a name, a controller one program
/// of a number.
#[derive(Default)]
struct Taken {
    names: Vec<String>,
    numbers: Vec<u32>,
}

impl Taken {
    /// `bytes` when its name and its number are free, taken; why not, naming them, when another file holds one.
    fn take(&mut self, bytes: MadeBytes) -> Result<MadeBytes, Phrase> {
        let name = bytes.file.stem.with_extension(&bytes.file.extension);
        if self.names.contains(&name) {
            return Err(Phrase::new(key!("cam-program-name-twice")).with("name", Arg::Text(name)));
        }
        if self.numbers.contains(&bytes.number) {
            return Err(Phrase::new(key!("cam-program-number-twice")).with("number", Arg::count(bytes.number)));
        }
        self.names.push(name);
        self.numbers.push(bytes.number);
        Ok(bytes)
    }
}

/// THE STATE OF EVERY FILE OF `made` IN `folder`, file by file in the order of the programs, as a frame finds it: one
/// look at the file system a file on this thread ([`FileMark::of`]), the bytes compared by a job when a mark or the
/// programs changed.
pub(crate) fn disk_seen(made: &ProgramsMade, folder: Option<&Path>, view: &BenchView<'_>) -> Seen<Arc<[FileStands]>> {
    let files = || made.programs.iter().flat_map(|program| &program.files);
    let Some(folder) = folder else {
        let none: Arc<[FileStands]> =
            files().map(|file| if file.made.is_err() { FileStands::Refused } else { FileStands::NoFolder }).collect();
        return Seen::Ready(none);
    };
    let targets: Vec<Option<FileTarget>> = files()
        .map(|file| {
            let bytes = file.made.as_ref().ok()?;
            let path = folder.join(bytes.file.stem.with_extension(&bytes.file.extension));
            Some(FileTarget { path, file: Arc::clone(&bytes.file) })
        })
        .collect();
    let mut hash = Fnv128::new();
    hash.bytes(DISK_TAG.as_bytes());
    // the bytes change only with the key they were made under
    hash.bytes(&made.key.to_le_bytes());
    for target in targets.iter().flatten() {
        hash.bytes(target.path.as_os_str().as_encoded_bytes());
        hash.bytes(&FileMark::of(&target.path).key_bytes());
    }
    // a write notes the files in the ledger of the folder: the files are compared again when it changes
    hash.bytes(&FileMark::of(&WrittenLedger::path_in(folder)).key_bytes());
    let looked =
        || -> Arc<dyn Derive> { Arc::new(DiskLooked { folder: folder.to_path_buf(), targets: targets.clone() }) };
    let asked = DeriveAsk { key: hash.value(), make: &looked, keeps: Keeps::Last(DISK_TAG) };
    seen(view.facts, &asked, key!("cam-programs-unfinished"))
}

/// Where a file made is written, and the file.
#[derive(Clone)]
struct FileTarget {
    path: PathBuf,
    file: Arc<BenchFile>,
}

/// The comparison done off the window's thread.
struct DiskLooked {
    /// The folder of programs: where its ledger is read.
    folder: PathBuf,
    /// The file of every file made in order; `None` for one refused.
    targets: Vec<Option<FileTarget>>,
}

impl Derive for DiskLooked {
    fn derive(&self) -> Result<Arc<dyn Any + Send + Sync>, Phrase> {
        let ledger = WrittenLedger::read(&self.folder);
        let stands: Arc<[FileStands]> = self
            .targets
            .iter()
            .map(|target| match target {
                None => FileStands::Refused,
                Some(target) => match OnDisk::of(&target.path, &target.file.bytes, &ledger) {
                    OnDisk::Same => FileStands::Written,
                    OnDisk::Stale => FileStands::OutOfDate,
                    OnDisk::Foreign => FileStands::ChangedOutside,
                    OnDisk::Missing => FileStands::NotWritten,
                },
            })
            .collect();
        Ok(Arc::new(stands))
    }
}
