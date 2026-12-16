//! THE WINDOW "BRING PARTS IN" and its command: the project as a tree under a search, each part with its picture, its
//! size and how it stands to the machining, ticked one by one or an assembly at a time and brought in as one step. The
//! one job owned here: what stands in the window and what a press of it asks. With parts selected before the command
//! they come in at once and the window stays closed. What may come in is read by [`crate::import_rows`].

use std::collections::BTreeSet;
use std::num::NonZeroU8;
use std::sync::{Mutex, MutexGuard, PoisonError};

use qymcad_cam::{CamSection, PartCopyId};
use qymcad_doc::{BodyRef, ItemRef, Refusal, RefusalPlace};
use qymcad_math::Box3;
use qymcad_notice::Notice;
use qymcad_phrase::{Arg, LengthArg, Phrase, Tone, UnitWritten, key};
use qymcad_select::Picked;
use qymcad_tool::kit::{KitFault, builtin};
use qymcad_tool::{
    BenchAsk, BenchView, ButtonDoes, ButtonRow, Column, ColumnsRow, CommandRow, DialogKey, IconId, IconRef, ItemButton,
    ItemCell, ItemDelete, ItemExtras, ItemGlyph, ItemLit, ItemPlace, ItemSaid, ItemTick, ListCarry, ListItem,
    ListPicked, ListRow, PanelCode, PictureRow, RowCode, SlotKey, SlotPut, SlotValue, TickCount, UiEvent, UiRow,
    WorkbenchId, window_key,
};

use crate::command::{BarCommand, CamGroup, CommandHead, action_row};
use crate::import_rows::{ImportBody, ImportRow, ImportSort, ImportState, fresh_of, fresh_selected, import_rows};
use crate::named::request_on;
use crate::plan::{part_request, part_row};
use crate::section::CamStep;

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
/// The slot of the bodies brought in, in the request on the section.
const BODIES: &str = "bodies";
/// The shares of the width: the tree, the part shown.
const SHARES: [NonZeroU8; 2] = [Column::share(7), Column::share(4)];

/// The rows of the window, as their events name them.
#[derive(Clone, Debug)]
struct Codes {
    tree: RowCode,
    columns: RowCode,
    take: RowCode,
    again: RowCode,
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
    desk: Mutex<Desk>,
}

/// What the person has on the desk of the window, of one document.
#[derive(Debug, Default)]
struct Desk {
    /// The document it is of ([`BenchView::document`]): another one opened begins with nothing ticked.
    document: u64,
    /// The bodies ticked.
    ticked: BTreeSet<BodyRef>,
    /// The row shown on the right.
    shown: Option<RowCode>,
}

