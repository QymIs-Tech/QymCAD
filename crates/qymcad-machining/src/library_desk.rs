//! THE LIBRARIES OF ONE KIND OF RECORDS ON THE DESK OF THE WINDOW: which library and which record are shown, and the
//! libraries changed and not written yet. The one job owned here: a change of a record or of a library made on the
//! desk, what of it is written into the person's folder, and the rows the three parts of the window show.

use std::collections::BTreeMap;

use qymcad_cam::LibraryRecord;
use qymcad_home::{ResourceBytes, ResourceId, safe_file_stem};
use qymcad_notice::Notice;
use qymcad_phrase::{Arg, DisplayName, Key, Phrase, key};
use qymcad_tool::kit::{KitFault, builtin};
use qymcad_tool::{
    BenchAsk, BenchFile, BenchView, ButtonCan, ButtonRow, Column, ColumnHeight, ColumnsRow, FolderAsk, ListHeads,
    ListItem, ListPicked, ListRow, ModeIs, ModeKey, NameEmpty, NameRow, Replace, RowCode, ShelfAsk, ShelfDoor,
    ShelfFile, ShelfFrom, ShelfItem, ShelfRef, ToolRequest, UiEvent, UiRow, WorkbenchId, WriteInto, copied_id,
    copied_name,
};
use qymcad_tooling::{Library, LibraryEntry, Shelvable};
use qymcad_toolpath::RecordName;

use crate::card_fields::{CardLook, CardOf, CardRecord, FieldGiven, FirstLibrary, card_rows};
use crate::kit_text::KitTextSaid;
use crate::shelved::{record_number, shelved_key};
use crate::window_rows::{Face, button, buttons, group, list_of, lit_for, plain};

/// The share of the width of the libraries.
const LIBRARIES_SHARE: std::num::NonZeroU8 = Column::share(3);
/// The share of the width of the table of records.
const RECORDS_SHARE: std::num::NonZeroU8 = Column::share(5);
/// The share of the width of the card.
const CARD_SHARE: std::num::NonZeroU8 = Column::share(6);

/// The beginning of the code of an item of a list of the window: its place, or the number of its record, follows.
const ITEM: &str = "lib-";

/// The rows of a kind of records, as their events name them.
#[derive(Clone, Debug)]
pub(crate) struct DeskCodes {
    columns: RowCode,
    libraries: RowCode,
    records: RowCode,
    library_name: RowCode,
    begin: RowCode,
    import: RowCode,
    export: RowCode,
    delete_library: RowCode,
    save: RowCode,
    revert: RowCode,
    copy: RowCode,
    delete: RowCode,
    take: RowCode,
}

impl DeskCodes {
    /// The rows of the kind `kind`.
    ///
    /// # Errors
    ///
    /// A code of them is no code.
    pub(crate) fn new(kind: &str) -> Result<DeskCodes, KitFault> {
        let code = |row: &str| RowCode::new(&format!("{kind}-{row}"));
        Ok(DeskCodes {
            columns: code("columns")?,
            libraries: code("libraries")?,
            records: code("records")?,
            library_name: code("library-name")?,
            begin: code("begin")?,
            import: code("import")?,
            export: code("export")?,
            delete_library: code("delete-library")?,
            save: code("save")?,
            revert: code("revert")?,
            copy: code("copy")?,
            delete: code("delete")?,
            take: code("take")?,
        })
    }
}

/// What the person has on the desk of one kind of records.
#[derive(Debug)]
pub(crate) struct RecordDesk<R> {
    codes: DeskCodes,
    /// The workbench a folder chosen for an export is told back to.
    bench: WorkbenchId,
    /// The library whose records are listed; those of every library before one is chosen.
    library: Option<ResourceId>,
    /// The record whose card is shown; the first listed before one is chosen.
    chosen: Option<LibraryRecord>,
    /// The person's libraries changed and not written yet: one the shelf holds no more - deleted in the window or
    /// taken out of the folder by hand - goes with what was changed in it.
    drafts: BTreeMap<ResourceId, Library<R>>,
    /// What the desk turns to once the shelf holds what was asked to be written: a write the disk refuses leaves the
    /// desk as it stood.
    coming: Option<Coming>,
}

