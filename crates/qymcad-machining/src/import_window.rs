//! THE WINDOW "BRING PARTS IN" and its command: the project as a tree under a search, each part with its picture, its
//! size and how it stands to the machining, ticked one by one or an assembly at a time and brought in as one step; a
//! sketch that cuts a sheet with the thickness of it. The one job owned here: what stands in the window and what a
//! press of it asks. With parts selected before the command they come in at once and the window stays closed; with a
//! sketch among them it opens with all of them ticked, as the thickness is to be given. What may come in is read by
//! [`crate::import_rows`].

use std::collections::BTreeSet;
use std::num::NonZeroU8;
use std::sync::{Mutex, MutexGuard};

use qymcad_cam::{CamSection, PartCopyId, SheetSource, SourceOf};
use qymcad_doc::{BodyRef, Refusal, RefusalPlace, ValueInput};
use qymcad_math::{Box3, Length, Span3};
use qymcad_notice::Notice;
use qymcad_ops::SketchRead;
use qymcad_phrase::{Arg, Phrase, Tone, key};
use qymcad_tool::kit::{KitFault, builtin};
use qymcad_tool::{
    BenchAsk, BenchView, ButtonDoes, ButtonRow, Column, ColumnHeight, ColumnsRow, CommandRow, DialogKey, FieldKey,
    FieldSet, IconId, IconRef, ItemButton, ItemCell, ItemDelete, ItemExtras, ItemGlyph, ItemLit, ItemPlace, ItemSaid,
    ItemTick, ListCarry, ListItem, ListPicked, ListRow, NumberRow, Numbered, PanelCode, PictureOf, PictureRow, RowCode,
    SectionRequest, SlotKey, SlotPut, TickCount, UiEvent, UiRow, WorkbenchId, window_key,
};
use qymcad_value::{NumberKind, Quantity, ValueSpec, ZeroRule};

use crate::cam_step::CamStep;
use crate::command::{BarCommand, CamGroup, CommandHead, action_row};
use crate::eyes::Hidden;
use crate::import_rows::{
    ImportRow, ImportShape, ImportSort, ImportState, fresh_of, fresh_selected, import_rows, source_put,
};
use crate::kept::OwnSection;
use crate::laid::copy_whole;
use crate::named::request_on;
use crate::plan::{part_request, part_row};
use crate::section::THICKNESS;
use crate::tool_parts::field_range;

/// The code of the command that brings parts in.
pub(crate) const BRING_IN: &str = "bring-in";
/// The head of "Bring part in".
pub(crate) const HEAD: CommandHead = CommandHead {
    code: BRING_IN,
    word: key!("cam-bring-in"),
    icon: IconId::MachiningBringIn,
    article: "machining/01-bring-in",
};
/// The code of the window among the panels of the Machining.
const PANEL: &str = "import";
/// The slot of what is brought in, in the request on the section.
const BODIES: &str = "bodies";
/// The slot of the copies left out by their ticks: a part brought in takes no room beside them.
pub(crate) const UNSEEN: &str = "unseen";
/// The share of the width of the tree.
const TREE_SHARE: NonZeroU8 = Column::share(7);
/// The share of the width of the part shown.
const SHOWN_SHARE: NonZeroU8 = Column::share(4);

/// The rows of the window, as their events name them.
#[derive(Clone, Debug)]
struct Codes {
    tree: RowCode,
    columns: RowCode,
    take: RowCode,
    again: RowCode,
    /// The thickness of the sheets to bring in.
    thickness: RowCode,
    /// The thickness of the sheet shown, brought in already.
    held_thickness: RowCode,
}

/// The window the parts are chosen in.
#[derive(Debug)]
pub(crate) struct ImportWindow {
    /// Its panel.
    pub(crate) panel: PanelCode,
    /// What opens it.
    key: DialogKey,
    bench: WorkbenchId,
    codes: Codes,
    bodies: SlotKey,
    unseen: SlotKey,
    thickness: FieldKey,
    desk: Mutex<Desk>,
    own: OwnSection,
}

/// What the person has on the desk of the window, of one document.
#[derive(Debug, Default)]
struct Desk {
    /// The document it is of ([`BenchView::document`]): another one opened begins with nothing ticked.
    document: u64,
    /// The bodies and the sketches ticked.
    ticked: BTreeSet<SourceOf>,
    /// The row shown on the right.
    shown: Option<RowCode>,
    /// The thickness typed for sheets; none while the first one offered stands.
    thickness: Option<Length>,
}

