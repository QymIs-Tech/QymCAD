//! THE WINDOW "PROGRAMS": every program of the document as a tree - a program over its files, each with its O-number
//! and how it stands in the folder of programs (written, out of date, never written, refused with why) - and beside it
//! what is chosen: of a program its name, its first number and its operations ticked; of a file its text, line by
//! line with the numbers of its lines. Under them the folder of programs and the buttons that write. The one job owned
//! here: what stands in the window and what a press of it asks. The programs are made and compared by
//! [`crate::programs`]; a change of a program is a step of the section ([`crate::program_asks`]); a file is written by
//! the export's job ([`qymcad_tool::BenchAsk::WriteInto`]), never here.

use std::collections::BTreeSet;
use std::num::NonZeroU8;
use std::path::PathBuf;
use std::sync::{Mutex, MutexGuard};

use qymcad_cam::{
    CamSection, CopyCut, NcProgram, OperationEntry, OperationId, ProgramFile, ProgramNumber, ProgramOf, ProgramOps,
    ProgramPlan, ProgramsFolder, SetupId,
};
use qymcad_doc::{Name, Refusal};
use qymcad_phrase::{Arg, DisplayName, Notice, Phrase, Said, Tone, key};
use qymcad_tool::kit::{KitFault, builtin};
use qymcad_tool::{
    BenchAsk, BenchView, CodeRow, Column, ColumnHeight, ColumnsRow, DialogKey, FolderAsk, ListPicked, Lit, NameEmpty,
    NameRow, NumberRow, PanelCode, ProgressRow, ReadoutRow, Replace, RowCode, ToggleRow, UiEvent, UiRow, WorkbenchId,
    WriteInto, window_key,
};

use crate::derived::Seen;
use crate::kept::OwnSection;
use crate::setup_sheet::{DrawnPicture, SheetDrawn, SheetNot, SheetOf, SheetSaid, SheetWait};

use crate::kit::{KitAt, KitFrom};
use crate::marks::MachineRates;
use crate::program_asks::{ProgramSent, TREE, folder_request, program_request};
use crate::program_records::{OPERATION_ROW, operation_items, program_name, record_of, ticked, whole_or_all};
use crate::program_writes::{Asked, Unwritten, WriteAsked, WriteRead, Writes, unwritten, write_refused};
use crate::programs::{ProgramsMade, disk_seen, programs_seen};
use crate::programs_tree::{FILE_ROW, PROGRAM_ROW, TreeOf, tree_items};
use crate::row_state::{RowsOf, RowsRead};
use crate::section::told;
use crate::window_rows::{Face, button, buttons, list_of};

/// The code of the window among the panels of the Machining.
const PANEL: &str = "programs";
/// The share of the width the tree takes.
const TREE_SHARE: NonZeroU8 = Column::share(4);
/// The share of the width what is chosen takes.
const CHOSEN_SHARE: NonZeroU8 = Column::share(7);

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
    write_clashed: RowCode,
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
    /// Write the program chosen even where its paths strike a clamp or a part.
    WriteClashed,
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
    const ALL: [Self; 9] = [
        Self::Write,
        Self::WriteOld,
        Self::WriteClashed,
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
    /// What is written anyway: asked by the entry of the menu or the button that says so.
    asked: WriteAsked,
    /// The sheet asked while its paths or pictures were still being made: written as they stand.
    sheet: Option<SheetWait>,
}

/// What making the sheet answered: the request that writes its file or says why not, or how far it stands while it
/// is kept waiting.
enum SheetAsked {
    /// The file written, the folder asked, or the words why not.
    Ask(Box<BenchAsk>),
    /// Kept waiting, this far.
    Waits(SheetDrawn),
}

/// The sheet asked made: of which setup, and the pictures of it drawn so far.
struct SheetCall {
    setup: SetupId,
    pictures: Vec<DrawnPicture>,
}

/// A row of the tree.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Shown {
    /// A program.
    Program(ProgramOf),
    /// The file of an operation in a program.
    File(FileAt),
}

