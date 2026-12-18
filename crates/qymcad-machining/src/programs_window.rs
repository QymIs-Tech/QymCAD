//! THE WINDOW "PROGRAMS": every program of the document as a tree - a program over its files, each with its O-number
//! and how it stands in the folder of programs (written, out of date, never written, refused with why) - and beside it
//! what is chosen: of a program its name, its first number and its operations ticked; of a file its text, line by
//! line with the numbers of its lines. Under them the folder of programs and the buttons that write. The one job owned
//! here: what stands in the window and what a press of it asks. The programs are made and compared by
//! [`crate::programs`]; a change of a program is a step of the section ([`crate::program_asks`]); a file is written by
//! the export's job ([`qymcad_tool::BenchAsk::WriteInto`]), never here.

use std::num::NonZeroU8;
use std::path::PathBuf;
use std::sync::{Mutex, MutexGuard};

use qymcad_cam::{CamSection, NcProgram, OperationId, ProgramNumber, ProgramOf, ProgramOps, ProgramsFolder, SetupId};
use qymcad_doc::{Name, Refusal};
use qymcad_phrase::{Arg, DisplayName, Notice, Phrase, Said, Tone, key};
use qymcad_tool::kit::{KitFault, builtin};
use qymcad_tool::{
    BenchAsk, BenchFile, BenchView, CodeRow, Column, ColumnsRow, DialogKey, FolderAsk, ItemPlace, ItemState, ListItem,
    ListPicked, Lit, NameEmpty, NameRow, NumberRow, PanelCode, ReadoutRow, Replace, RowCode, ToggleRow, UiEvent, UiRow,
    WorkState, WorkbenchId, WriteInto, window_key,
};

use crate::derived::Seen;
use crate::kept::OwnSection;

use crate::output::OutputSaid;
use crate::program_asks::{ProgramSent, TREE, folder_request, program_request};
use crate::program_records::{
    OPERATION_ROW, operation_items, operation_said, program_name, record_of, ticked, whole_or_all,
};
use crate::programs::{FileMade, FileStands, ProgramsFrom, ProgramsMade, disk_seen, programs_seen};
use crate::row_state::{RowsOf, RowsRead};
use crate::section::told;
use crate::window_rows::{Face, button, buttons, list_of, plain};

/// The code of the window among the panels of the Machining.
const PANEL: &str = "programs";
/// The share of the width the tree takes.
const TREE_SHARE: NonZeroU8 = Column::share(4);
/// The share of the width what is chosen takes.
const CHOSEN_SHARE: NonZeroU8 = Column::share(7);
/// The beginning of the code of the row of a program in the tree: its place among the programs follows.
const PROGRAM_ROW: &str = "programs-program-";
/// The beginning of the code of the row of a file in the tree: its place among the files of every program follows.
const FILE_ROW: &str = "programs-file-";

/// What a program cut over an old copy of its part does: a press of "Write" alone never writes one, only the button
/// that says so.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum OldCopy {
    /// It is refused, saying where it is asked for.
    #[default]
    Refused,
    /// It is written.
    Written,
}

/// The rows of the window, as their events name them.
#[derive(Clone, Debug)]
struct Codes {
    tree: RowCode,
    columns: RowCode,
    name: RowCode,
    number: RowCode,
    operations: RowCode,
    whole: RowCode,
    text: RowCode,
    write: RowCode,
    write_old: RowCode,
    sheet: RowCode,
    write_all: RowCode,
    add: RowCode,
    remove: RowCode,
    folder: RowCode,
    open_folder: RowCode,
}

/// A button of the window.
#[derive(Clone, Copy)]
enum Button {
    /// Write the program chosen.
    Write,
    /// Write the program chosen even where it is cut over an old copy of its part.
    WriteOld,
    /// Write the setup sheet of the program chosen.
    Sheet,
    /// Write every program.
    WriteAll,
    /// Choose the folder of programs.
    Folder,
    /// Show the folder of programs.
    OpenFolder,
    /// Add a program.
    Add,
    /// Remove the program chosen.
    Remove,
}

impl Button {
    /// Every button of the window.
    const ALL: [Self; 8] = [
        Self::Write,
        Self::WriteOld,
        Self::Sheet,
        Self::WriteAll,
        Self::Folder,
        Self::OpenFolder,
        Self::Add,
        Self::Remove,
    ];
}