/// A library begun or a record copied, asked to be written: listed and shown once the shelf holds it.
#[derive(Debug)]
struct Coming {
    /// The library written.
    library: ResourceId,
    /// The record copied into it; `None` for a library begun empty.
    key: Option<String>,
    /// Whether the library listed turns to it.
    lists: Lists,
}

/// Whether the library listed turns to the one written.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Lists {
    /// It does.
    Written,
    /// The records of every library stay listed.
    Every,
}

impl Coming {
    /// Whether `items` hold it.
    fn landed<R: Shelvable>(&self, items: &[ShelfItem]) -> bool {
        let written = items.iter().filter(|item| item.id == self.library);
        let mut read = written.filter_map(|item| item.read.of::<Library<R>>());
        read.any(|library| self.key.as_ref().is_none_or(|key| library.record(key).is_some()))
    }
}

/// A library as the window shows it: what was changed in it over what its file holds.
struct Held<R> {
    library: Library<R>,
    /// It as its file holds it.
    saved: Library<R>,
    from: ShelfFrom,
    changed: Changed,
}

/// Whether a library holds what its file does.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Changed {
    /// It does.
    No,
    /// It was changed and is not written.
    NotWritten,
}

/// A record shown: its library and itself.
pub(crate) struct ShownRecord<R> {
    /// Which it is.
    pub(crate) from: LibraryRecord,
    /// The record.
    pub(crate) entry: LibraryEntry<R>,
    /// Whose its library is.
    pub(crate) whose: ShelfFrom,
    pub(crate) changed: Changed,
}

impl<R: CardRecord> RecordDesk<R> {
    /// An empty desk of the rows `codes` of the workbench `bench`.
    pub(crate) fn new(codes: DeskCodes, bench: &WorkbenchId) -> RecordDesk<R> {
        let bench = bench.clone();
        RecordDesk { codes, bench, library: None, chosen: None, drafts: BTreeMap::new(), coming: None }
    }

    /// The libraries of the shelf, the person's own first, each as changed on the desk.
    fn held(&mut self, shelves: &dyn ShelfDoor) -> Vec<Held<R>> {
        let items = shelves.items(R::KIND);
        self.drafts.retain(|id, _| items.iter().any(|item| item.id == *id));
        if let Some(Coming { library, key, lists }) = self.coming.take_if(|coming| coming.landed::<R>(items)) {
            if lists == Lists::Written {
                self.library = Some(library.clone());
            }
            if let Some(key) = key {
                self.chosen = Some(LibraryRecord { library, key });
            }
        }
        let mut all = Vec::new();
        for item in items {
            let Some(saved) = item.read.of::<Library<R>>().cloned() else { continue };
            // a library changed back to what its file holds, or written, is changed no more
            if self.drafts.get(&item.id).is_some_and(|draft| *draft == saved) {
                self.drafts.remove(&item.id);
            }
            all.push(match self.drafts.get(&item.id) {
                Some(draft) => Held { library: draft.clone(), saved, from: item.from, changed: Changed::NotWritten },
                None => Held { library: saved.clone(), saved, from: item.from, changed: Changed::No },
            });
        }
        // the person's own first: a copy just made stands in sight, not under the long built-in ones
        all.sort_by_key(|one| one.from != ShelfFrom::Own);
        all
    }

    /// The records of `held` the list shows: of the library chosen, or of every one.
    fn listed(&self, held: &[Held<R>]) -> Vec<ShownRecord<R>> {
        let chosen = self.library.as_ref().filter(|id| held.iter().any(|one| one.library.id() == *id));
        let of = held.iter().filter(|one| chosen.is_none_or(|id| one.library.id() == id));
        records_of(of).collect()
    }

