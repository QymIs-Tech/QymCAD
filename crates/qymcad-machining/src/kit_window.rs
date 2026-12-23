//! THE TAB OF THE MACHINES, OR OF THE CONTROLLERS, OF THE WINDOW OF THE LIBRARIES: the files of its kind in a list,
//! the card of the fields of the one chosen - read only for a built-in, edited in place for the person's own - or, by a
//! switch over it, the whole text of its file, the text alone while it does not read, and beside it the
//! program an operation of the plan would be written as with that text ([`crate::kit_sample`]). The one job owned here:
//! what stands in the window and what a press of it asks. What was typed and not written yet is kept here by file, so
//! another file chosen or the window closed loses nothing.

use std::collections::BTreeMap;
use std::num::NonZeroU8;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use qymcad_cam::{CamSection, OperationId};
use qymcad_doc::DocKey;
use qymcad_home::ResourceBytes;
use qymcad_notice::Notice;
use qymcad_phrase::{Arg, Phrase, key};
use qymcad_post::{Controller, ControllerShown, Machine};
use qymcad_tool::kit::{KitFault, builtin};
use qymcad_tool::{
    BenchAsk, BenchView, CodeRow, Column, ColumnHeight, ColumnsRow, ListItem, ListPicked, Lit, NameEmpty, RowCode,
    ShelfAsk, ShelfFile, ShelfFrom, ShelfItem, ShelfRef, TextGiven, TextRow, ToggleRow, UiEvent, UiRow,
};

use crate::card_fields::{CardLook, CardOf, CardPart, FieldGiven, Holds, NAME, Worded, field, part_rows};
use crate::controller_card::{controller_parts, controller_put};
use crate::derived::Seen;
use crate::kit::shelf_item;
use crate::kit_sample::{SampleAsk, sample_seen};
use crate::kit_text::{CopyFrom, KitFile, KitKind, KitTextSaid, TextFault, copy_of};
use crate::machine_card::{machine_parts, machine_put};
use crate::named::{name_of_operation, operation_name};
use crate::programs_window::WindowOf;
use crate::shelved::file_number;
use crate::window_rows::{Face, button, buttons, group, list_of, lit_for, plain};

/// The share of the width of the lists.
const LISTS_SHARE: NonZeroU8 = Column::share(3);
/// The share of the width of the text.
const TEXT_SHARE: NonZeroU8 = Column::share(7);
/// The share of the width of the sample.
const SAMPLE_SHARE: NonZeroU8 = Column::share(5);

/// The rows of the window, as their events name them.
#[derive(Clone, Debug)]
struct Codes {
    /// The lists of the files, by kind in the order of [`KitKind::ALL`].
    controllers: RowCode,
    machines: RowCode,
    /// The list of the operations a sample is made of.
    operations: RowCode,
    /// The text.
    text: RowCode,
    /// The sample.
    sample: RowCode,
    /// The parts beside each other.
    columns: RowCode,
    /// The switch from the card of the file to its text.
    file_text: RowCode,
    copy: RowCode,
    save: RowCode,
    revert: RowCode,
    delete: RowCode,
}

impl Codes {
    fn new() -> Result<Codes, KitFault> {
        Ok(Codes {
            controllers: RowCode::new("kits-controllers")?,
            machines: RowCode::new("kits-machines")?,
            operations: RowCode::new("kits-operations")?,
            text: RowCode::new("kits-text")?,
            sample: RowCode::new("kits-sample")?,
            columns: RowCode::new("kits-columns")?,
            file_text: RowCode::new("kits-file-text")?,
            copy: RowCode::new("kits-copy")?,
            save: RowCode::new("kits-save")?,
            revert: RowCode::new("kits-revert")?,
            delete: RowCode::new("kits-delete")?,
        })
    }

    /// The list of the files of `kind`.
    fn list(&self, kind: KitKind) -> &RowCode {
        match kind {
            KitKind::Controller => &self.controllers,
            KitKind::Machine => &self.machines,
        }
    }
}