impl Desk {
    /// The thickness of the sheets to bring in.
    fn thickness(&self) -> Length {
        self.thickness.unwrap_or(SheetSource::FIRST)
    }
}

/// The project as the window reads it for a frame.
struct Project<'a> {
    view: &'a BenchView<'a>,
    section: &'a CamSection,
    rows: Vec<ImportRow>,
    /// The rows of the plan of the parts the last rebuild said something of.
    said: BTreeSet<&'a RowCode>,
}

impl ImportWindow {
    /// The window of the workbench `bench`.
    ///
    /// # Errors
    ///
    /// A code of the window that is no code.
    pub(crate) fn new(bench: &WorkbenchId, own: &OwnSection) -> Result<ImportWindow, KitFault> {
        let panel = PanelCode::new(PANEL)?;
        let codes = Codes {
            tree: RowCode::new("import-tree")?,
            columns: RowCode::new("import-columns")?,
            take: RowCode::new("import-take")?,
            again: RowCode::new("import-again")?,
            thickness: RowCode::new("import-thickness")?,
            held_thickness: RowCode::new("import-held-thickness")?,
        };
        let key = window_key(bench, &panel)?;
        let bodies = SlotKey::new(BODIES)?;
        let unseen = SlotKey::new(UNSEEN)?;
        let thickness = FieldKey::new(THICKNESS)?;
        Ok(ImportWindow {
            panel,
            key,
            bench: bench.clone(),
            codes,
            bodies,
            unseen,
            thickness,
            desk: Mutex::default(),
            own: own.clone(),
        })
    }

    /// The command on the bar of the Machining.
    ///
    /// # Errors
    ///
    /// A code of the command is no code.
    pub(crate) fn command(&self) -> Result<CommandRow, KitFault> {
        action_row(&self.bench, &BarCommand { head: HEAD, hint: key!("cam-bring-in-hint"), group: CamGroup::Prepare })
    }