/// The window.
#[derive(Debug)]
pub(crate) struct ProgramsWindow {
    /// Its panel.
    pub(crate) panel: PanelCode,
    key: DialogKey,
    bench: WorkbenchId,
    codes: Codes,
    desk: Mutex<Desk>,
}

/// What is chosen in the window, of one document.
#[derive(Debug, Default)]
struct Desk {
    /// The document it is of ([`BenchView::document`]): another one opened begins with nothing chosen.
    document: u64,
    /// The row chosen in the tree.
    shown: Option<Shown>,
    /// Whether a program over an old copy is written: asked by the entry of the menu that says so.
    old: OldCopy,
}

/// A row of the tree.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Shown {
    /// A program.
    Program(ProgramOf),
    /// The file of an operation in a program.
    File(FileAt),
}

/// The file of `operation` in the program `of`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct FileAt {
    of: ProgramOf,
    operation: OperationId,
}

/// What the window is opened on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum OpenedOn {
    /// The first program of a setup.
    Setup(SetupId),
    /// The first file of an operation.
    Operation(OperationId),
}

/// What the window reads beside the view: the section it shows and the Machining's own.
#[derive(Clone, Copy)]
pub(crate) struct WindowOf<'a> {
    /// The section, read.
    pub(crate) section: &'a CamSection,
    /// The Machining's own section: its code and the rows of the plan.
    pub(crate) own: &'a OwnSection,
}

impl ProgramsWindow {
    /// The window of the workbench `bench`.
    ///
    /// # Errors
    ///
    /// A code of the window that is no code.
    pub(crate) fn new(bench: &WorkbenchId) -> Result<ProgramsWindow, KitFault> {
        let panel = PanelCode::new(PANEL)?;
        let codes = Codes {
            tree: RowCode::new(TREE)?,
            columns: RowCode::new("programs-columns")?,
            name: RowCode::new("programs-name")?,
            number: RowCode::new("programs-number")?,
            operations: RowCode::new("programs-operations")?,
            whole: RowCode::new("programs-whole")?,
            text: RowCode::new("programs-text")?,
            write: RowCode::new("programs-write")?,
            write_old: RowCode::new("programs-write-old")?,
            sheet: RowCode::new("programs-sheet")?,
            write_all: RowCode::new("programs-write-all")?,
            add: RowCode::new("programs-add")?,
            remove: RowCode::new("programs-remove")?,
            folder: RowCode::new("programs-choose-folder")?,
            open_folder: RowCode::new("programs-open-folder")?,
        };
        let key = window_key(bench, &panel)?;
        Ok(ProgramsWindow { panel, key, bench: bench.clone(), codes, desk: Mutex::default() })
    }