/// The beginning of the code of an item of a list of the window: its place in the list, or the number of its operation,
/// follows.
const ITEM: &str = "kit-";

/// The tab of the files of one kind: the machines, or the controllers.
#[derive(Debug)]
pub(crate) struct KitWindow {
    /// The kind of the files it shows.
    kind: KitKind,
    codes: Codes,
    desk: Mutex<Desk>,
}

/// What the person has on the desk of the window.
#[derive(Debug, Default)]
struct Desk {
    /// The file chosen; the first of the kind before one is.
    chosen: Option<FileRef>,
    /// The copy asked to be written: chosen once the shelf holds it, so a copy refused moves nothing.
    awaited: Option<FileRef>,
    /// The file asked to be deleted: what was typed into it goes with it, once the shelf holds it no more.
    deleting: Option<FileRef>,
    /// What was typed and is not written yet, by file.
    drafts: BTreeMap<FileRef, Arc<str>>,
    /// The operation the sample is of; the first of the plan before one is chosen.
    operation: Option<OperationId>,
    /// What the middle of the window shows of a file that reads.
    middle: Middle,
    /// The text read last.
    read: Option<ReadText>,
    /// The sample made last.
    sample: Option<Sample>,
}

/// What the middle of the window shows of a file that reads.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum Middle {
    /// The card of its fields.
    #[default]
    Card,
    /// The whole text of the file.
    Text,
}

/// A file of the window.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
struct FileRef {
    kind: KitKind,
    id: qymcad_home::ResourceId,
}

impl FileRef {
    /// What names the text of the file among the texts.
    fn text_key(&self) -> String {
        format!("{:?}/{}", self.kind, self.id.as_str())
    }

    /// The file as the shelf names it.
    fn on_shelf(&self) -> ShelfRef {
        ShelfRef { kind: self.kind.resource(), id: self.id.clone() }
    }
}

/// A text read, kept so it is read once however many frames show it.
#[derive(Clone, Debug)]
struct ReadText {
    kind: KitKind,
    text: Arc<str>,
    read: Result<Arc<KitFile>, TextFault>,
}

/// A sample of a program and what it is of.
#[derive(Clone, Debug)]
struct Sample {
    of: SampledWhat,
    lines: Arc<[String]>,
}

/// What a sample is of: the sample made last stays for it while its text does not read, or the next is being made.
#[derive(Clone, Debug, PartialEq)]
struct SampledWhat {
    file: FileRef,
    operation: OperationId,
    doc: DocKey,
}

/// The file chosen as the window shows it.
struct Shown<'a> {
    file: FileRef,
    item: &'a ShelfItem,
    /// The text of the file on the disk.
    saved: Arc<str>,
    /// The text as it stands in the window.
    text: Arc<str>,
}

/// A file of the window and its item on the shelf.
struct Chosen<'a> {
    file: FileRef,
    item: &'a ShelfItem,
}

/// Every file of `kind`, as the shelf lists them.
fn files<'a>(view: &BenchView<'a>, kind: KitKind) -> impl Iterator<Item = Chosen<'a>> + use<'a> {
    let items = view.shelves.items(kind.resource()).iter();
    items.map(move |item| Chosen { file: FileRef { kind, id: item.id.clone() }, item })
}

/// The text of the file of `item`; nothing for a folder, which no kind of the window is.
fn text_of(item: &ShelfItem) -> Arc<str> {
    match &item.bytes {
        ResourceBytes::File(bytes) => Arc::from(String::from_utf8_lossy(bytes)),
        ResourceBytes::Folder(_) => Arc::from(""),
    }
}