    /// EVERY RECORD OF EVERY LIBRARY OF THE SHELF, the person's own first, each as changed on the desk: what another
    /// card offers to take from this kind.
    pub(crate) fn every(&mut self, view: &BenchView<'_>) -> Vec<ShownRecord<R>> {
        let held = self.held(view.shelves);
        records_of(held.iter()).collect()
    }

    /// The record whose card is shown among `listed`.
    fn shown<'a>(&self, listed: &'a [ShownRecord<R>]) -> Option<&'a ShownRecord<R>> {
        let chosen = self.chosen.as_ref().and_then(|from| listed.iter().find(|one| one.from == *from));
        chosen.or_else(|| listed.first())
    }

    /// Whether the record whose card is shown is changed and not written.
    pub(crate) fn shown_changed(&mut self, view: &BenchView<'_>) -> Changed {
        let held = self.held(view.shelves);
        self.shown(&self.listed(&held)).map_or(Changed::No, |shown| shown.changed)
    }

    /// THE ROWS OF THE DESK: the bar of what may be done, then the libraries, the records and the card beside each
    /// other; `under` makes the rows under the card.
    pub(crate) fn rows(
        &mut self,
        view: &BenchView<'_>,
        under: impl FnOnce(&ShownRecord<R>) -> Vec<UiRow>,
    ) -> Vec<UiRow> {
        let held = self.held(view.shelves);
        let listed = self.listed(&held);
        let shown = self.shown(&listed);
        let mut card = shown.map(|shown| Self::card(shown, view)).unwrap_or_default();
        card.extend(shown.map(under).unwrap_or_default());
        let bar = self.bar(&held, shown, view);
        // the table lays only the records in sight, so it holds its own height; the libraries and the card scroll
        let columns = vec![
            Column { share: LIBRARIES_SHARE, rows: self.libraries(&held, view), height: ColumnHeight::Scrolled },
            Column { share: RECORDS_SHARE, rows: self.records(&listed, shown), height: ColumnHeight::Held },
            Column { share: CARD_SHARE, rows: card, height: ColumnHeight::Scrolled },
        ];
        vec![bar, UiRow::Columns(ColumnsRow { id: self.codes.columns.clone(), columns })]
    }

    /// THE BAR OF WHAT MAY BE DONE, one line over the table, the same buttons in the same order whatever is chosen: a
    /// library begun, brought in from a file or its file written out, the record shown taken into the tool in hand,
    /// copied or deleted, what is changed written or taken back, the library chosen deleted. One that may not be
    /// pressed now stands greyed and says why.
    fn bar(&self, held: &[Held<R>], shown: Option<&ShownRecord<R>>, view: &BenchView<'_>) -> UiRow {
        let codes = &self.codes;
        let can = |why: Option<Key>| match why {
            None => ButtonCan::Pressable,
            Some(why) => ButtonCan::Closed { why: builtin(why) },
        };
        let with = |code: &RowCode, face: &Face, why: Option<Key>| ButtonRow { can: can(why), ..button(code, face) };
        let none_shown = shown.is_none().then_some(key!("cam-lib-closed-no-record"));
        let unwritten =
            shown.filter(|shown| shown.changed == Changed::NotWritten).map(|_| key!("cam-lib-closed-unwritten"));
        let taken = shown.and_then(|shown| shown.entry.record.taken_by(view.in_hand?.tool.as_str()));
        let untaken = taken.map_or(Some(key!("cam-lib-closed-no-tool")), |_| None);
        let built_in = shown.filter(|shown| shown.whose == ShelfFrom::BuiltIn).map(|_| key!("cam-lib-closed-built-in"));
        let chosen = self.library.as_ref();
        let own = held.iter().any(|one| Some(one.library.id()) == chosen && one.from == ShelfFrom::Own);
        let no_own = (!own).then_some(key!("cam-lib-closed-no-library"));
        let listed = held.iter().find(|one| Some(one.library.id()) == chosen);
        let none_listed = listed.is_none().then_some(key!("cam-lib-closed-no-library-listed"));
        // the file is written out as the folder holds it: what is changed in it is written first
        let listed_unwritten =
            listed.filter(|one| one.changed == Changed::NotWritten).map(|_| key!("cam-lib-closed-unwritten"));
        buttons(vec![
            with(&codes.begin, &Face { word: key!("cam-lib-new"), hint: key!("cam-lib-new-hint") }, None),
            with(&codes.import, &Face { word: key!("cam-lib-import"), hint: key!("cam-lib-import-hint") }, None),
            with(
                &codes.export,
                &Face { word: key!("cam-lib-export"), hint: key!("cam-lib-export-hint") },
                none_listed.or(listed_unwritten),
            ),
            with(
                &codes.take,
                &Face { word: key!("cam-lib-take"), hint: key!("cam-lib-take-hint") },
                none_shown.or(unwritten).or(untaken),
            ),
            with(&codes.copy, &Face { word: key!("cam-kit-copy"), hint: key!("cam-lib-copy-hint") }, none_shown),
            with(
                &codes.delete,
                &Face { word: key!("cam-kit-delete"), hint: key!("cam-lib-delete-hint") },
                none_shown.or(built_in),
            ),
            // never greyed: a number typed and left by the click on one is given in the frame of the click, after the
            // bar was laid
            with(&codes.save, &Face { word: key!("cam-kit-save"), hint: key!("cam-lib-save-hint") }, None),
            with(&codes.revert, &Face { word: key!("cam-kit-revert"), hint: key!("cam-lib-revert-hint") }, None),
            with(
                &codes.delete_library,
                &Face { word: key!("cam-lib-delete-library"), hint: key!("cam-lib-delete-library-hint") },
                no_own,
            ),
        ])
    }

    /// The list of the libraries, what may be done with the one chosen, and the buttons that write.
    fn libraries(&self, held: &[Held<R>], view: &BenchView<'_>) -> Vec<UiRow> {
        let codes = &self.codes;
        let chosen = self.library.as_ref();
        let all = RowCode::numbered(ITEM, 0).map(|id| {
            let standing = !held.iter().any(|one| Some(one.library.id()) == chosen);
            let mut item = plain(id, Phrase::new(key!("cam-lib-all")));
            item.lit = lit_for(&standing, Some(&true));
            item
        });
        let each = held.iter().zip(1_u64..).filter_map(|(one, place)| {
            let named = Phrase::new(key!("choice-named")).with("name", Arg::from(one.library.shown()));
            let mut item = plain(RowCode::numbered(ITEM, place)?, named);
            item.lit = lit_for(one.library.id(), chosen);
            item.extras.note = match (one.changed, one.from) {
                (Changed::NotWritten, _) => Some(Phrase::new(key!("cam-kit-unsaved"))),
                (Changed::No, ShelfFrom::BuiltIn) => Some(Phrase::new(key!("cam-lib-built-in"))),
                (Changed::No, ShelfFrom::Own) => None,
            };
            Some(item)
        });
        let list = list_of(&codes.libraries, all.into_iter().chain(each).collect());
        let mut rows = vec![group(key!("cam-lib-libraries"), list)];
        if let Some(own) = held.iter().find(|one| Some(one.library.id()) == chosen && one.from == ShelfFrom::Own) {
            let name = DisplayName::Given(view.words.name(&own.library.shown()));
            rows.push(UiRow::Name(NameRow {
                id: codes.library_name.clone(),
                caption: builtin(key!("cam-lib-field-library-name")),
                name,
                empty: NameEmpty::Refused,
            }));
        }
        rows.push(UiRow::Line);
        let changed = held.iter().any(|one| one.changed == Changed::NotWritten);
        let stands = if changed { key!("cam-lib-changed") } else { key!("cam-lib-written") };
        rows.push(UiRow::Note(Phrase::new(stands)));
        rows
    }

    /// The table of the records, searched.
    fn records(&self, listed: &[ShownRecord<R>], shown: Option<&ShownRecord<R>>) -> Vec<UiRow> {
        let items = listed.iter().filter_map(|one| {
            let mut item = record_item(ITEM, one)?;
            item.lit = lit_for(&one.from, shown.map(|shown| &shown.from));
            item.extras.note = one.entry.record.also();
            Some(item)
        });
        let list = list_of(&self.codes.records, items.collect());
        if listed.is_empty() {
            return vec![UiRow::Note(Phrase::new(key!("cam-lib-empty")))];
        }
        let heads = ListHeads { name: key!("cam-lib-head-name"), cells: R::HEADS.to_vec() };
        vec![UiRow::List(ListRow { search: Some(key!("cam-lib-search")), heads: Some(heads), ..list })]
    }

    /// The card of the record shown: its name and its fields.
    fn card(shown: &ShownRecord<R>, view: &BenchView<'_>) -> Vec<UiRow> {
        let name = shown.entry.shown();
        let mut rows = vec![UiRow::Heading(Phrase::new(key!("choice-named")).with("name", Arg::from(name.clone())))];
        if shown.whose == ShelfFrom::BuiltIn {
            rows.push(UiRow::Note(Phrase::new(key!("cam-lib-record-built-in"))));
        }
        let look = CardLook {
            of: CardOf::Record,
            record: record_number(&shown.from),
            name: &name,
            from: shown.whose,
            words: view.words,
            numbers: view.numbers,
        };
        if shown.changed == Changed::NotWritten {
            rows.push(UiRow::Say(Notice::of(&KitTextSaid::WriteFirst)));
        }
        rows.extend(card_rows(&shown.entry.record, look));
        rows
    }

    /// WHAT AN EVENT OF THE DESK ASKS; `None` for an event of another part of the window.
    pub(crate) fn event(&mut self, event: &UiEvent, view: &BenchView<'_>) -> Option<Vec<BenchAsk>> {
        match event {
            UiEvent::ListPicked(picked) | UiEvent::ListOpened(picked) => {
                self.picked(picked, view)?;
                Some(Vec::new())
            }
            UiEvent::Renamed(renamed) if renamed.row == self.codes.library_name => {
                let held = self.held(view.shelves);
                let own = held.iter().find(|one| Some(one.library.id()) == self.library.as_ref());
                if let Some(own) = own.filter(|one| one.from == ShelfFrom::Own) {
                    self.put(own.library.named(RecordName::Typed(renamed.text.clone())));
                }
                Some(Vec::new())
            }
            UiEvent::Button(code) => self.pressed(code, view),
            UiEvent::FolderChosen(chosen) if chosen.row == self.codes.export => {
                Some(self.exported(&chosen.folder, view).into_iter().collect())
            }
            UiEvent::Renamed(_)
            | UiEvent::TextGiven(_)
            | UiEvent::FolderChosen(_)
            | UiEvent::ChoiceMade(_)
            | UiEvent::Toggled(_)
            | UiEvent::ListDeleted(_)
            | UiEvent::ListPressed(_)
            | UiEvent::ListChosen(_)
            | UiEvent::ListCarried(_)
            | UiEvent::ListCarriedOut(_)
            | UiEvent::ListTicked(_)
            | UiEvent::Numbered(_) => None,
        }
    }

    /// The library `library` as it stands on the desk, not written yet.
    fn put(&mut self, library: Library<R>) {
        self.drafts.insert(library.id().clone(), library);
    }

    /// A field of the card of a record of the person's given: the library with the record so, or why it is not; nothing
    /// for a record of another desk.
    pub(crate) fn given(&mut self, given: &FieldGiven, view: &BenchView<'_>) -> Option<BenchAsk> {
        self.changed_by(view, given.record, |record| given.put_in(record))
    }

    /// THE RECORD NUMBERED `number` OF A LIBRARY OF THE PERSON'S, CHANGED BY `change`: the library with the record so,
    /// not written yet, or why it is not; nothing for a record of another desk or a change that is none.
    pub(crate) fn changed_by(
        &mut self,
        view: &BenchView<'_>,
        number: u64,
        change: impl FnOnce(&R) -> Option<R>,
    ) -> Option<BenchAsk> {
        let held = self.held(view.shelves);
        let own = held.iter().filter(|one| one.from == ShelfFrom::Own);
        let mut records = records_of(own);
        let found = records.find(|one| record_number(&one.from) == number)?;
        let library = held.iter().find(|one| *one.library.id() == found.from.library)?;
        let record = change(&found.entry.record)?;
        match library.library.with(LibraryEntry { key: found.entry.key, record }) {
            Ok(changed) => {
                self.put(changed);
                None
            }
            Err(problem) => Some(BenchAsk::Say(Notice::of(&problem))),
        }
    }

    /// An item of a list picked: a library to list, or a record to show; `None` for a list of another part.
    fn picked(&mut self, picked: &ListPicked, view: &BenchView<'_>) -> Option<()> {
        let number = picked.item.number(ITEM)?;
        let held = self.held(view.shelves);
        if [&self.codes.libraries, &self.codes.records].contains(&&picked.row) {
            // a choice of the person's own is not turned by a write asked before it and landed after
            self.coming = None;
        }
        if picked.row == self.codes.libraries {
            let place = usize::try_from(number).ok()?.checked_sub(1);
            self.library = place.and_then(|place| held.get(place)).map(|one| one.library.id().clone());
            return Some(());
        }
        if picked.row != self.codes.records {
            return None;
        }
        let listed = self.listed(&held);
        self.chosen = listed.into_iter().map(|one| one.from).find(|from| record_number(from) == number);
        Some(())
    }

    /// A button of the desk pressed; `None` for a button of another part.
    fn pressed(&mut self, code: &RowCode, view: &BenchView<'_>) -> Option<Vec<BenchAsk>> {
        let codes = self.codes.clone();
        if *code == codes.save {
            // the libraries the shelf holds now, so a draft of one taken out of the folder by hand is not written back
            let held = self.held(view.shelves);
            let changed = held.iter().filter(|one| one.changed == Changed::NotWritten);
            return Some(changed.map(|one| write(&one.library, view.shelves)).collect());
        }
        if *code == codes.revert {
            self.drafts.clear();
            return Some(Vec::new());
        }
        if *code == codes.begin {
            return Some(vec![begun::<R>(view).map_or_else(BenchAsk::Say, |library| {
                self.coming = Some(Coming { library: library.id().clone(), key: None, lists: Lists::Written });
                write(&library, view.shelves)
            })]);
        }
        if *code == codes.import {
            // the program asks for the file, reads it and writes it into the person's folder
            return Some(vec![BenchAsk::Shelf(ShelfAsk::Import(R::KIND))]);
        }
        if *code == codes.export {
            self.library.as_ref()?;
            return Some(vec![BenchAsk::ChooseFolder(FolderAsk {
                bench: self.bench.clone(),
                row: codes.export,
                start: None,
            })]);
        }
        if *code == codes.delete_library {
            let id = self.library.clone()?;
            self.coming = None;
            // the program asks before it deletes
            return Some(vec![BenchAsk::Shelf(ShelfAsk::Remove(ShelfRef { kind: R::KIND, id }))]);
        }
        let on_record = [&codes.copy, &codes.delete, &codes.take].contains(&code);
        on_record.then(|| self.record_pressed(code, view).into_iter().collect())
    }

    /// THE FILE OF THE LIBRARY LISTED WRITTEN INTO `folder`, as the shelf holds it - built-in or the person's own -
    /// asked before one of its name there is written over; a library changed and not written is written first, one
    /// whose file is gone from the shelf is said so. `None` with no library listed.
    fn exported(&mut self, folder: &std::path::Path, view: &BenchView<'_>) -> Option<BenchAsk> {
        let id = self.library.clone()?;
        let held = self.held(view.shelves);
        if held.iter().any(|one| *one.library.id() == id && one.changed == Changed::NotWritten) {
            return Some(BenchAsk::Say(Notice::of(&KitTextSaid::WriteFirst)));
        }
        let gone = || Some(BenchAsk::Say(Notice::of(&KitTextSaid::LibraryGone)));
        let item = view.shelves.items(R::KIND).iter().find(|item| item.id == id);
        let Some(ResourceBytes::File(bytes)) = item.map(|item| &item.bytes) else { return gone() };
        let Some(extension) = R::KIND.entries().save_extension() else { return gone() };
        let file = BenchFile {
            stem: safe_file_stem(id.as_str()),
            extension: extension.to_owned(),
            kind: key!("resource-file"),
            bytes: bytes.clone(),
        };
        Some(BenchAsk::WriteInto(WriteInto {
            files: vec![file],
            folder: folder.to_path_buf(),
            replace: Replace::Asked,
        }))
    }

    /// A button of the card pressed: the record shown copied, deleted or taken for the operation in hand.
    fn record_pressed(&mut self, code: &RowCode, view: &BenchView<'_>) -> Option<BenchAsk> {
        let held = self.held(view.shelves);
        let listed = self.listed(&held);
        let shown = self.shown(&listed)?;
        if *code == self.codes.copy {
            return Some(self.copied(&held, shown, view).unwrap_or_else(BenchAsk::Say));
        }
        if *code == self.codes.delete {
            let library = held.iter().find(|one| *one.library.id() == shown.from.library)?;
            if library.from == ShelfFrom::Own {
                self.put(library.library.without(&shown.entry.key));
            }
            return None;
        }
        if shown.changed == Changed::NotWritten {
            return Some(BenchAsk::Say(Notice::of(&KitTextSaid::WriteFirst)));
        }
        let group = view.in_hand.and_then(|tool| shown.entry.record.taken_by(tool.tool.as_str()))?;
        let choice = ModeIs { group: ModeKey::new(group).ok()?, choice: shelved_key(&shown.from)? };
        Some(BenchAsk::Tool(ToolRequest::Choose(choice)))
    }

    /// THE RECORD `shown` COPIED into a library of the person's - the one shown when it is theirs, else their first,
    /// else a new one - and written; its name is typed where the catalogue gave it, so it may be changed.
    fn copied(&mut self, held: &[Held<R>], shown: &ShownRecord<R>, view: &BenchView<'_>) -> Result<BenchAsk, Notice> {
        let own = || held.iter().filter(|one| one.from == ShelfFrom::Own);
        let same = own().find(|one| *one.library.id() == shown.from.library);
        let chosen = own().find(|one| Some(one.library.id()) == self.library.as_ref());
        let held = same.or(chosen).or_else(|| own().next());
        let into = held.map_or_else(|| begun(view), |one| Ok(one.library.clone()))?;
        let saved = held.map_or(&into, |one| &one.saved);
        let free = |key: &str| into.record(key).is_none() && saved.record(key).is_none();
        let key = if free(&shown.entry.key) {
            shown.entry.key.clone()
        } else {
            let key = copied_id(&shown.entry.key, &|key| !free(key));
            key.map(|key| key.as_str().to_owned()).ok_or_else(|| Notice::of(&KitTextSaid::NoFreeId))?
        };
        let name = match shown.entry.record.name() {
            RecordName::Described => RecordName::Described,
            RecordName::Catalogue(_) | RecordName::Typed(_) => {
                let names: Vec<String> = into.records().iter().map(|one| view.words.name(&one.shown())).collect();
                let name = view.words.name(&shown.entry.shown());
                let apart = names.contains(&name);
                RecordName::Typed(if apart { copied_name(&name, &names, view.words) } else { name })
            }
        };
        let entry = LibraryEntry { key: key.clone(), record: shown.entry.record.named(name) };
        let with = |library: &Library<R>| library.with(entry.clone()).map_err(|problem| Notice::of(&problem));
        // the file takes the copy alone: what is changed on the desk is written when the person writes it
        let library = with(saved)?;
        if held.is_some_and(|one| one.changed == Changed::NotWritten) {
            self.put(with(&into)?);
        }
        let lists = if self.library.is_some() { Lists::Written } else { Lists::Every };
        self.coming = Some(Coming { library: library.id().clone(), key: Some(key), lists });
        Ok(write(&library, view.shelves))
    }
}