    /// The desk of the document of `view`.
    fn desk(&self, view: &BenchView<'_>) -> MutexGuard<'_, Desk> {
        crate::doc_desk::desk_of(&self.desk, view.document)
    }

    /// WHAT OPENING THE WINDOW ASKS: the window, on the first program of a setup or the first file of an operation,
    /// a program over an old copy written or not as `old` says.
    pub(crate) fn opened(&self, view: &BenchView<'_>, section: &CamSection, on: OpenedOn, old: OldCopy) -> BenchAsk {
        let plans = section.program_plans();
        let shown = match on {
            OpenedOn::Setup(setup) => plans.iter().find(|plan| plan.setup == setup).map(|plan| Shown::Program(plan.of)),
            OpenedOn::Operation(operation) => plans
                .iter()
                .find(|plan| plan.files.iter().any(|file| file.operation == operation))
                .map(|plan| Shown::File(FileAt { of: plan.of, operation })),
        };
        let mut desk = self.desk(view);
        desk.shown = shown;
        desk.old = old;
        BenchAsk::Dialog(self.key.clone())
    }

    /// THE ROWS OF THE WINDOW: the folder and the buttons on top, then the tree of programs and files beside what is
    /// chosen - the columns take all the height left, so a row laid under them would stand below the window.
    pub(crate) fn rows(&self, view: &BenchView<'_>, of: WindowOf<'_>) -> Vec<UiRow> {
        let desk = self.desk(view);
        let made = match programs_seen(of.section, from_of(view, of.own), view) {
            Seen::Ready(made) => made,
            Seen::Waiting => return vec![UiRow::Note(Phrase::new(key!("cam-programs-making")))],
            Seen::Refused(phrase) => return vec![UiRow::Say(Notice { tone: Tone::Refusal, phrase })],
        };
        let folder = folder_of(of.section, view);
        let stands = match disk_seen(&made, folder.as_deref(), view) {
            Seen::Ready(stands) => Some(stands),
            Seen::Waiting | Seen::Refused(_) => None,
        };
        let items =
            tree_items(TreeOf { section: of.section, made: &made, stands: stands.as_deref(), shown: desk.shown });
        let tree = UiRow::List(list_of(&self.codes.tree, items));
        let read = RowsRead::of(view, &RowsOf { bench: &self.bench, own: of.own }, of.section);
        let beside = match desk.shown {
            Some(Shown::Program(program)) => self.program_rows(of.section, &read, program),
            Some(Shown::File(at)) => self.file_rows(&made, at),
            None => vec![UiRow::Note(Phrase::new(key!("cam-programs-how")))],
        };
        let columns =
            vec![Column { share: TREE_SHARE, rows: vec![tree] }, Column { share: CHOSEN_SHARE, rows: beside }];
        vec![
            UiRow::Readout(ReadoutRow {
                caption: builtin(key!("cam-programs-folder")),
                reads: folder_words(of.section, view),
            }),
            buttons(vec![
                button(
                    &self.codes.folder,
                    &Face { word: key!("cam-programs-choose-folder"), hint: key!("cam-programs-choose-folder-hint") },
                ),
                button(
                    &self.codes.open_folder,
                    &Face { word: key!("cam-programs-open-folder"), hint: key!("cam-programs-open-folder-hint") },
                ),
                button(&self.codes.add, &Face { word: key!("cam-programs-add"), hint: key!("cam-programs-add-hint") }),
                button(
                    &self.codes.write_all,
                    &Face { word: key!("cam-programs-write-all"), hint: key!("cam-programs-write-all-hint") },
                ),
            ]),
            UiRow::Columns(ColumnsRow { id: self.codes.columns.clone(), columns }),
        ]
    }

    /// Of a program: its name, its number, whether it writes the whole setup, its operations ticked; write - over an
    /// old copy too where one of its operations cuts one - and remove.
    fn program_rows(&self, section: &CamSection, read: &RowsRead<'_>, of: ProgramOf) -> Vec<UiRow> {
        let Some(held) = record_of(section, of) else {
            return vec![UiRow::Note(Phrase::new(key!("cam-programs-how")))];
        };
        let name = match &held.name {
            Some(Name::Given(text)) => DisplayName::Given(text.clone()),
            Some(Name::Auto(_)) | None => DisplayName::Made(program_name(section, &held)),
        };
        let whole = match held.ops {
            ProgramOps::Whole => Lit::On,
            ProgramOps::Chosen(_) => Lit::Off,
        };
        let mut rows = vec![
            UiRow::Name(NameRow {
                id: self.codes.name.clone(),
                caption: builtin(key!("cam-program-name")),
                name,
                empty: NameEmpty::Given,
            }),
            UiRow::Number(NumberRow {
                id: self.codes.number.clone(),
                caption: builtin(key!("cam-program-number")),
                value: f64::from(held.number.get()),
                spec: crate::tool_parts::count_spec(ProgramNumber::LAST),
            }),
            UiRow::Toggle(ToggleRow {
                id: self.codes.whole.clone(),
                word: builtin(key!("cam-program-whole")),
                is: whole,
                hint: Some(builtin(key!("cam-program-whole-hint"))),
            }),
            UiRow::List(list_of(&self.codes.operations, operation_items(section, &held))),
        ];
        let mut presses = vec![button(
            &self.codes.write,
            &Face { word: key!("cam-program-write"), hint: key!("cam-program-write-hint") },
        )];
        let plan = section.program_plans().into_iter().find(|plan| plan.of == of);
        let entries =
            plan.iter().flat_map(|plan| &plan.files).filter_map(|file| section.operation_entry(file.operation));
        if entries.into_iter().any(|entry| read.old_copy(entry).is_some()) {
            presses.push(button(
                &self.codes.write_old,
                &Face { word: key!("cam-write-as-copied"), hint: key!("cam-program-write-old-hint") },
            ));
        }
        presses.push(button(
            &self.codes.sheet,
            &Face { word: key!("cam-menu-write-sheet"), hint: key!("cam-menu-write-sheet-hint") },
        ));
        if matches!(of, ProgramOf::Made(_)) {
            presses.push(button(
                &self.codes.remove,
                &Face { word: key!("cam-program-remove"), hint: key!("cam-program-remove-hint") },
            ));
        }
        rows.push(buttons(presses));
        rows
    }

    /// Of a file: its text line by line, or why it is not written.
    fn file_rows(&self, made: &ProgramsMade, at: FileAt) -> Vec<UiRow> {
        let mut files = made.programs.iter().filter(|program| program.of == at.of).flat_map(|program| &program.files);
        let Some(file) = files.find(|file| file.operation == at.operation) else {
            return vec![UiRow::Note(Phrase::new(key!("cam-programs-how")))];
        };
        match &file.made {
            Ok(bytes) => vec![
                UiRow::Note(Phrase::new(key!("cam-program-file-lines")).with("count", Arg::count(bytes.lines.len()))),
                UiRow::Code(CodeRow { id: self.codes.text.clone(), lines: std::sync::Arc::clone(&bytes.lines) }),
            ],
            Err(why) => vec![UiRow::Say(Notice { tone: Tone::Refusal, phrase: why.clone() })],
        }
    }

    /// WHAT AN EVENT OF THE WINDOW ASKS; `None` for an event of another panel.
    pub(crate) fn event(&self, event: &UiEvent, view: &BenchView<'_>, of: WindowOf<'_>) -> Option<Vec<BenchAsk>> {
        let section = of.section;
        let shown = self.desk(view).shown;
        let program = shown.map(|shown| match shown {
            Shown::Program(program) => program,
            Shown::File(at) => at.of,
        });
        let change = |change: &dyn Fn(NcProgram) -> NcProgram| -> Option<Vec<BenchAsk>> {
            let of = program?;
            let changed = change(record_of(section, of)?);
            Some(program_request(&self.bench, section, ProgramSent { of, program: &changed }).into_iter().collect())
        };
        match event {
            UiEvent::ListPicked(picked) if picked.row == self.codes.tree => {
                self.desk(view).shown = shown_of(section, picked);
                Some(Vec::new())
            }
            UiEvent::ListTicked(picked) if picked.row == self.codes.operations => {
                let id = OperationId::of_raw(picked.item.number(OPERATION_ROW)?);
                change(&|held| NcProgram { ops: ticked(section, &held, id), ..held })
            }
            UiEvent::Renamed(renamed) if renamed.row == self.codes.name => {
                let name =
                    Some(renamed.text.trim()).filter(|text| !text.is_empty()).map(|text| Name::Given(text.to_owned()));
                change(&|held| NcProgram { name: name.clone(), ..held })
            }
            UiEvent::Numbered(numbered) if numbered.row == self.codes.number => {
                let number = qymcad_value::count_of(
                    numbered.value,
                    qymcad_value::CountRange { min: 1, max: ProgramNumber::LAST },
                )
                .and_then(ProgramNumber::new);
                let Some(number) = number else {
                    return Some(vec![said(&crate::program_asks::ProgramSaid::NoNumber)]);
                };
                change(&|held| NcProgram { number, ..held })
            }
            UiEvent::Toggled(toggled) if toggled.row == self.codes.whole => {
                let ops = match toggled.is {
                    Lit::On => ProgramOps::Whole,
                    Lit::Off => ProgramOps::Chosen(Vec::new()),
                };
                change(&|held| NcProgram { ops: whole_or_all(section, held.setup, ops.clone()), ..held })
            }
            UiEvent::Button(code) => self.pressed(code, view, of, program),
            UiEvent::FolderChosen(chosen) if chosen.row == self.codes.folder => {
                Some(vec![self.folder_chosen(view, &chosen.folder)])
            }
            UiEvent::ListPicked(_)
            | UiEvent::ListTicked(_)
            | UiEvent::Renamed(_)
            | UiEvent::Numbered(_)
            | UiEvent::Toggled(_)
            | UiEvent::FolderChosen(_)
            | UiEvent::ChoiceMade(_)
            | UiEvent::ListOpened(_)
            | UiEvent::ListDeleted(_)
            | UiEvent::ListPressed(_)
            | UiEvent::ListChosen(_)
            | UiEvent::TextGiven(_)
            | UiEvent::ListCarried(_)
            | UiEvent::ListCarriedOut(_) => None,
        }
    }

    /// The button of the window `code` names; `None` for a button of another panel.
    fn button(&self, code: &RowCode) -> Option<Button> {
        Button::ALL.into_iter().find(|button| self.code_of(*button) == code)
    }

    /// The code of the row of `button`.
    fn code_of(&self, button: Button) -> &RowCode {
        match button {
            Button::Write => &self.codes.write,
            Button::WriteOld => &self.codes.write_old,
            Button::Sheet => &self.codes.sheet,
            Button::WriteAll => &self.codes.write_all,
            Button::Folder => &self.codes.folder,
            Button::OpenFolder => &self.codes.open_folder,
            Button::Add => &self.codes.add,
            Button::Remove => &self.codes.remove,
        }
    }

    /// What a button of the window asks; `None` for a button of another panel.
    fn pressed(
        &self,
        code: &RowCode,
        view: &BenchView<'_>,
        of: WindowOf<'_>,
        program: Option<ProgramOf>,
    ) -> Option<Vec<BenchAsk>> {
        let section = of.section;
        let chosen = || program.into_iter().collect();
        let ask = match self.button(code)? {
            Button::Write => {
                let old = self.desk(view).old;
                self.written(view, of, &Writes { programs: chosen(), old })
            }
            Button::WriteOld => {
                self.desk(view).old = OldCopy::Written;
                self.written(view, of, &Writes { programs: chosen(), old: OldCopy::Written })
            }
            Button::Sheet => {
                let setup = program.and_then(|program| record_of(section, program)).map(|held| held.setup)?;
                self.sheet_written(view, of, setup)
            }
            Button::WriteAll => {
                let old = self.desk(view).old;
                let programs = section.program_plans().into_iter().map(|plan| plan.of).collect();
                self.written(view, of, &Writes { programs, old })
            }
            Button::Folder => {
                let start = folder_of(section, view).or_else(|| view.file?.parent().map(std::path::Path::to_path_buf));
                BenchAsk::ChooseFolder(FolderAsk { bench: self.bench.clone(), row: self.codes.folder.clone(), start })
            }
            Button::OpenFolder => match folder_of(section, view) {
                Some(folder) => BenchAsk::ShowFolder(folder),
                None => BenchAsk::Say(Notice::of(&folder_missing(view))),
            },
            Button::Add => self.added(section, program)?,
            Button::Remove => {
                let Some(ProgramOf::Made(id)) = program else { return Some(Vec::new()) };
                let put = crate::named::put_of(crate::named::Named { id, sort: crate::named::ProgramSort::Program })?;
                BenchAsk::Section(crate::named::request_on(
                    &self.bench,
                    crate::section::CamStep::RemoveProgram,
                    vec![put],
                )?)
            }
        };
        Some(vec![ask])
    }

    /// The program asked made on the setup of `program`, or on the active setup: whole, numbered after the last.
    fn added(&self, section: &CamSection, program: Option<ProgramOf>) -> Option<BenchAsk> {
        let setup = program
            .and_then(|program| record_of(section, program))
            .map(|held| held.setup)
            .or_else(|| section.active_setup().map(|entry| entry.id))?;
        let fresh = NcProgram { name: None, setup, ops: ProgramOps::Whole, number: section.next_program_number() };
        let sent = ProgramSent { of: ProgramOf::Implicit(setup), program: &fresh };
        program_request(&self.bench, section, sent)
    }

    /// WHAT WRITING THE SETUP SHEET OF `setup` ASKS: its file written into the folder of programs, asked over one of
    /// its name; with no folder yet, the folder asked first and the press made again; why not yet, in words.
    pub(crate) fn sheet_written(&self, view: &BenchView<'_>, of: WindowOf<'_>, setup: SetupId) -> BenchAsk {
        let Some(folder) = folder_of(of.section, view) else { return self.folder_asked(view) };
        match crate::setup_sheet::sheet_file(view, of.own, of.section, setup) {
            Ok(file) => BenchAsk::WriteInto(WriteInto { files: vec![file], folder, replace: Replace::Asked }),
            Err(refusal) => BenchAsk::Say(Notice::of(&refusal)),
        }
    }

    /// The folder of programs asked of the person, or why not: a project not saved has no place to keep it beside.
    fn folder_asked(&self, view: &BenchView<'_>) -> BenchAsk {
        if view.file.is_none() {
            return BenchAsk::Say(Notice::of(&folder_missing(view)));
        }
        let start = view.file.and_then(std::path::Path::parent).map(std::path::Path::to_path_buf);
        BenchAsk::ChooseFolder(FolderAsk { bench: self.bench.clone(), row: self.codes.folder.clone(), start })
    }

    /// The folder `chosen` made the folder of programs, beside the project file; why not, in words.
    fn folder_chosen(&self, view: &BenchView<'_>, chosen: &std::path::Path) -> BenchAsk {
        let Some(project) = view.file.and_then(std::path::Path::parent) else {
            return BenchAsk::Say(Notice::of(&folder_missing(view)));
        };
        match ProgramsFolder::beside(qymcad_cam::FolderChosen { project, chosen })
            .and_then(|folder| folder_request(&self.bench, &folder))
        {
            Some(ask) => ask,
            None => BenchAsk::Say(Notice::of(&told(&qymcad_cam::CamRefusal::FolderNotBeside))),
        }
    }

    /// WHAT WRITING `writes` ASKS: every file of its programs, made already, written by the export's job into the
    /// folder of programs, those that stand written left out; a program is written whole or not at all - one file
    /// refused, being made or over an old copy not asked for refuses it in words, naming the operation, before a
    /// folder is asked for.
    fn written(&self, view: &BenchView<'_>, of: WindowOf<'_>, writes: &Writes) -> BenchAsk {
        let made = match programs_seen(of.section, from_of(view, of.own), view) {
            Seen::Ready(made) => made,
            Seen::Waiting => {
                return BenchAsk::Say(Notice { tone: Tone::Info, phrase: Phrase::new(key!("cam-programs-making")) });
            }
            Seen::Refused(phrase) => return BenchAsk::Say(Notice { tone: Tone::Refusal, phrase }),
        };
        let read = RowsRead::of(view, &RowsOf { bench: &self.bench, own: of.own }, of.section);
        if let Some(refused) = write_refused(&made, &read, of.section, writes) {
            return BenchAsk::Say(Notice::of(&refused));
        }
        // no folder yet: it is asked first, and the press made again
        let Some(folder) = folder_of(of.section, view) else { return self.folder_asked(view) };
        let stands = match disk_seen(&made, Some(&folder), view) {
            Seen::Ready(stands) => Some(stands),
            Seen::Waiting | Seen::Refused(_) => None,
        };
        let Unwritten { files, changed } = unwritten(&made, stands.as_deref(), writes);
        if files.is_empty() {
            return BenchAsk::Say(Notice { tone: Tone::Info, phrase: Phrase::new(key!("cam-programs-all-written")) });
        }
        // the window showed every stale file it replaces as out of date; a file changed outside the program, or a
        // state not read yet, asks first
        let replace = match stands {
            None => Replace::Asked,
            Some(_) if changed.is_empty() => Replace::Shown,
            Some(_) => Replace::Changed { names: changed },
        };
        BenchAsk::WriteInto(WriteInto { files, folder, replace })
    }
}

/// The files a press writes, and the names of those among them changed outside the program.
struct Unwritten {
    files: Vec<BenchFile>,
    changed: Vec<String>,
}

/// THE FILES OF THE PROGRAMS `writes` CHOOSES THAT A PRESS WRITES: every one made, but those that stand written in the
/// folder as `stands` says - in the order of every file of `made`; all of them while the folder is not read yet. Those
/// changed outside the program are named for the question.
fn unwritten(made: &ProgramsMade, stands: Option<&[FileStands]>, writes: &Writes) -> Unwritten {
    let mut out = Unwritten { files: Vec::new(), changed: Vec::new() };
    let mut place = 0;
    for program in made.programs.iter() {
        let chosen = writes.programs.contains(&program.of);
        for file in &program.files {
            let now = stands.and_then(|stands| stands.get(place)).copied();
            place += 1;
            if let Ok(bytes) = &file.made
                && chosen
                && now != Some(FileStands::Written)
            {
                if now == Some(FileStands::ChangedOutside) {
                    out.changed.push(bytes.file.stem.with_extension(&bytes.file.extension));
                }
                out.files.push((*bytes.file).clone());
            }
        }
    }
    out
}

/// WHY THE PROGRAMS `writes` CHOOSES ARE NOT WRITTEN: the first file of them refused, or cutting an old copy not asked
/// for, naming its operation; `None` when every one may be written.
fn write_refused(made: &ProgramsMade, read: &RowsRead<'_>, section: &CamSection, writes: &Writes) -> Option<Refusal> {
    let chosen = made.programs.iter().filter(|program| writes.programs.contains(&program.of));
    chosen.flat_map(|program| &program.files).find_map(|file| {
        if let Err(why) = &file.made {
            let operation = operation_said(section, file.operation);
            return Some(told(&OutputSaid::NotWritten { operation, why: why.clone() }));
        }
        let entry = section.operation_entry(file.operation)?;
        let old = read.old_copy(entry).filter(|_| writes.old == OldCopy::Refused)?;
        Some(told(&OutputSaid::OldCopy { why: old.phrase }))
    })
}

/// The programs a press writes, and whether over an old copy.
struct Writes {
    programs: Vec<ProgramOf>,
    old: OldCopy,
}

/// Where the programs are made from, for the section `own` of the view.
fn from_of<'a>(view: &BenchView<'a>, own: &OwnSection) -> ProgramsFrom<'a> {
    ProgramsFrom { sides: view.doc.section(own.code()), shelves: view.shelves }
}