impl Desk {
    /// The file of `kind` chosen with its text; the first of the kind when none is chosen or the one chosen is gone.
    fn shown<'a>(&mut self, view: &BenchView<'a>, kind: KitKind) -> Option<Shown<'a>> {
        let held = |file: &FileRef| shelf_item(view.shelves, file.kind.resource(), &file.id);
        // a draft that says what its file says is no draft: the file written, or typed back. One of a file that is not
        // on the shelf stays: the file broken outside the program is back when it reads again
        self.drafts.retain(|file, draft| held(file).is_none_or(|item| text_of(item) != *draft));
        if let Some(gone) = self.deleting.take_if(|file| held(file).is_none()) {
            self.drafts.remove(&gone);
        }
        if let Some(copy) = self.awaited.take_if(|copy| held(copy).is_some()) {
            self.chosen = Some(copy);
        }
        let chosen = self.chosen.as_ref().and_then(|file| Some(Chosen { file: file.clone(), item: held(file)? }));
        let Chosen { file, item } = chosen.or_else(|| files(view, kind).next())?;
        let saved = text_of(item);
        let text = self.drafts.get(&file).map_or_else(|| Arc::clone(&saved), Arc::clone);
        Some(Shown { file, item, saved, text })
    }

    /// The text of `shown` read, once for a text.
    fn read(&mut self, shown: &Shown<'_>) -> Result<Arc<KitFile>, TextFault> {
        let kind = shown.file.kind;
        if let Some(kept) = self.read.as_ref().filter(|kept| kept.kind == kind && kept.text == shown.text) {
            return kept.read.clone();
        }
        let read = KitFile::read(kind, &shown.text).map(Arc::new);
        self.read = Some(ReadText { kind, text: Arc::clone(&shown.text), read: read.clone() });
        read
    }
}

impl KitWindow {
    /// The tab of the files of `kind`, nothing chosen.
    ///
    /// # Errors
    ///
    /// A code of the window that is no code.
    pub(crate) fn new(kind: KitKind) -> Result<KitWindow, KitFault> {
        Ok(KitWindow { kind, codes: Codes::new()?, desk: Mutex::default() })
    }

    /// The desk; one a panic left is read as it stands.
    fn desk(&self) -> MutexGuard<'_, Desk> {
        self.desk.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// THE ROWS OF THE WINDOW: the lists, the text and the sample beside each other.
    pub(crate) fn rows(&self, view: &BenchView<'_>, of: WindowOf<'_>) -> Vec<UiRow> {
        let mut desk = self.desk();
        let desk = &mut *desk;
        let Some(shown) = desk.shown(view, self.kind) else { return Vec::new() };
        let read = desk.read(&shown);
        let lists = self.lists(desk, view, &Listed { shown: &shown, section: of.section });
        let sample = self.sample(desk, view, &Sampled { shown: &shown, of, read: &read });
        let file = self.file(&Standing { shown: &shown, read: &read, middle: desk.middle }, view);
        // the lists are short; the sample scrolls itself
        let columns = vec![
            Column { share: LISTS_SHARE, rows: lists, height: ColumnHeight::Scrolled },
            file,
            Column { share: SAMPLE_SHARE, rows: sample, height: ColumnHeight::Held },
        ];
        vec![UiRow::Columns(ColumnsRow { id: self.codes.columns.clone(), columns })]
    }

    /// The files of the kind of the tab, and the operations a sample is made of.
    fn lists(&self, desk: &Desk, view: &BenchView<'_>, listed: &Listed<'_>) -> Vec<UiRow> {
        let kind = self.kind;
        let items = view.shelves.items(kind.resource()).iter().zip(0_u64..).filter_map(|(item, place)| {
            let file = FileRef { kind, id: item.id.clone() };
            let unsaved = desk.drafts.contains_key(&file).then(|| Phrase::new(key!("cam-kit-unsaved")));
            let name = Phrase::new(key!("choice-named")).with("name", Arg::from(item.name.clone()));
            let mut row = plain(RowCode::numbered(ITEM, place)?, name);
            row.lit = lit_for(&file, Some(&listed.shown.file));
            row.extras.note = unsaved;
            Some(row)
        });
        let mut rows = vec![UiRow::List(list_of(self.codes.list(kind), items.collect()))];
        let operation = operation_of(desk, listed.section);
        let items = listed.section.operations().enumerate().filter_map(|(place, entry)| {
            let mut row = plain(RowCode::numbered(ITEM, entry.id.raw())?, operation_name(place, entry.op));
            row.lit = lit_for(&entry.id, operation.as_ref());
            Some(row)
        });
        let items: Vec<ListItem> = items.collect();
        if !items.is_empty() {
            rows.push(group(key!("cam-kits-operations"), list_of(&self.codes.operations, items)));
        }
        rows
    }