    /// The desk of the document of `view`; one a panic left is read as it stands.
    fn desk(&self, view: &BenchView<'_>) -> MutexGuard<'_, Desk> {
        crate::doc_desk::desk_of(&self.desk, view.document)
    }

    /// WHAT THE COMMAND ASKS: the bodies selected brought in at once; the window opened with nothing selected to bring
    /// in, or with what is selected ticked when a sheet is among it - its thickness is to be given first.
    pub(crate) fn asked(&self, view: &BenchView<'_>, section: &CamSection) -> Option<BenchAsk> {
        let sources = fresh_selected(view, section, view.selection.items());
        let sheet = sources.iter().find(|of| is_sheet(**of)).copied();
        if sheet.is_none() && !sources.is_empty() {
            return self.brought(Bringing { sources, thickness: None, unseen: self.unseen(view, section) });
        }
        if let Some(sheet) = sheet {
            let project = Project::of(view, section);
            let row = project.rows.iter().find(|row| row.fresh() == Some(sheet));
            let mut desk = self.desk(view);
            desk.shown = row.map(|row| row.id.clone());
            desk.ticked = sources.into_iter().collect();
        }
        Some(BenchAsk::Dialog(self.key.clone()))
    }

    /// The shapes `bringing` brought in, as one step.
    fn brought(&self, bringing: Bringing) -> Option<BenchAsk> {
        let Bringing { sources, thickness, unseen } = bringing;
        let picks = sources.into_iter().map(|of| SlotPut { slot: self.bodies.clone(), value: source_put(of) });
        let aside =
            unseen.into_iter().map(|part| SlotPut { slot: self.unseen.clone(), value: copy_whole(&self.own, part) });
        let request = request_on(&self.bench, CamStep::Import, picks.chain(aside).collect())?;
        Some(BenchAsk::Section(self.thick(request, thickness)))
    }

    /// THE PARTS LEFT OUT BY THEIR TICKS in the plan: a part brought in is laid as if they were not there, so with
    /// every part unticked it lies as the first one does.
    fn unseen(&self, view: &BenchView<'_>, section: &CamSection) -> Vec<PartCopyId> {
        let hidden = Hidden::of(view.eyes, &self.own, section);
        section.parts().map(|entry| entry.id).filter(|part| hidden.copy_hidden(*part)).collect()
    }

    /// `request` with the thickness of its sheets typed as `thickness`.
    fn thick(&self, mut request: SectionRequest, thickness: Option<Length>) -> SectionRequest {
        let set = |length: Length| FieldSet { field: self.thickness.clone(), input: ValueInput::Literal(length.mm) };
        request.values.extend(thickness.map(set));
        request
    }

    /// THE ROWS OF THE WINDOW: the tree of the project, and what is shown of it beside.
    pub(crate) fn rows(&self, view: &BenchView<'_>, section: &CamSection) -> Vec<UiRow> {
        let mut desk = self.desk(view);
        let project = Project::of(view, section);
        // a body or a sketch deleted, or brought in, is ticked no more
        let fresh: BTreeSet<SourceOf> = project.rows.iter().filter_map(ImportRow::fresh).collect();
        desk.ticked.retain(|of| fresh.contains(of));
        let items = (0..project.rows.len()).filter_map(|at| project.item(&desk, at)).collect();
        let search = Some(key!("cam-import-search"));
        let id = self.codes.tree.clone();
        let tree =
            UiRow::List(ListRow { id, items, picks: Vec::new(), carry: ListCarry::OntoView, search, heads: None });
        let columns = vec![
            Column { share: TREE_SHARE, rows: vec![tree], height: ColumnHeight::Held },
            Column { share: SHOWN_SHARE, rows: self.beside(&desk, &project), height: ColumnHeight::Scrolled },
        ];
        vec![UiRow::Columns(ColumnsRow { id: self.codes.columns.clone(), columns })]
    }

    /// What stands beside the tree: the row shown - its picture, its name, its size, how it stands - and the button
    /// that brings in.
    fn beside(&self, desk: &Desk, project: &Project<'_>) -> Vec<UiRow> {
        let shown = desk.shown.as_ref().and_then(|id| project.row(id));
        let shape = shown.and_then(ImportRow::shape);
        let mut rows = vec![UiRow::Picture(PictureRow { of: shape.and_then(|one| project.pictured(one.of)) })];
        rows.extend(shown.map(|row| UiRow::Heading(row.name.clone())));
        rows.extend(shape.and_then(|one| project.size(one, desk)).map(UiRow::Note));
        rows.extend(shown.and_then(|row| project.stands(row)).map(UiRow::Say));
        let held = shape.and_then(|one| project.held_sheet(one));
        rows.extend(held.map(|sheet| thickness_row(&self.codes.held_thickness, sheet.thickness())));
        if shape.is_some_and(|one| project.changed(one).is_some()) {
            rows.push(UiRow::Button(ButtonRow {
                word: builtin(key!("cam-import-again")),
                icon: None,
                does: ButtonDoes::Event(self.codes.again.clone()),
                hint: Some(builtin(key!("cam-reimport-hint"))),
                can: qymcad_tool::ButtonCan::Pressable,
            }));
        }
        rows.push(UiRow::Line);
        rows.push(UiRow::Note(if desk.ticked.is_empty() {
            Phrase::new(key!("cam-import-how"))
        } else {
            Phrase::new(key!("cam-import-ticked")).with("number", Arg::count(desk.ticked.len()))
        }));
        let sheets =
            desk.ticked.iter().any(|of| is_sheet(*of)) || shown.and_then(ImportRow::fresh).is_some_and(is_sheet);
        if sheets {
            rows.push(thickness_row(&self.codes.thickness, desk.thickness()));
        }
        rows.push(UiRow::Button(ButtonRow {
            word: builtin(key!("cam-import-take")),
            icon: Some(IconRef::Builtin(IconId::MachiningBringIn)),
            does: ButtonDoes::Event(self.codes.take.clone()),
            hint: Some(builtin(key!("cam-import-take-hint"))),
            can: qymcad_tool::ButtonCan::Pressable,
        }));
        rows
    }

    /// WHAT AN EVENT OF THE WINDOW ASKS; `None` for an event of another panel.
    pub(crate) fn event(&self, event: &UiEvent, view: &BenchView<'_>, section: &CamSection) -> Option<Vec<BenchAsk>> {
        let of_tree = |picked: &ListPicked| picked.row == self.codes.tree;
        let ask = match event {
            UiEvent::ListPicked(picked) if of_tree(picked) => {
                self.desk(view).shown = Some(picked.item.clone());
                None
            }
            UiEvent::ListTicked(picked) if of_tree(picked) => {
                let mut desk = self.desk(view);
                let project = Project::of(view, section);
                let sources: Vec<SourceOf> = project.fresh(project.place(&picked.item)).collect();
                ticked(&mut desk, &sources);
                None
            }
            UiEvent::ListOpened(picked) | UiEvent::ListCarriedOut(picked) if of_tree(picked) => {
                let mut desk = self.desk(view);
                let project = Project::of(view, section);
                desk.shown = Some(picked.item.clone());
                let unseen = self.unseen(view, section);
                self.row_taken(Pressed { desk: &desk, project: &project, unseen: &unseen }, project.place(&picked.item))
            }
            UiEvent::ListPressed(picked) if of_tree(picked) => {
                self.again(section, Project::of(view, section).row(&picked.item))
            }
            UiEvent::Button(code) if *code == self.codes.again => {
                let desk = self.desk(view);
                let project = Project::of(view, section);
                self.again(section, desk.shown.as_ref().and_then(|id| project.row(id)))
            }
            UiEvent::Button(code) if *code == self.codes.take => {
                let desk = self.desk(view);
                let project = Project::of(view, section);
                let unseen = self.unseen(view, section);
                if desk.ticked.is_empty() {
                    let at = desk.shown.as_ref().and_then(|id| project.place(id));
                    self.row_taken(Pressed { desk: &desk, project: &project, unseen: &unseen }, at)
                } else {
                    // in the order of the tree, not of the ticks
                    let fresh = project.rows.iter().filter_map(ImportRow::fresh);
                    let sources = fresh.filter(|of| desk.ticked.contains(of)).collect();
                    self.brought(Bringing { sources, thickness: Some(desk.thickness()), unseen })
                }
            }
            UiEvent::Numbered(Numbered { row, value: Some(value) }) if *row == self.codes.thickness => {
                self.desk(view).thickness = Some(Length::mm(*value));
                None
            }
            UiEvent::Numbered(Numbered { row, value: Some(value) }) if *row == self.codes.held_thickness => {
                let project = Project::of(view, section);
                let shown = self.desk(view).shown.clone();
                self.thickened(section, shown.and_then(|id| project.row(&id)), Length::mm(*value))
            }
            UiEvent::ListPicked(_)
            | UiEvent::ListTicked(_)
            | UiEvent::ListOpened(_)
            | UiEvent::ListCarriedOut(_)
            | UiEvent::ListPressed(_)
            | UiEvent::Button(_)
            | UiEvent::ListDeleted(_)
            | UiEvent::ListChosen(_)
            | UiEvent::ListCarried(_)
            | UiEvent::ChoiceMade(_)
            | UiEvent::Toggled(_)
            | UiEvent::Renamed(_)
            | UiEvent::Numbered(_)
            | UiEvent::TextGiven(_)
            | UiEvent::FolderChosen(_) => return None,
        };
        Some(ask.into_iter().collect())
    }

    /// What the row at `at` brings in, brought in; or the words why it brings in nothing: how its body stands, or that
    /// nothing is chosen.
    fn row_taken(&self, on: Pressed<'_>, at: Option<usize>) -> Option<BenchAsk> {
        let Pressed { desk, project, unseen } = on;
        let sources: Vec<SourceOf> = project.fresh(at).collect();
        if !sources.is_empty() {
            return self.brought(Bringing { sources, thickness: Some(desk.thickness()), unseen: unseen.to_vec() });
        }
        let row = at.and_then(|at| project.rows.get(at));
        let why = row.and_then(|row| {
            let stands = Arg::Phrase(Box::new(project.stands(row)?.phrase));
            let name = Arg::Phrase(Box::new(row.name.clone()));
            Some(Phrase::new(key!("cam-import-cannot")).with("name", name).with("why", stands))
        });
        let said = why.unwrap_or_else(|| Phrase::new(key!("cam-import-nothing")));
        Some(BenchAsk::Say(Notice::of(&Refusal::said(said, RefusalPlace::Whole))))
    }

    /// The part the body or the sheet of `row` was brought in as, brought in again.
    fn again(&self, section: &CamSection, row: Option<&ImportRow>) -> Option<BenchAsk> {
        let ImportState::BroughtIn(part) = row?.shape()?.state else { return None };
        part_request(section, &self.bench, CamStep::Reimport, part)
    }

    /// The sheet of `row` brought in again, `thickness` thick.
    fn thickened(&self, section: &CamSection, row: Option<&ImportRow>, thickness: Length) -> Option<BenchAsk> {
        let BenchAsk::Section(request) = self.again(section, row)? else { return None };
        Some(BenchAsk::Section(self.thick(request, Some(thickness))))
    }
}

/// What is brought in, how thick the sheets among it are, and the parts it is laid as if they were not there.
struct Bringing {
    sources: Vec<SourceOf>,
    thickness: Option<Length>,
    /// The parts left out by their ticks.
    unseen: Vec<PartCopyId>,
}

/// What a press of a row is answered from.
#[derive(Clone, Copy)]
struct Pressed<'a> {
    desk: &'a Desk,
    project: &'a Project<'a>,
    unseen: &'a [PartCopyId],
}