/// A refusal said.
fn said(refusal: &dyn Said) -> BenchAsk {
    BenchAsk::Say(Notice::of(&told(refusal)))
}

/// What the tree is laid from.
#[derive(Clone, Copy)]
struct TreeOf<'a> {
    section: &'a CamSection,
    made: &'a ProgramsMade,
    /// How every file stands, in order; `None` while it is being looked at.
    stands: Option<&'a [FileStands]>,
    shown: Option<Shown>,
}

/// THE ITEMS OF THE TREE: each program, its files under it with their O-number and how they stand; a program says the
/// worst of its files.
fn tree_items(tree: TreeOf<'_>) -> Vec<ListItem> {
    let mut items = Vec::new();
    let mut place = 0;
    for (index, program) in tree.made.programs.iter().enumerate() {
        let Some(held) = record_of(tree.section, program.of) else { continue };
        let Some(id) = RowCode::numbered(PROGRAM_ROW, u64::try_from(index).unwrap_or(u64::MAX)) else { continue };
        let mut row = plain(id, program_name(tree.section, &held));
        row.lit = crate::window_rows::lit_for(&Shown::Program(program.of), tree.shown.as_ref());
        row.extras.place = if program.files.is_empty() { ItemPlace::at(0) } else { ItemPlace::over(0) };
        row.extras.cells = vec![qymcad_tool::ItemCell { words: number_words(held.number.get()), hint: None }];
        let mut worst: Option<ItemState> = None;
        let mut under = Vec::new();
        for file in &program.files {
            let stands = tree.stands.and_then(|stands| stands.get(place).copied());
            let at = place;
            place += 1;
            let Some(id) = RowCode::numbered(FILE_ROW, u64::try_from(at).unwrap_or(u64::MAX)) else { continue };
            let state = state_of(file, stands);
            if worst.as_ref().is_none_or(|was| rank(state.state) > rank(was.state)) {
                worst = Some(state.clone());
            }
            let text = match &file.made {
                Ok(bytes) => Phrase::new(key!("choice-named"))
                    .with("name", Arg::Text(bytes.file.stem.with_extension(&bytes.file.extension))),
                Err(_) => operation_said(tree.section, file.operation),
            };
            let mut item = plain(id, text);
            item.lit = crate::window_rows::lit_for(
                &Shown::File(FileAt { of: program.of, operation: file.operation }),
                tree.shown.as_ref(),
            );
            item.extras.place = ItemPlace::at(1);
            item.extras.state = Some(state);
            if let Ok(bytes) = &file.made {
                item.extras.cells = vec![qymcad_tool::ItemCell { words: number_words(bytes.number), hint: None }];
            }
            under.push(item);
        }
        row.extras.state = worst;
        items.push(row);
        items.extend(under);
    }
    items
}