    /// THE FILE CHOSEN: what may be done with it, what is said of it, and the card of its fields or, by the switch
    /// under them, its text. The text scrolls itself, the card scrolls with what stands over it.
    fn file(&self, of: &Standing<'_>, view: &BenchView<'_>) -> Column {
        let Standing { shown, read, middle } = of;
        let codes = &self.codes;
        let mut rows =
            vec![UiRow::Heading(Phrase::new(key!("choice-named")).with("name", Arg::from(shown.item.name.clone())))];
        let row = match shown.item.from {
            ShelfFrom::BuiltIn => {
                vec![button(&codes.copy, &Face { word: key!("cam-kit-copy"), hint: key!("cam-kit-copy-hint") })]
            }
            ShelfFrom::Own => vec![
                button(&codes.save, &Face { word: key!("cam-kit-save"), hint: key!("cam-kit-save-hint") }),
                button(&codes.revert, &Face { word: key!("cam-kit-revert"), hint: key!("cam-kit-revert-hint") }),
                button(&codes.copy, &Face { word: key!("cam-kit-copy"), hint: key!("cam-kit-copy-hint") }),
                button(&codes.delete, &Face { word: key!("cam-kit-delete"), hint: key!("cam-kit-delete-hint") }),
            ],
        };
        rows.push(buttons(row));
        rows.extend(stands(shown, read));
        let text = match shown.item.from {
            ShelfFrom::BuiltIn => {
                UiRow::Code(CodeRow { id: codes.text.clone(), lines: shown.text.lines().map(str::to_owned).collect() })
            }
            ShelfFrom::Own => UiRow::Text(TextRow {
                id: codes.text.clone(),
                of: shown.file.text_key(),
                text: Arc::clone(&shown.text),
                fault: read.as_ref().err().and_then(|fault| fault.line),
            }),
        };
        let held = |rows| Column { share: TEXT_SHARE, rows, height: ColumnHeight::Held };
        let Ok(file) = read.as_deref() else {
            rows.push(text);
            return held(rows);
        };
        rows.push(UiRow::Toggle(ToggleRow {
            id: codes.file_text.clone(),
            word: builtin(key!("cam-machine-card-text")),
            is: match middle {
                Middle::Card => Lit::Off,
                Middle::Text => Lit::On,
            },
            hint: Some(builtin(key!("cam-kit-text-hint"))),
        }));
        if *middle == Middle::Text {
            rows.push(text);
            return held(rows);
        }
        let look = CardLook {
            of: card_of(self.kind),
            record: file_number(&shown.file.id),
            name: &shown.item.name,
            from: shown.item.from,
            words: view.words,
            numbers: view.numbers,
        };
        rows.extend(part_rows(parts_of(file, look), look));
        Column { share: TEXT_SHARE, rows, height: ColumnHeight::Scrolled }
    }