/// The project as the window reads it for a frame.
struct Project<'a> {
    view: &'a BenchView<'a>,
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
    pub(crate) fn new(bench: &WorkbenchId) -> Result<ImportWindow, KitFault> {
        let panel = PanelCode::new(PANEL)?;
        let codes = Codes {
            tree: RowCode::new("import-tree")?,
            columns: RowCode::new("import-columns")?,
            take: RowCode::new("import-take")?,
            again: RowCode::new("import-again")?,
        };
        let key = window_key(bench, &panel)?;
        let bodies = SlotKey::new(BODIES)?;
        Ok(ImportWindow { panel, key, bench: bench.clone(), codes, bodies, desk: Mutex::default() })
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
        let mut desk = self.desk.lock().unwrap_or_else(PoisonError::into_inner);
        if desk.document != view.document {
            *desk = Desk { document: view.document, ..Desk::default() };
        }
        desk
    }

    /// WHAT THE COMMAND ASKS: what is selected brought in at once, or the window opened with nothing of it to bring in.
    pub(crate) fn asked(&self, view: &BenchView<'_>, section: &CamSection) -> Option<BenchAsk> {
        let bodies = fresh_selected(view, section, view.selection.items());
        if bodies.is_empty() { Some(BenchAsk::Dialog(self.key.clone())) } else { self.brought(bodies) }
    }

    /// The bodies `bodies` brought in, as one step.
    fn brought(&self, bodies: Vec<BodyRef>) -> Option<BenchAsk> {
        let value = |body| SlotValue::Item(Picked::whole(ItemRef::Body(body)));
        let picks = bodies.into_iter().map(|body| SlotPut { slot: self.bodies.clone(), value: value(body) });
        request_on(&self.bench, CamStep::Import, picks.collect()).map(BenchAsk::Section)
    }

    /// THE ROWS OF THE WINDOW: the tree of the project, and what is shown of it beside.
    pub(crate) fn rows(&self, view: &BenchView<'_>, section: &CamSection) -> Vec<UiRow> {
        let mut desk = self.desk(view);
        let project = Project::of(view, section);
        // a body deleted, or brought in, is ticked no more
        let fresh: BTreeSet<BodyRef> = project.rows.iter().filter_map(ImportRow::fresh).collect();
        desk.ticked.retain(|body| fresh.contains(body));
        let items = (0..project.rows.len()).filter_map(|at| project.item(&desk, at)).collect();
        let search = Some(key!("cam-import-search"));
        let id = self.codes.tree.clone();
        let tree = UiRow::List(ListRow { id, items, picks: Vec::new(), carry: ListCarry::OntoView, search });
        let columns = SHARES.into_iter().zip([vec![tree], self.beside(&desk, &project)]);
        let columns = columns.map(|(share, rows)| Column { share, rows }).collect();
        vec![UiRow::Columns(ColumnsRow { id: self.codes.columns.clone(), columns })]
    }

    /// What stands beside the tree: the row shown - its picture, its name, its size, how it stands - and the button
    /// that brings in.
    fn beside(&self, desk: &Desk, project: &Project<'_>) -> Vec<UiRow> {
        let shown = desk.shown.as_ref().and_then(|id| project.row(id));
        let body = shown.and_then(|row| if let ImportSort::Body(one) = row.sort { Some(one) } else { None });
        let mut rows = vec![UiRow::Picture(PictureRow { body: body.map(|one| one.body) })];
        rows.extend(shown.map(|row| UiRow::Heading(row.name.clone())));
        rows.extend(body.and_then(|one| project.size(one.body)).map(UiRow::Note));
        rows.extend(shown.and_then(|row| project.stands(row)).map(UiRow::Say));
        if body.is_some_and(|one| project.changed(one).is_some()) {
            rows.push(UiRow::Button(ButtonRow {
                word: builtin(key!("cam-import-again")),
                icon: None,
                does: ButtonDoes::Event(self.codes.again.clone()),
                hint: Some(builtin(key!("cam-reimport-hint"))),
            }));
        }
        rows.push(UiRow::Line);
        rows.push(UiRow::Note(if desk.ticked.is_empty() {
            Phrase::new(key!("cam-import-how"))
        } else {
            Phrase::new(key!("cam-import-ticked")).with("number", Arg::count(desk.ticked.len()))
        }));
        rows.push(UiRow::Button(ButtonRow {
            word: builtin(key!("cam-import-take")),
            icon: Some(IconRef::Builtin(IconId::MachiningBringIn)),
            does: ButtonDoes::Event(self.codes.take.clone()),
            hint: Some(builtin(key!("cam-import-take-hint"))),
        }));
        rows
    }

    /// WHAT AN EVENT OF THE WINDOW ASKS; `None` for an event of another panel.
    pub(crate) fn event(&self, event: &UiEvent, view: &BenchView<'_>, section: &CamSection) -> Option<Vec<BenchAsk>> {
        let of_tree = |picked: &ListPicked| picked.row == self.codes.tree;
        let on_desk = || Pressed { desk: self.desk(view), project: Project::of(view, section) };
        let ask = match event {
            UiEvent::ListPicked(picked) if of_tree(picked) => {
                self.desk(view).shown = Some(picked.item.clone());
                None
            }
            UiEvent::ListTicked(picked) if of_tree(picked) => {
                let Pressed { mut desk, project } = on_desk();
                let bodies: Vec<BodyRef> = project.fresh(project.place(&picked.item)).collect();
                ticked(&mut desk, &bodies);
                None
            }
            UiEvent::ListOpened(picked) | UiEvent::ListCarriedOut(picked) if of_tree(picked) => {
                let Pressed { mut desk, project } = on_desk();
                desk.shown = Some(picked.item.clone());
                self.row_taken(&project, project.place(&picked.item))
            }
            UiEvent::ListPressed(picked) if of_tree(picked) => {
                self.again(section, Project::of(view, section).row(&picked.item))
            }
            UiEvent::Button(code) if *code == self.codes.again => {
                let Pressed { desk, project } = on_desk();
                self.again(section, desk.shown.as_ref().and_then(|id| project.row(id)))
            }
            UiEvent::Button(code) if *code == self.codes.take => {
                let Pressed { desk, project } = on_desk();
                if desk.ticked.is_empty() {
                    self.row_taken(&project, desk.shown.as_ref().and_then(|id| project.place(id)))
                } else {
                    // in the order of the tree, not of the ticks
                    let fresh = project.rows.iter().filter_map(ImportRow::fresh);
                    self.brought(fresh.filter(|body| desk.ticked.contains(body)).collect())
                }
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
            | UiEvent::TextGiven(_) => return None,
        };
        Some(ask.into_iter().collect())
    }

    /// What the row at `at` brings in, brought in; or the words why it brings in nothing: how its body stands, or that
    /// nothing is chosen.
    fn row_taken(&self, project: &Project<'_>, at: Option<usize>) -> Option<BenchAsk> {
        let bodies: Vec<BodyRef> = project.fresh(at).collect();
        if !bodies.is_empty() {
            return self.brought(bodies);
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

    /// The part the body of `row` was brought in as, brought in again.
    fn again(&self, section: &CamSection, row: Option<&ImportRow>) -> Option<BenchAsk> {
        let ImportSort::Body(ImportBody { state: ImportState::BroughtIn(part), .. }) = row?.sort else { return None };
        part_request(section, &self.bench, CamStep::Reimport, part)
    }
}

/// What an event of the window is answered from.
struct Pressed<'d, 'p> {
    desk: MutexGuard<'d, Desk>,
    project: Project<'p>,
}

/// The bodies `bodies` ticked, or with every one of them ticked already, none.
fn ticked(desk: &mut Desk, bodies: &[BodyRef]) {
    let all = bodies.iter().all(|body| desk.ticked.contains(body));
    for body in bodies {
        if all {
            let _was = desk.ticked.remove(body);
        } else {
            let _new = desk.ticked.insert(*body);
        }
    }
}

impl<'a> Project<'a> {
    /// The project of `view` as it stands to the parts of `section`.
    fn of(view: &'a BenchView<'a>, section: &CamSection) -> Project<'a> {
        let said = view.standing.iter().map(|owned| &owned.item).filter(|seen| seen.notice.is_some());
        let said = said.map(|seen| &seen.about).collect();
        Project { view, rows: import_rows(view, section, view.doc.root()), said }
    }

    /// The place of the row `id`.
    fn place(&self, id: &RowCode) -> Option<usize> {
        self.rows.iter().position(|row| row.id == *id)
    }

    /// The row `id`.
    fn row(&self, id: &RowCode) -> Option<&ImportRow> {
        self.rows.iter().find(|row| row.id == *id)
    }

    /// The bodies the row at `at` brings in; none for no row.
    fn fresh(&self, at: Option<usize>) -> impl Iterator<Item = BodyRef> {
        at.into_iter().flat_map(|at| fresh_of(&self.rows, at))
    }

    /// The item of the row at `at`.
    fn item(&self, desk: &Desk, at: usize) -> Option<ListItem> {
        let row = self.rows.get(at)?;
        let fresh = fresh_of(&self.rows, at).count();
        let ticked = fresh_of(&self.rows, at).filter(|body| desk.ticked.contains(body)).count();
        let body = if let ImportSort::Body(one) = row.sort { Some(one) } else { None };
        let over = matches!(row.sort, ImportSort::Assembly | ImportSort::Bodies);
        let size = body.and_then(|one| self.size(one.body)).map(|words| ItemCell { words, hint: None });
        let again =
            || ItemButton { glyph: ItemGlyph::Turn, hint: Phrase::new(key!("cam-reimport-hint")), menu: Vec::new() };
        Some(ListItem {
            id: row.id.clone(),
            text: row.name.clone(),
            icon: Some(IconRef::Glyph(match row.sort {
                ImportSort::Assembly => ItemGlyph::Stack,
                ImportSort::Unbuilt | ImportSort::Bodies | ImportSort::Body(_) => ItemGlyph::Cube,
            })),
            about: None,
            delete: ItemDelete::Kept,
            lit: if desk.shown.as_ref() == Some(&row.id) { ItemLit::Lit } else { ItemLit::Plain },
            extras: ItemExtras {
                place: if over { ItemPlace::over(row.depth) } else { ItemPlace::at(row.depth) },
                tick: if fresh == 0 { ItemTick::Absent } else { TickCount { ticked, of: fresh }.tick() },
                picture: body.map(|one| one.body),
                said: self.stands(row).map(|notice| ItemSaid { notice, hint: None }).into_iter().collect(),
                button: body.and_then(|one| self.changed(one)).map(|_| again()),
                cells: size.into_iter().collect(),
                ..ItemExtras::default()
            },
        })
    }

    /// The part of the section the body of `one` was brought in as, when the rebuild saw that it changed since.
    fn changed(&self, one: ImportBody) -> Option<PartCopyId> {
        let ImportState::BroughtIn(part) = one.state else { return None };
        self.said.contains(&part_row(part)?).then_some(part)
    }

    /// How the row stands to the machining, in words; `None` for one that may be brought in.
    fn stands(&self, row: &ImportRow) -> Option<Notice> {
        let told = |tone, key| Some(Notice { tone, phrase: Phrase::new(key) });
        match row.sort {
            ImportSort::Assembly | ImportSort::Bodies => None,
            ImportSort::Unbuilt => told(Tone::Info, key!("cam-import-unbuilt")),
            ImportSort::Body(one) => match one.state {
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

    /// The sides of the box of `body` as it stands in the CAD.
    fn size(&self, body: BodyRef) -> Option<Phrase> {
        let Box3::Spanned(span) = self.view.facts.body_facts(body)?.bounds else { return None };
        let long = |mm: f64, unit| Arg::Length(LengthArg { mm, unit });
        let sides = Phrase::new(key!("cam-import-size"))
            .with("x", long(span.max.x - span.min.x, UnitWritten::Left))
            .with("y", long(span.max.y - span.min.y, UnitWritten::Left))
            .with("z", long(span.max.z - span.min.z, UnitWritten::After));
        Some(sides)
    }
}