/// The file of `operation` in the program `of`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct FileAt {
    /// The program.
    pub(crate) of: ProgramOf,
    /// The operation.
    pub(crate) operation: OperationId,
    /// The copies of it.
    pub(crate) cut: CopyCut,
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
            write_clashed: RowCode::new("programs-write-clashed")?,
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
    /// what a press alone refuses written or not as `asked` says.
    pub(crate) fn opened(
        &self,
        view: &BenchView<'_>,
        section: &CamSection,
        on: OpenedOn,
        asked: WriteAsked,
    ) -> BenchAsk {
        let plans = section.program_plans();
        let shown = match on {
            OpenedOn::Setup(setup) => plans.iter().find(|plan| plan.setup == setup).map(|plan| Shown::Program(plan.of)),
            OpenedOn::Operation(operation) => plans
                .iter()
                .find_map(|plan| {
                    plan.files.iter().find(|file| file.operation == operation).map(|file| file_at(plan, file))
                })
                .map(Shown::File),
        };
        let mut desk = self.desk(view);
        desk.shown = shown;
        desk.asked = asked;
        BenchAsk::Dialog(self.key.clone())
    }

    /// THE ROWS OF THE WINDOW: the folder and the buttons on top, then the tree of programs and files beside what is
    /// chosen - the columns take all the height left, so a row laid under them would stand below the window.
    pub(crate) fn rows(&self, view: &BenchView<'_>, of: WindowOf<'_>) -> Vec<UiRow> {
        let desk = self.desk(view);
        let caution = UiRow::Say(Notice { tone: Tone::Warning, phrase: Phrase::new(crate::CAUTION) });
        let made = match programs_seen(of.section, KitFrom::of_view(view, of.own), view) {
            Seen::Ready(made) => made,
            Seen::Waiting => return vec![caution, UiRow::Note(Phrase::new(key!("cam-programs-making")))],
            Seen::Refused(phrase) => return vec![caution, UiRow::Say(Notice { tone: Tone::Refusal, phrase })],
        };
        let folder = folder_of(of.section, view);
        let stands = match disk_seen(&made, folder.as_deref(), view) {
            Seen::Ready(stands) => Some(stands),
            Seen::Waiting | Seen::Refused(_) => None,
        };
        let plans = of.own.programs_of(of.section);
        let items = tree_items(TreeOf {
            section: of.section,
            plans: &plans,
            made: &made,
            stands: stands.as_deref(),
            shown: desk.shown,
        });
        let tree = UiRow::List(list_of(&self.codes.tree, items));
        let read = RowsRead::of(view, &RowsOf { bench: &self.bench, own: of.own }, of.section);
        let beside = match desk.shown {
            Some(Shown::Program(program)) => Column {
                share: CHOSEN_SHARE,
                rows: self.program_rows(of.section, &read, program, KitFrom::of_view(view, of.own)),
                height: ColumnHeight::Scrolled,
            },
            // the text of the file scrolls itself
            Some(Shown::File(at)) => {
                Column { share: CHOSEN_SHARE, rows: self.file_rows(&made, at), height: ColumnHeight::Held }
            }
            None => Column {
                share: CHOSEN_SHARE,
                rows: vec![UiRow::Note(Phrase::new(key!("cam-programs-how")))],
                height: ColumnHeight::Scrolled,
            },
        };
        let columns = vec![Column { share: TREE_SHARE, rows: vec![tree], height: ColumnHeight::Held }, beside];
        vec![
            caution,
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
    /// old copy too where one of its operations cuts one, and with clashes where a path of it strikes a clamp or a
    /// part - and remove; the machine of its setup read from `from`.
    fn program_rows(&self, section: &CamSection, read: &RowsRead<'_>, of: ProgramOf, from: KitFrom<'_>) -> Vec<UiRow> {
        let plans = from.own.programs_of(section);
        let Some(held) = record_of(section, &plans, of) else {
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
                value: Some(f64::from(held.number.get())),
                spec: crate::tool_parts::count_spec(ProgramNumber::LAST),
                empty: qymcad_tool::NumberEmpty::Refused,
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
        let files = plans.iter().filter(|plan| plan.of == of).flat_map(|plan| &plan.files);
        let written: BTreeSet<OperationId> = files.map(|file| file.operation).collect();
        let entries: Vec<_> = section.operations().filter(|entry| written.contains(&entry.id)).collect();
        if entries.iter().any(|entry| read.old_copy(*entry).is_some()) {
            presses.push(button(
                &self.codes.write_old,
                &Face { word: key!("cam-write-as-copied"), hint: key!("cam-program-write-old-hint") },
            ));
        }
        let flying = MachineRates::default().flying(section, KitAt { setup: held.setup, from });
        let clashed = |entry: &OperationEntry<'_>| {
            flying.as_ref().is_some_and(|flying| matches!(read.clashed(*entry, flying), Seen::Ready(Some(_))))
        };
        if entries.iter().any(clashed) {
            presses.push(button(
                &self.codes.write_clashed,
                &Face { word: key!("cam-write-clashed"), hint: key!("cam-program-write-clashed-hint") },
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
        let Some(file) = files.find(|file| file.operation == at.operation && file.cut == at.cut) else {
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
        let plans = of.own.programs_of(section);
        let shown = self.desk(view).shown;
        let program = shown.map(|shown| match shown {
            Shown::Program(program) => program,
            Shown::File(at) => at.of,
        });
        let change = |change: &dyn Fn(NcProgram) -> NcProgram| -> Option<Vec<BenchAsk>> {
            let of = program?;
            let changed = change(record_of(section, &plans, of)?);
            Some(program_request(&self.bench, section, ProgramSent { of, program: &changed }).into_iter().collect())
        };
        match event {
            UiEvent::ListPicked(picked) if picked.row == self.codes.tree => {
                self.desk(view).shown = shown_of(&plans, picked);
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
                let range = qymcad_value::CountRange { min: 1, max: ProgramNumber::LAST };
                let number =
                    numbered.value.and_then(|value| qymcad_value::count_of(value, range)).and_then(ProgramNumber::new);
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
            Button::WriteClashed => &self.codes.write_clashed,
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
        let plans = of.own.programs_of(section);
        let chosen = || program.into_iter().collect();
        let ask = match self.button(code)? {
            Button::Write => {
                let asked = self.desk(view).asked;
                self.written(view, of, &Writes { programs: chosen(), asked })
            }
            Button::WriteOld => {
                let asked = WriteAsked { old: Asked::Written, ..self.desk(view).asked };
                self.desk(view).asked = asked;
                self.written(view, of, &Writes { programs: chosen(), asked })
            }
            Button::WriteClashed => {
                // asked for this press alone: a path that strikes later is refused again
                let asked = WriteAsked { clashes: Asked::Written, ..self.desk(view).asked };
                self.written(view, of, &Writes { programs: chosen(), asked })
            }
            Button::Sheet => {
                let setup = program.and_then(|program| record_of(section, &plans, program)).map(|held| held.setup)?;
                self.sheet_written(view, of, setup)
            }
            Button::WriteAll => {
                let asked = self.desk(view).asked;
                let programs = plans.iter().map(|plan| plan.of).collect();
                self.written(view, of, &Writes { programs, asked })
            }
            Button::Folder => {
                let start = folder_of(section, view).or_else(|| view.file?.parent().map(std::path::Path::to_path_buf));
                BenchAsk::ChooseFolder(FolderAsk { bench: self.bench.clone(), row: self.codes.folder.clone(), start })
            }
            Button::OpenFolder => match folder_of(section, view) {
                Some(folder) => BenchAsk::ShowFolder(folder),
                None => BenchAsk::Say(Notice::of(&folder_missing(view))),
            },
            Button::Add => self.added(of, program)?,
            Button::Remove => {
                let Some(ProgramOf::Made(id)) = program else { return Some(Vec::new()) };
                let put = crate::named::put_of(crate::named::Named { id, sort: crate::named::ProgramSort::Program })?;
                BenchAsk::Section(crate::named::request_on(
                    &self.bench,
                    crate::cam_step::CamStep::RemoveProgram,
                    vec![put],
                )?)
            }
        };
        Some(vec![ask])
    }

    /// The program asked made on the setup of `program`, or on the active setup: whole, numbered after the last.
    fn added(&self, of: WindowOf<'_>, program: Option<ProgramOf>) -> Option<BenchAsk> {
        let section = of.section;
        let plans = of.own.programs_of(section);
        let setup = program
            .and_then(|program| record_of(section, &plans, program))
            .map(|held| held.setup)
            .or_else(|| section.active_setup().map(|entry| entry.id))?;
        let fresh = NcProgram { name: None, setup, ops: ProgramOps::Whole, number: ProgramNumber::after(&plans) };
        let sent = ProgramSent { of: ProgramOf::Implicit(setup), program: &fresh };
        program_request(&self.bench, section, sent)
    }

    /// WHAT WRITING THE SETUP SHEET OF `setup` ASKS: its file written into the folder of programs, asked over one of
    /// its name; with no folder yet, the folder asked first and the press made again; while its paths or pictures are
    /// still being made, the sheet kept waiting - its bar shown ([`ProgramsWindow::sheet_bar`]) and the file written
    /// as they stand ([`ProgramsWindow::ready`]); why not, in words. A press while the same sheet waits keeps the
    /// pictures already drawn; one while the sheet of another setup waits is refused and that one kept.
    pub(crate) fn sheet_written(&self, view: &BenchView<'_>, of: WindowOf<'_>, setup: SetupId) -> BenchAsk {
        let other = self.desk(view).sheet.as_ref().filter(|wait| wait.setup != setup).map(|wait| wait.drawn);
        if let Some(drawn) = other {
            // one sheet waits at a time: the other one is kept and said, nothing is let go unseen
            return BenchAsk::Say(Notice::of(&SheetSaid::Busy { drawn }));
        }
        let pictures = self.desk(view).sheet.take().map(|wait| wait.pictures).unwrap_or_default();
        match self.sheet_asked(view, of, SheetCall { setup, pictures }) {
            SheetAsked::Ask(ask) => *ask,
            SheetAsked::Waits(drawn) => BenchAsk::Say(Notice::of(&SheetNot::Drawing { drawn })),
        }
    }

    /// WHAT THE SHEET KEPT WAITING ASKS ONCE ITS PATHS AND PICTURES STAND: its file written, or why not, in words, and
    /// the sheet waits no more; nothing while they are still being made, or with no sheet waiting. The one place the
    /// sheet is made while it waits, once a frame: a picture the program hands is handed once. The folder of programs
    /// taken away meanwhile lets the sheet go with the words why: no chooser opens by itself.
    pub(crate) fn ready(&self, view: &BenchView<'_>, of: WindowOf<'_>) -> Vec<BenchAsk> {
        let Some(wait) = self.desk(view).sheet.take() else { return Vec::new() };
        if folder_of(of.section, view).is_none() {
            return vec![BenchAsk::Say(Notice::of(&folder_missing(view)))];
        }
        match self.sheet_asked(view, of, SheetCall { setup: wait.setup, pictures: wait.pictures }) {
            SheetAsked::Ask(ask) => vec![*ask],
            SheetAsked::Waits(_) => Vec::new(),
        }
    }

    /// Whether a sheet is kept waiting in the document of `view`.
    pub(crate) fn sheet_waits(&self, view: &BenchView<'_>) -> bool {
        self.desk(view).sheet.is_some()
    }

    /// THE SHEET `call` NAMES made with the pictures drawn so far: the request that writes its file, the folder asked
    /// where there is none, or why not; the sheet kept waiting where its paths or pictures are still being made.
    fn sheet_asked(&self, view: &BenchView<'_>, of: WindowOf<'_>, call: SheetCall) -> SheetAsked {
        let Some(folder) = folder_of(of.section, view) else {
            return SheetAsked::Ask(Box::new(self.folder_asked(view)));
        };
        let SheetCall { setup, mut pictures } = call;
        match crate::setup_sheet::sheet_file(view, of.own, of.section, SheetOf { setup, drawn: &mut pictures }) {
            Ok(file) => {
                let files = vec![file];
                SheetAsked::Ask(Box::new(BenchAsk::WriteInto(WriteInto { files, folder, replace: Replace::Asked })))
            }
            Err(SheetNot::Drawing { drawn: now }) => {
                self.desk(view).sheet = Some(SheetWait { setup, drawn: now, pictures });
                SheetAsked::Waits(now)
            }
            Err(refused) => SheetAsked::Ask(Box::new(BenchAsk::Say(Notice::of(&refused)))),
        }
    }

    /// THE BAR OF THE SHEET KEPT WAITING: how many of its paths and pictures stand; `None` with no sheet waiting.
    pub(crate) fn sheet_bar(&self, view: &BenchView<'_>) -> Option<UiRow> {
        let drawn = self.desk(view).sheet.as_ref()?.drawn;
        Some(UiRow::Progress(ProgressRow {
            caption: Phrase::new(key!("cam-sheet-drawing"))
                .with("done", Arg::count(drawn.done))
                .with("of", Arg::count(drawn.of)),
            done: drawn.done,
            of: drawn.of,
        }))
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
        let made = match programs_seen(of.section, KitFrom::of_view(view, of.own), view) {
            Seen::Ready(made) => made,
            Seen::Waiting => {
                return BenchAsk::Say(Notice { tone: Tone::Info, phrase: Phrase::new(key!("cam-programs-making")) });
            }
            Seen::Refused(phrase) => return BenchAsk::Say(Notice { tone: Tone::Refusal, phrase }),
        };
        let read = RowsRead::of(view, &RowsOf { bench: &self.bench, own: of.own }, of.section);
        let judged = WriteRead { rows: &read, section: of.section, from: KitFrom::of_view(view, of.own) };
        if let Some(refused) = write_refused(&made, &judged, writes) {
            return BenchAsk::Say(refused);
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

/// A refusal said.
fn said(refusal: &dyn Said) -> BenchAsk {
    BenchAsk::Say(Notice::of(&told(refusal)))
}

/// The file `file` of the program `plan`.
fn file_at(plan: &ProgramPlan, file: &ProgramFile) -> FileAt {
    FileAt { of: plan.of, operation: file.operation, cut: file.cut }
}

/// The row of the tree `picked` names: a program by its place, a file by its place among every file.
fn shown_of(plans: &[ProgramPlan], picked: &ListPicked) -> Option<Shown> {
    if let Some(index) = picked.item.number(PROGRAM_ROW) {
        return plans.get(usize::try_from(index).ok()?).map(|plan| Shown::Program(plan.of));
    }
    let index = usize::try_from(picked.item.number(FILE_ROW)?).ok()?;
    let mut files = plans.iter().flat_map(|plan| plan.files.iter().map(move |file| file_at(plan, file)));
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