    /// The program of the operation chosen as the text would write it; while the text does not read, or the next one is
    /// being made, the program made before it stays.
    fn sample(&self, desk: &mut Desk, view: &BenchView<'_>, of: &Sampled<'_>) -> Vec<UiRow> {
        let mut rows = vec![UiRow::Heading(Phrase::new(key!("cam-kit-sample")))];
        let note = |key| UiRow::Note(Phrase::new(key));
        let WindowOf { section, own } = of.of;
        let Some(operation) = operation_of(desk, section) else {
            rows.push(note(key!("cam-kit-sample-no-operation")));
            return rows;
        };
        let what = SampledWhat { file: of.shown.file.clone(), operation, doc: view.key };
        let stands = desk.sample.as_ref().is_some_and(|kept| kept.of == what);
        let made = of.read.as_ref().ok().map(|file| {
            let text = &of.shown.text;
            sample_seen(&SampleAsk { file, text, section, own, operation }, view)
        });
        rows.push(match made {
            Some(Seen::Ready(lines)) => {
                desk.sample = Some(Sample { of: what, lines });
                let named = name_of_operation(section, operation).map(|name| view.words.say(&name)).unwrap_or_default();
                UiRow::Note(Phrase::new(key!("cam-kit-sample-of")).with("operation", Arg::Text(named)))
            }
            Some(Seen::Refused(phrase)) => {
                rows.push(UiRow::Say(Notice { tone: qymcad_phrase::Tone::Refusal, phrase }));
                return rows;
            }
            Some(Seen::Waiting) if stands => note(key!("cam-kit-sample-waiting")),
            None if stands => note(key!("cam-kit-sample-before")),
            Some(Seen::Waiting) | None => {
                let key = if of.read.is_ok() { key!("cam-kit-sample-waiting") } else { key!("cam-kit-sample-unread") };
                rows.push(note(key));
                return rows;
            }
        });
        rows.extend(
            desk.sample
                .as_ref()
                .map(|kept| UiRow::Code(CodeRow { id: self.codes.sample.clone(), lines: Arc::clone(&kept.lines) })),
        );
        rows
    }

    /// WHAT AN EVENT OF THE WINDOW ASKS; `None` for an event of another panel.
    pub(crate) fn event(&self, event: &UiEvent, view: &BenchView<'_>) -> Option<Vec<BenchAsk>> {
        let mut desk = self.desk();
        if let Some(given) = FieldGiven::of(event, card_of(self.kind)) {
            return Some(
                field_given(&mut desk, &FieldOf { kind: self.kind, given: &given }, view).into_iter().collect(),
            );
        }
        match event {
            UiEvent::ListPicked(picked) | UiEvent::ListOpened(picked) => self.picked(&mut desk, picked, view),
            UiEvent::TextGiven(given) if given.row == self.codes.text => {
                typed(&mut desk, given, &files(view, self.kind).collect::<Vec<_>>());
                Some(Vec::new())
            }
            UiEvent::Button(code) => self.pressed(&mut desk, code, view),
            UiEvent::Toggled(toggled) if toggled.row == self.codes.file_text => {
                desk.middle = match toggled.is {
                    Lit::On => Middle::Text,
                    Lit::Off => Middle::Card,
                };
                Some(Vec::new())
            }
            UiEvent::TextGiven(_)
            | UiEvent::FolderChosen(_)
            | UiEvent::ChoiceMade(_)
            | UiEvent::Toggled(_)
            | UiEvent::ListDeleted(_)
            | UiEvent::ListPressed(_)
            | UiEvent::ListChosen(_)
            | UiEvent::ListCarried(_)
            | UiEvent::ListCarriedOut(_)
            | UiEvent::ListTicked(_)
            | UiEvent::Renamed(_)
            | UiEvent::Numbered(_) => None,
        }
    }

    /// An item of a list of the window picked: a file chosen, or the operation of the sample.
    fn picked(&self, desk: &mut Desk, picked: &ListPicked, view: &BenchView<'_>) -> Option<Vec<BenchAsk>> {
        let number = picked.item.number(ITEM)?;
        if picked.row == self.codes.operations {
            desk.operation = Some(OperationId::of_raw(number));
            return Some(Vec::new());
        }
        let kind = self.kind;
        if *self.codes.list(kind) != picked.row {
            return None;
        }
        let item = view.shelves.items(kind.resource()).get(usize::try_from(number).ok()?)?;
        desk.chosen = Some(FileRef { kind, id: item.id.clone() });
        desk.deleting = None;
        Some(Vec::new())
    }