/// Every record of the libraries `held`, in their order, each as it is shown.
fn records_of<'a, R: CardRecord + 'a>(held: impl Iterator<Item = &'a Held<R>>) -> impl Iterator<Item = ShownRecord<R>> {
    held.flat_map(|one| one.library.records().iter().map(move |entry| one.record(entry)))
}

impl<R: CardRecord> Held<R> {
    /// The record `entry` of it, as it is shown.
    fn record(&self, entry: &LibraryEntry<R>) -> ShownRecord<R> {
        let from = LibraryRecord { library: self.library.id().clone(), key: entry.key.clone() };
        ShownRecord { from, entry: entry.clone(), whose: self.from, changed: self.changed }
    }
}

/// THE ITEM OF A LIST THAT SHOWS THE RECORD `one`: its name, and the cells of its card; its code `prefix` and the
/// number of the record - a list of the desk, or another card's list of the records it may take.
pub(crate) fn record_item<R: CardRecord>(prefix: &str, one: &ShownRecord<R>) -> Option<ListItem> {
    let name = Phrase::new(key!("choice-named")).with("name", Arg::from(one.entry.shown()));
    let mut item = plain(RowCode::numbered(prefix, record_number(&one.from))?, name);
    item.extras.cells = one.entry.record.cells();
    Some(item)
}