/// The sources `sources` ticked, or with every one of them ticked already, none.
fn ticked(desk: &mut Desk, sources: &[SourceOf]) {
    let all = sources.iter().all(|of| desk.ticked.contains(of));
    for of in sources {
        if all {
            let _was = desk.ticked.remove(of);
        } else {
            let _new = desk.ticked.insert(*of);
        }
    }
}

/// Whether `of` is a sheet cut by a sketch.
fn is_sheet(of: SourceOf) -> bool {
    body_of(of).is_none()
}

/// The body `of` is, if it is one.
fn body_of(of: SourceOf) -> Option<BodyRef> {
    match of {
        SourceOf::Body(body) => Some(body),
        SourceOf::Sketch(_) => None,
    }
}

/// The row `id` a thickness of a sheet is typed in.
fn thickness_row(id: &RowCode, thickness: Length) -> UiRow {
    let range = field_range(SheetSource::THICKNESS);
    UiRow::Number(NumberRow {
        id: id.clone(),
        caption: builtin(key!("cam-sheet-thickness")),
        value: Some(thickness.mm),
        spec: ValueSpec { quantity: Quantity::Length, range, number: NumberKind::Real, zero: ZeroRule::Refused },
        empty: qymcad_tool::NumberEmpty::Refused,
    })
}