    /// A button of the window pressed.
    fn pressed(&self, desk: &mut Desk, code: &RowCode, view: &BenchView<'_>) -> Option<Vec<BenchAsk>> {
        let codes = &self.codes;
        let ours = [&codes.copy, &codes.save, &codes.revert, &codes.delete];
        if !ours.contains(&code) {
            return None;
        }
        let Some(shown) = desk.shown(view, self.kind) else { return Some(Vec::new()) };
        let ask = if *code == codes.copy {
            Some(copied(desk, &shown, view))
        } else if *code == codes.save {
            Some(saved(desk, &shown))
        } else if *code == codes.revert {
            desk.drafts.remove(&shown.file);
            None
        } else {
            // the program asks before it deletes
            desk.deleting = Some(shown.file.clone());
            Some(BenchAsk::Shelf(ShelfAsk::Remove(shown.file.on_shelf())))
        };
        Some(ask.into_iter().collect())
    }
}

/// What the lists of the window are laid by.
struct Listed<'a> {
    shown: &'a Shown<'a>,
    section: &'a CamSection,
}

/// The file chosen, as it reads, and what the window shows of it.
struct Standing<'a> {
    shown: &'a Shown<'a>,
    read: &'a Result<Arc<KitFile>, TextFault>,
    middle: Middle,
}

/// Whose the card of a file of `kind` is.
fn card_of(kind: KitKind) -> CardOf {
    match kind {
        KitKind::Machine => CardOf::Machine,
        KitKind::Controller => CardOf::Controller,
    }
}

/// THE PARTS OF THE CARD OF `file` as `look` draws it: its name in a field where it is the person's - the heading says
/// the name of a built-in one - and the fields of its kind.
fn parts_of(file: &KitFile, look: CardLook<'_>) -> Vec<CardPart> {
    let (name, parts) = match file {
        KitFile::Machine(machine) => (look.words.name(&machine.shown()), machine_parts(machine)),
        KitFile::Controller(controller) => {
            (controller.name().to_owned(), controller_parts(&ControllerShown::of(controller)))
        }
    };
    let named = field(NAME, key!("cam-lib-field-name"), Holds::Text(Worded { text: name, empty: NameEmpty::Refused }));
    let named = (look.from == ShelfFrom::Own).then_some(named);
    named.into_iter().chain(parts).collect()
}

/// What the sample of the window is made by.
struct Sampled<'a> {
    shown: &'a Shown<'a>,
    of: WindowOf<'a>,
    read: &'a Result<Arc<KitFile>, TextFault>,
}

/// The operation the sample is of: the one chosen while the plan holds it, else the first of the plan.
fn operation_of(desk: &Desk, section: &CamSection) -> Option<OperationId> {
    let chosen = desk.operation.filter(|id| section.operation(*id).is_some());
    chosen.or_else(|| section.operations().next().map(|entry| entry.id))
}

/// What is said of the file as it stands: why it does not read, that it is built in, or whether it is written - and,
/// of the person's own, when a setup takes a change of it.
fn stands(shown: &Shown<'_>, read: &Result<Arc<KitFile>, TextFault>) -> Vec<UiRow> {
    let note = |key| UiRow::Note(Phrase::new(key));
    if shown.item.from == ShelfFrom::BuiltIn {
        return vec![note(key!("cam-kit-built-in"))];
    }
    let first = match read {
        Err(fault) => UiRow::Say(fault.notice.clone()),
        Ok(file) if *file.id() != shown.file.id => {
            UiRow::Say(Notice::of(&KitTextSaid::IdChanged { id: shown.file.id.clone() }))
        }
        Ok(_) if shown.text != shown.saved => note(key!("cam-kit-changed")),
        Ok(_) => note(key!("cam-kit-written")),
    };
    let mut rows = vec![first];
    if qymcad_tool::Code::new(shown.file.id.as_str()).is_err() {
        rows.push(UiRow::Say(Notice::of(&KitTextSaid::IdNotListed)));
    }
    rows.push(note(key!("cam-kit-setups-keep")));
    rows
}