/// The words of an O-number.
fn number_words(number: u32) -> Phrase {
    Phrase::new(key!("cam-program-o-number")).with("number", Arg::count(number))
}

/// How a file stands, said on its row: written, out of date, changed outside the program, never written, refused with
/// why, or no folder yet.
fn state_of(file: &FileMade, stands: Option<FileStands>) -> ItemState {
    let says = |state, word| ItemState { state, said: Phrase::new(word) };
    if let Err(why) = &file.made {
        return ItemState { state: WorkState::Refused, said: why.clone() };
    }
    match stands {
        Some(FileStands::Written) => says(WorkState::Ready, key!("cam-program-written")),
        Some(FileStands::OutOfDate) => says(WorkState::Outdated, key!("cam-program-out-of-date")),
        Some(FileStands::ChangedOutside) => says(WorkState::Warned, key!("cam-program-changed-outside")),
        Some(FileStands::NotWritten) => says(WorkState::Warned, key!("cam-program-not-written")),
        Some(FileStands::NoFolder) => says(WorkState::Warned, key!("cam-programs-folder-none")),
        Some(FileStands::Refused) => says(WorkState::Refused, key!("cam-program-refused")),
        None => says(WorkState::Computing, key!("cam-programs-making")),
    }
}

/// How much a state of a file says over another: what its program says of them.
fn rank(state: WorkState) -> u8 {
    match state {
        WorkState::Suppressed => 0,
        WorkState::Ready => 1,
        WorkState::Computing => 2,
        WorkState::Warned => 3,
        WorkState::Outdated => 4,
        WorkState::Refused => 5,
    }
}