/// THE ASK THAT WRITES `library` into the person's folder, or why it is not written.
pub(crate) fn write<R: Shelvable>(library: &Library<R>, shelves: &dyn ShelfDoor) -> BenchAsk {
    // the person's file of the library written over in its place, so its comments and its rows not changed stay
    let kept = shelves.items(R::KIND).iter().find(|item| item.id == *library.id() && item.from == ShelfFrom::Own);
    let written = match kept.as_ref().map(|item| &item.bytes) {
        Some(ResourceBytes::File(bytes)) => library.written_over(&String::from_utf8_lossy(bytes)),
        Some(ResourceBytes::Folder(_)) | None => library.written(),
    };
    match written {
        Ok(text) => BenchAsk::Shelf(ShelfAsk::Save(ShelfFile { kind: R::KIND, bytes: text.into_bytes() })),
        Err(problem) => BenchAsk::Say(Notice::of(&problem)),
    }
}

/// An empty library of the person's under an id no library of the shelf has, the first of a kind of cards.
fn begun<R: CardRecord>(view: &BenchView<'_>) -> Result<Library<R>, Notice> {
    begun_as(view, R::FIRST)
}

/// AN EMPTY LIBRARY OF THE PERSON'S, `first` by its id and name, under an id and a name no library of the shelf of
/// the kind has: what a record is first written into - a cutter, a material, a template of operations.
///
/// # Errors
///
/// Every id is taken.
pub(crate) fn begun_as<R: Shelvable>(view: &BenchView<'_>, first: FirstLibrary) -> Result<Library<R>, Notice> {
    let items = view.shelves.items(R::KIND);
    let taken = |id: &str| items.iter().any(|item| item.id.as_str() == id);
    let id = if taken(first.id) { copied_id(first.id, &taken) } else { ResourceId::new(first.id) };
    let names: Vec<String> = items.iter().map(|item| view.words.name(&item.name)).collect();
    let name = view.words.say(&Phrase::new(first.name));
    let name = if names.contains(&name) { copied_name(&name, &names, view.words) } else { name };
    id.map(|id| Library::new(id, RecordName::Typed(name))).ok_or_else(|| Notice::of(&KitTextSaid::NoFreeId))
}