/// A field given on the card of a file of a kind.
struct FieldOf<'a> {
    kind: KitKind,
    given: &'a FieldGiven,
}

/// A FIELD OF THE CARD OF A FILE CHANGED: the text of the file the card is numbered by - the digest of its id
/// ([`file_number`]), so a number left by a click on another file or another tab still names its own - written again
/// with it, kept as its draft; a value the file does not take said, nothing changed. A built-in file has no field to
/// change.
fn field_given(desk: &mut Desk, of: &FieldOf<'_>, view: &BenchView<'_>) -> Option<BenchAsk> {
    let FieldOf { kind, given } = *of;
    let items = view.shelves.items(kind.resource());
    let item = items.iter().find(|item| file_number(&item.id) == given.record)?;
    if item.from != ShelfFrom::Own {
        return None;
    }
    let file = FileRef { kind, id: item.id.clone() };
    let text = desk.drafts.get(&file).map_or_else(|| text_of(item), Arc::clone);
    let written = match KitFile::read(kind, &text).ok()? {
        KitFile::Machine(machine) => {
            let put = machine_put(&machine, &given.field, &given.given)?;
            Machine::rewritten(&text, &put).map_err(|problem| Notice::of(&problem))
        }
        KitFile::Controller(controller) => {
            let put = controller_put(&ControllerShown::of(&controller), &given.field, &given.given)?;
            Controller::rewritten(&text, &put).map_err(|problem| Notice::of(&problem))
        }
    };
    match written {
        Ok(written) => {
            let _was = desk.drafts.insert(file, Arc::from(written));
            None
        }
        Err(notice) => Some(BenchAsk::Say(notice)),
    }
}

/// What was typed into the text of the window kept as the draft of the file of `listed` it is of.
fn typed(desk: &mut Desk, given: &TextGiven, listed: &[Chosen<'_>]) {
    let own = |chosen: &&Chosen<'_>| chosen.item.from == ShelfFrom::Own && chosen.file.text_key() == given.of;
    if let Some(chosen) = listed.iter().find(own) {
        let _was = desk.drafts.insert(chosen.file.clone(), Arc::from(given.text.as_str()));
    }
}

/// The file shown written as it stands, or why it is not.
fn saved(desk: &mut Desk, shown: &Shown<'_>) -> BenchAsk {
    match desk.read(shown) {
        Err(fault) => BenchAsk::Say(fault.notice),
        // under another id it would be another file beside this one, or written over a file that has the id
        Ok(file) if *file.id() != shown.file.id => {
            BenchAsk::Say(Notice::of(&KitTextSaid::IdChanged { id: shown.file.id.clone() }))
        }
        Ok(_) => write(shown.file.kind, shown.text.as_bytes().to_vec()),
    }
}

/// A copy of the file shown written as the person's own and chosen, or why none is made.
fn copied(desk: &mut Desk, shown: &Shown<'_>, view: &BenchView<'_>) -> BenchAsk {
    let kind = shown.file.kind;
    let typed: Vec<_> = desk.drafts.keys().filter(|file| file.kind == kind).map(|file| file.id.clone()).collect();
    let from = CopyFrom { text: &shown.text, typed: &typed, shelves: view.shelves, words: view.words };
    match copy_of(shown.item, kind, &from) {
        Ok(copy) => {
            desk.awaited = Some(FileRef { kind, id: copy.id });
            write(kind, copy.text.into_bytes())
        }
        Err(notice) => BenchAsk::Say(notice),
    }
}

/// The ask that writes `bytes` into the person's folder of `kind`.
fn write(kind: KitKind, bytes: Vec<u8>) -> BenchAsk {
    BenchAsk::Shelf(ShelfAsk::Save(ShelfFile { kind: kind.resource(), bytes }))
}