impl<'a> Project<'a> {
    /// The project of `view` as it stands to the parts of `section`.
    fn of(view: &'a BenchView<'a>, section: &'a CamSection) -> Project<'a> {
        let said = view.standing.iter().map(|owned| &owned.item).filter(|seen| seen.notice.is_some());
        let said = said.map(|seen| &seen.about).collect();
        Project { view, section, rows: import_rows(view, section, view.doc.root()), said }
    }

    /// The place of the row `id`.
    fn place(&self, id: &RowCode) -> Option<usize> {
        self.rows.iter().position(|row| row.id == *id)
    }

    /// The row `id`.
    fn row(&self, id: &RowCode) -> Option<&ImportRow> {
        self.rows.iter().find(|row| row.id == *id)
    }

    /// What the row at `at` brings in; nothing for no row.
    fn fresh(&self, at: Option<usize>) -> impl Iterator<Item = SourceOf> {
        at.into_iter().flat_map(|at| fresh_of(&self.rows, at))
    }

    /// The item of the row at `at`.
    fn item(&self, desk: &Desk, at: usize) -> Option<ListItem> {
        let row = self.rows.get(at)?;
        let fresh = fresh_of(&self.rows, at).count();
        let ticked = fresh_of(&self.rows, at).filter(|of| desk.ticked.contains(of)).count();
        let shape = row.shape();
        let over = matches!(row.sort, ImportSort::Assembly | ImportSort::Several);
        let size = shape.and_then(|one| self.size(one, desk)).map(|words| ItemCell { words, hint: None, order: None });
        let again =
            || ItemButton { glyph: ItemGlyph::Turn, hint: Phrase::new(key!("cam-reimport-hint")), menu: Vec::new() };
        Some(ListItem {
            id: row.id.clone(),
            text: row.name.clone(),
            icon: Some(match row.sort {
                ImportSort::Assembly => IconRef::Glyph(ItemGlyph::Stack),
                ImportSort::Shape(ImportShape { of: SourceOf::Sketch(_), .. }) => {
                    IconRef::Builtin(IconId::SketchPolygon)
                }
                ImportSort::Unbuilt | ImportSort::Several | ImportSort::Shape(_) => IconRef::Glyph(ItemGlyph::Cube),
            }),
            about: None,
            delete: ItemDelete::Kept,
            lit: if desk.shown.as_ref() == Some(&row.id) { ItemLit::Lit } else { ItemLit::Plain },
            extras: ItemExtras {
                place: if over { ItemPlace::over(row.depth) } else { ItemPlace::at(row.depth) },
                tick: if fresh == 0 { ItemTick::Absent } else { TickCount { ticked, of: fresh }.tick() },
                picture: shape.and_then(|one| self.pictured(one.of)),
                said: self.stands(row).map(|notice| ItemSaid { notice, hint: None }).into_iter().collect(),
                button: shape.and_then(|one| self.changed(one)).map(|_| again()),
                cells: size.into_iter().collect(),
                ..ItemExtras::default()
            },
        })
    }

    /// The sheet `one` was brought in as.
    fn held_sheet(&self, one: ImportShape) -> Option<SheetSource> {
        let ImportState::BroughtIn(part) = one.state else { return None };
        self.section.part(part)?.source.shape.sheet()
    }

    /// The part of the section `one` was brought in as, when the rebuild saw that it changed since.
    fn changed(&self, one: ImportShape) -> Option<PartCopyId> {
        let ImportState::BroughtIn(part) = one.state else { return None };
        self.said.contains(&part_row(part)?).then_some(part)
    }

    /// How the row stands to the machining, in words; `None` for one that may be brought in.
    fn stands(&self, row: &ImportRow) -> Option<Notice> {
        let told = |tone, key| Some(Notice { tone, phrase: Phrase::new(key) });
        match row.sort {
            ImportSort::Assembly | ImportSort::Several => None,
            ImportSort::Unbuilt => told(Tone::Info, key!("cam-import-unbuilt")),
            ImportSort::Shape(one) => match one.state {
                ImportState::Fresh => None,
                ImportState::Mesh => told(Tone::Info, key!("cam-import-mesh")),
                ImportState::Sheet => told(Tone::Info, key!("cam-import-sheet")),
                ImportState::BroughtIn(_) if self.changed(one).is_some() => {
                    told(Tone::Warning, key!("cam-import-changed"))
                }
                ImportState::BroughtIn(_) => told(Tone::Done, key!("cam-import-here")),
            },
        }
    }

    /// The box of `one`: of a body as it stands in the CAD, of a sheet along its sketch - as thick as it was brought
    /// in, or as `desk` brings it.
    fn span(&self, one: ImportShape, desk: &Desk) -> Option<Span3> {
        match one.of {
            SourceOf::Body(body) => match self.view.facts.body_facts(body)?.bounds {
                Box3::Spanned(span) => Some(span),
                Box3::Empty => None,
            },
            SourceOf::Sketch(sketch) => {
                let sheet = self.held_sheet(one).or_else(|| SheetSource::new(sketch, desk.thickness()))?;
                let BenchView { doc, facts, evaluation, .. } = *self.view;
                crate::sheet::seen(SketchRead { doc, facts, evaluation }, sheet).ok().map(|seen| seen.laid)
            }
        }
    }

    /// The picture of `of`: a body as it is built, a sheet by the outlines its sketch cuts it by, seen straight on the
    /// sketch. `None` for a sketch that cuts none.
    fn pictured(&self, of: SourceOf) -> Option<PictureOf> {
        match of {
            SourceOf::Body(body) => Some(PictureOf::Body(body)),
            SourceOf::Sketch(sketch) => {
                let BenchView { doc, facts, evaluation, .. } = *self.view;
                let sheet = SheetSource::new(sketch, SheetSource::FIRST)?;
                let lines = crate::sheet::outlines(SketchRead { doc, facts, evaluation }, sheet).ok()?;
                Some(PictureOf::Drawing(lines.into()))
            }
        }
    }

    /// The sides of the box of `one`.
    fn size(&self, one: ImportShape, desk: &Desk) -> Option<Phrase> {
        let span = self.span(one, desk)?;
        Some(crate::sides::sides_said(Box3::Spanned(span).size()))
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