/// The row of the tree `picked` names: a program by its place, a file by its place among every file.
fn shown_of(section: &CamSection, picked: &ListPicked) -> Option<Shown> {
    let plans = section.program_plans();
    if let Some(index) = picked.item.number(PROGRAM_ROW) {
        return plans.get(usize::try_from(index).ok()?).map(|plan| Shown::Program(plan.of));
    }
    let index = usize::try_from(picked.item.number(FILE_ROW)?).ok()?;
    let mut files = plans
        .iter()
        .flat_map(|plan| plan.files.iter().map(move |file| FileAt { of: plan.of, operation: file.operation }));
    files.nth(index).map(Shown::File)
}

/// The folder of programs on this machine: the one chosen, beside the project file; none for a project never saved or
/// no folder chosen.
fn folder_of(section: &CamSection, view: &BenchView<'_>) -> Option<PathBuf> {
    let project = view.file?.parent()?;
    section.programs_folder()?.under(project)
}

/// Why no folder of programs stands: the project never saved, or none chosen.
fn folder_missing(view: &BenchView<'_>) -> Refusal {
    let said = if view.file.is_none() { FolderSaid::Unsaved } else { FolderSaid::None };
    told(&said)
}

/// Why there is no folder of programs.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum FolderSaid {
    /// The project was never saved: the folder is kept beside its file.
    Unsaved,
    /// None was chosen.
    None,
}

impl Said for FolderSaid {
    fn phrase(&self) -> Phrase {
        match self {
            FolderSaid::Unsaved => Phrase::new(key!("cam-programs-folder-unsaved")),
            FolderSaid::None => Phrase::new(key!("cam-programs-folder-none")),
        }
    }

    fn tone(&self) -> Tone {
        match self {
            FolderSaid::Unsaved | FolderSaid::None => Tone::Refusal,
        }
    }
}

/// The words of the folder: its path, or why there is none.
fn folder_words(section: &CamSection, view: &BenchView<'_>) -> Phrase {
    match folder_of(section, view) {
        Some(path) => Phrase::new(key!("cam-programs-folder-is")).with("folder", Arg::path(&path)),
        None => folder_missing(view).phrase(),
    }
}

impl crate::doc_desk::OfDocument for Desk {
    fn document(&self) -> u64 {
        self.document
    }

    fn fresh(document: u64) -> Desk {
        Desk { document, ..Desk::default() }
    }
}
