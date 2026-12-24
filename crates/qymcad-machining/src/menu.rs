//! THE MENU OF A ROW OF THE PLAN, opened by the right button on it or over the view with it selected, and what the
//! general keys do to the rows selected: everything done with a part, a setup, a clamp, an operation or a manual step.
//! The one job owned here: which entry stands in it for what is selected and what it asks; the check of each change is
//! the section's, so an entry that would be refused stands greyed and says why.

use qymcad_cam::{
    CamOp, CamSection, FixtureId, OperationEntry, OperationId, PlanRow, RecordOp, RowUse, RowsCarryAsk, SetupId,
};
use qymcad_doc::LaidRef;
use qymcad_phrase::{Arg, Key, Phrase, Said, key};
use qymcad_tool::kit::KitFault;
use qymcad_tool::{
    ActionId, ActionSpelling, BenchAsk, Binding, CommandId, CommandRow, FieldKey, IconId, LaidNamed, Live, MenuDoes,
    MenuEntry, MenuItem, ReopenTarget, SectionRequest, SubMenu, ToolRequest, ViewMenu, WordsSet, WorkbenchId,
};

use crate::cam_step::CamStep;
use crate::command::{CommandHead, PickedCommand, picked_row};
use crate::named::{
    Named, RowSort, SectionRecord, SetupSort, carried_into, item_of, name_of_setup, put_of, record_of, request_on,
    setup_name,
};
use crate::picked::{OnePicked, PlanPicked};
use crate::plan::part_request;
use crate::plan_asks::NAME;
use crate::row_state::RowsRead;

/// The code of the command that copies the row selected.
pub(crate) const DUPLICATE: &str = "duplicate";
/// The code of the command that writes the program of what is selected.
pub(crate) const WRITE_PICKED: &str = "write-picked";
/// The code of the command that writes it by the copy as it was brought in.
pub(crate) const WRITE_COPIED: &str = "write-as-copied";
/// The code of the command that writes the setup sheet of the setup selected.
pub(crate) const WRITE_SHEET: &str = "write-sheet";
/// The code of the command that keeps the rows selected as a template of operations.
pub(crate) const SAVE_TEMPLATE: &str = "save-template";
/// The article of the help the commands of the rows are told in.
const ARTICLE: &str = "machining/index";

/// The commands on what is selected in the plan, as the registry holds them.
///
/// # Errors
///
/// A code or a key of one is none: a fault of this crate's own data.
pub(crate) fn commands(bench: &WorkbenchId) -> Result<Vec<CommandRow>, KitFault> {
    let head = |code, word, article| CommandHead { code, word, icon: IconId::MachiningProgram, article };
    let program = crate::WRITE_HEAD.article;
    let copied = Binding::parse("Ctrl+D").ok_or(KitFault::Action { code: DUPLICATE })?;
    let rows = [
        PickedCommand {
            head: CommandHead { icon: IconId::MachiningBench, ..head(DUPLICATE, key!("cam-menu-duplicate"), ARTICLE) },
            hint: key!("cam-menu-duplicate-hint"),
            key: copied,
        },
        PickedCommand {
            head: head(WRITE_PICKED, key!("cam-menu-write"), program),
            hint: key!("cam-menu-write-hint"),
            key: Binding::Unbound,
        },
        PickedCommand {
            head: head(WRITE_COPIED, key!("cam-write-as-copied"), program),
            hint: key!("cam-write-as-copied-hint"),
            key: Binding::Unbound,
        },
        PickedCommand {
            head: head(WRITE_SHEET, key!("cam-menu-write-sheet"), program),
            hint: key!("cam-menu-write-sheet-hint"),
            key: Binding::Unbound,
        },
        PickedCommand {
            head: CommandHead {
                icon: IconId::MachiningTemplate,
                ..head(SAVE_TEMPLATE, key!("cam-menu-save-template"), crate::template_tool::HEAD.article)
            },
            hint: key!("cam-menu-save-template-hint"),
            key: Binding::Unbound,
        },
    ];
    rows.iter().map(|row| picked_row(bench, row)).collect()
}

/// What the entries of the menu run, found once when the workbench is made.
#[derive(Clone, Debug)]
pub(crate) struct PlanMenu {
    bench: WorkbenchId,
    rename: ActionId,
    delete: ActionId,
}

/// What the menu is laid over.
pub(crate) struct MenuOver<'a> {
    /// The section.
    pub(crate) section: &'a CamSection,
    /// What its rows say.
    pub(crate) read: RowsRead<'a>,
    /// What of the plan is selected.
    pub(crate) picked: &'a PlanPicked,
}

/// An entry to be laid: its words and what it does.
fn entry(words: Key, does: MenuDoes) -> MenuItem {
    MenuItem::Entry(MenuEntry { words: Phrase::new(words), tip: None, live: Live::Yes, does })
}

/// The entry of the words `words` that asks `ask`; none where there is nothing to ask.
fn asking(words: Key, ask: Option<BenchAsk>) -> Option<MenuItem> {
    ask.map(|ask| entry(words, MenuDoes::Asks(vec![ask])))
}

/// The entry that opens the tool of the record `item` on it.
fn edited(item: LaidRef) -> MenuItem {
    let reopened = BenchAsk::Tool(ToolRequest::Reopen(ReopenTarget::AddOn(item)));
    entry(key!("act-edit"), MenuDoes::Asks(vec![reopened]))
}

/// An entry that stands greyed.
struct Greyed {
    words: Phrase,
    /// What it says under the pointer.
    why: Phrase,
}

/// The entry `asked`, greyed, saying why.
fn greyed(asked: Greyed) -> MenuItem {
    let Greyed { words, why } = asked;
    MenuItem::Entry(MenuEntry { words, tip: Some(why), live: Live::Greyed, does: MenuDoes::Asks(Vec::new()) })
}

impl PlanMenu {
    /// The menu of the workbench `bench`.
    ///
    /// # Errors
    ///
    /// A general action it runs is none.
    pub(crate) fn new(bench: &WorkbenchId) -> Result<PlanMenu, KitFault> {
        let general = |code: &'static str| {
            ActionId::new(ActionSpelling { area: "general", action: code }).ok_or(KitFault::Action { code })
        };
        Ok(PlanMenu { bench: bench.clone(), rename: general("rename")?, delete: general("delete")? })
    }

    /// The command `code` of the workbench, run as its key runs it.
    fn command(&self, code: &str) -> Option<MenuDoes> {
        let command = qymcad_value::Code::new(code).ok()?;
        Some(MenuDoes::Command(CommandId { bench: self.bench.clone(), command }))
    }

    /// THE MENU over what is selected; `None` with nothing of the plan selected.
    pub(crate) fn over(&self, over: &MenuOver<'_>) -> Option<ViewMenu> {
        let delete = entry(key!("props-delete"), MenuDoes::General(self.delete.clone()));
        let mut items = match over.picked.one() {
            Some(OnePicked::Part(part)) => {
                let again = part_request(over.section, &self.bench, CamStep::Reimport, part);
                let laid = self.command(crate::lay_tool::TOOL).map(|does| entry(key!("cam-lay-part"), does));
                let compared = self.command(crate::compare_tool::TOOL).map(|does| entry(key!("cam-compare"), does));
                laid.into_iter().chain(asking(key!("cam-reimport-hint"), again)).chain(compared).collect()
            }
            Some(OnePicked::Setup(setup)) => self.setup(over, setup),
            Some(OnePicked::Row(row)) => self.row(over, row),
            Some(OnePicked::Fixture(fixture)) => vec![edited(item_of(fixture))],
            None if *over.picked == PlanPicked::default() => return None,
            None => self.several(over),
        };
        if !items.is_empty() {
            items.push(MenuItem::Line);
        }
        items.push(delete);
        Some(ViewMenu { items })
    }

    /// The entries every record opens its menu with: it edited, renamed and copied.
    fn changed(&self, item: LaidRef) -> Vec<MenuItem> {
        let copied = self.command(DUPLICATE).map(|does| entry(key!("cam-menu-duplicate"), does));
        let mut items = vec![edited(item), entry(key!("act-rename"), MenuDoes::General(self.rename.clone()))];
        items.extend(copied);
        items
    }

    /// The entries of a setup.
    fn setup(&self, over: &MenuOver<'_>, setup: SetupId) -> Vec<MenuItem> {
        let named = Named { id: setup, sort: SetupSort::Setup };
        let mut items = self.changed(item_of(named));
        let active = over.section.active_setup().is_some_and(|entry| entry.id == setup);
        if !active {
            let ask = put_of(named).and_then(|put| request_on(&self.bench, CamStep::ActivateSetup, vec![put]));
            items.extend(asking(key!("cam-menu-activate"), ask.map(BenchAsk::Section)));
        }
        items.extend(self.used(over, SuppressWords::Setup));
        items.push(self.by_tools(over, named));
        items.extend(self.templates());
        items.push(MenuItem::Line);
        items.extend(self.command(crate::simulate_tool::TOOL).map(|does| entry(key!("cam-simulate"), does)));
        items.extend(self.written(over.read.old_copy_in(setup).map(|old| old.phrase)));
        items.extend(self.command(WRITE_SHEET).map(|does| entry(key!("cam-menu-write-sheet"), does)));
        items
    }

    /// THE ENTRY THAT PUTS THE OPERATIONS OF A SETUP IN THE ORDER OF THEIR CUTTERS, saying the changes of the cutter
    /// before and after; greyed, saying why, when they stand so already.
    fn by_tools(&self, over: &MenuOver<'_>, setup: Named<SetupId>) -> MenuItem {
        let order = over.section.tool_order(setup.id);
        let ask = put_of(setup).and_then(|put| request_on(&self.bench, CamStep::OrderByTools, vec![put]));
        let refused = qymcad_cam::check(over.section, &CamOp::Record(RecordOp::OrderByTools(setup.id)));
        match (order, ask, refused) {
            (Some(made), Some(ask), None) => {
                let words = Phrase::new(key!("cam-menu-order-by-tools-changes"))
                    .with("before", Arg::count(u64::from(made.before)))
                    .with("after", Arg::count(u64::from(made.after)));
                MenuItem::Entry(MenuEntry {
                    words,
                    tip: None,
                    live: Live::Yes,
                    does: MenuDoes::Asks(vec![BenchAsk::Section(ask)]),
                })
            }
            (_, _, refused) => greyed(Greyed {
                words: Phrase::new(key!("cam-menu-order-by-tools")),
                why: refused.map_or_else(|| Phrase::new(key!("cam-order-unchanged")), |refused| refused.phrase()),
            }),
        }
    }

    /// The entries of an operation or of a manual step.
    fn row(&self, over: &MenuOver<'_>, row: Named<OperationId>) -> Vec<MenuItem> {
        let mut items = self.changed(item_of(row));
        items.extend(self.taken_again(over, row));
        items.push(self.elsewhere(over));
        items.extend(self.used(over, SuppressWords::Rows));
        items.extend(self.command(SAVE_TEMPLATE).map(|does| entry(key!("cam-menu-save-template"), does)));
        items.extend(self.command(crate::pattern_tool::TOOL).map(|does| entry(key!("cam-pattern"), does)));
        let Some(op) = over.section.operation(row.id) else { return items };
        items.push(MenuItem::Line);
        items.extend(self.command(crate::simulate_tool::TOOL).map(|does| entry(key!("cam-menu-simulate-from"), does)));
        let old = over.read.old_copy(OperationEntry { id: row.id, op });
        items.extend(self.written(old.map(|old| old.phrase)));
        items
    }

    /// The entry that takes the curves of an operation, the holes of a sketch or the face its tool is touched off on
    /// again, while the sketch they are of changed or their part was brought in again since.
    fn taken_again(&self, over: &MenuOver<'_>, row: Named<OperationId>) -> Option<MenuItem> {
        let op = over.section.operation(row.id)?;
        let old = OperationEntry { id: row.id, op };
        // holes are taken again whether of a sketch or of a copy: the walls of the copy carried onto the one held
        let of_holes = op.kind.holes().is_some();
        let word = if of_holes { key!("cam-take-holes-again") } else { key!("cam-take-again") };
        let takes = !op.kind.curves().is_empty() || of_holes || op.zero.face().is_some();
        if !takes || (!over.section.lies_on_old_copy(op) && over.read.sketch_moved(old).is_none()) {
            return None;
        }
        let step = if of_holes { CamStep::TakeHolesAgain } else { CamStep::TakeAgain };
        let ask = request_on(&self.bench, step, vec![put_of(row)?]);
        asking(word, ask.map(BenchAsk::Section))
    }

    /// The entries of several things selected: those that work on all of them.
    fn several(&self, over: &MenuOver<'_>) -> Vec<MenuItem> {
        if !over.picked.parts.is_empty() || !over.picked.fixtures.is_empty() {
            return Vec::new();
        }
        let mut items = Vec::new();
        if over.picked.setups.is_empty() {
            items.push(self.elsewhere(over));
        }
        items.extend(self.used(over, SuppressWords::Rows));
        items.extend(self.command(SAVE_TEMPLATE).map(|does| entry(key!("cam-menu-save-template"), does)));
        items.extend(self.command(crate::pattern_tool::TOOL).map(|does| entry(key!("cam-pattern"), does)));
        items
    }

    /// The entries of the templates of a setup: its rows kept as one, one laid in it.
    fn templates(&self) -> Vec<MenuItem> {
        let saved = self.command(SAVE_TEMPLATE).map(|does| entry(key!("cam-menu-save-template"), does));
        let laid = self.command(crate::template_tool::TOOL).map(|does| entry(key!("cam-apply-template"), does));
        saved.into_iter().chain(laid).collect()
    }

    /// The entry that writes the program: over an old copy, `old`, the one that says it writes by it.
    fn written(&self, old: Option<Phrase>) -> Option<MenuItem> {
        let Some(old) = old else { return self.command(WRITE_PICKED).map(|does| entry(key!("cam-menu-write"), does)) };
        let words = Phrase::new(key!("cam-write-as-copied"));
        let does = self.command(WRITE_COPIED)?;
        Some(MenuItem::Entry(MenuEntry { words, tip: Some(old), live: Live::Yes, does }))
    }

    /// The entry that leaves the rows selected out of the work, or works them again where all are left out; none for
    /// a setup of no row.
    fn used(&self, over: &MenuOver<'_>, words: SuppressWords) -> Option<MenuItem> {
        let rows = over.picked.rows_of(over.section);
        let worked =
            over.section.rows().any(|entry| entry.used == RowUse::Worked && rows.iter().any(|row| row.id == entry.id));
        let step = if worked { CamStep::LeaveOut } else { CamStep::Work };
        let picks = rows.iter().filter_map(|row| put_of(*row)).collect();
        let ask = request_on(&self.bench, step, picks).filter(|request| !request.picks.is_empty());
        asking(words.of(step), ask.map(BenchAsk::Section))
    }

    /// The setups the rows selected may be put into, each that may not greyed with why.
    fn elsewhere(&self, over: &MenuOver<'_>) -> MenuItem {
        let words = Phrase::new(key!("cam-menu-to-setup"));
        let rows = &over.picked.rows;
        let ids: Vec<OperationId> = rows.iter().map(|row| row.id).collect();
        let homes = || ids.iter().filter_map(|id| over.section.row(*id)).map(PlanRow::setup);
        let others = over.section.setups().enumerate().filter(|(_, entry)| homes().any(|home| home != entry.id));
        let items: Vec<MenuItem> = others
            .filter_map(|(place, entry)| {
                let name = setup_name(place, entry.setup);
                let ask = RowsCarryAsk { rows: ids.clone(), setup: entry.id };
                let refused = qymcad_cam::check(over.section, &CamOp::Record(RecordOp::CarryRows(ask)));
                if let Some(refusal) = refused {
                    return Some(greyed(Greyed { words: name, why: refusal.phrase() }));
                }
                let does = MenuDoes::Asks(vec![carried_into(&self.bench, rows, entry.id)?]);
                Some(MenuItem::Entry(MenuEntry { words: name, tip: None, live: Live::Yes, does }))
            })
            .collect();
        if items.is_empty() {
            return greyed(Greyed { words, why: Phrase::new(key!("cam-menu-no-other-setup")) });
        }
        MenuItem::Sub(SubMenu { words, items })
    }

    /// WHAT COPIES THE ONE ROW SELECTED ASKS; `None` for a part, for several and for nothing.
    pub(crate) fn duplicated(&self, picked: &PlanPicked) -> Option<BenchAsk> {
        let request = match picked.one()? {
            OnePicked::Part(_) | OnePicked::Fixture(_) => return None,
            OnePicked::Setup(id) => {
                let put = put_of(Named { id, sort: SetupSort::Setup })?;
                request_on(&self.bench, CamStep::DuplicateSetup, vec![put])
            }
            OnePicked::Row(row) => request_on(&self.bench, CamStep::DuplicateRow, vec![put_of(row)?]),
        };
        request.map(BenchAsk::Section)
    }

    /// WHAT DELETES WHAT IS SELECTED ASKS: the rows in one step, the clamps in one, then each setup with what is left
    /// in it, then each part - a part a setup still holds is refused in words.
    pub(crate) fn deleted(&self, section: &CamSection, picked: &PlanPicked) -> Vec<BenchAsk> {
        let in_setup =
            |row: &Named<OperationId>| section.row(row.id).is_some_and(|held| picked.setups.contains(&held.setup()));
        let rows: Vec<_> = picked.rows.iter().filter(|row| !in_setup(row)).filter_map(|row| put_of(*row)).collect();
        let removed = |step, picks: Vec<_>| request_on(&self.bench, step, picks).map(BenchAsk::Section);
        let mut asks = Vec::new();
        if !rows.is_empty() {
            asks.extend(removed(OperationId::REMOVE, rows));
        }
        // a clamp of a setup selected goes with the setup
        let with_setup = |named: &Named<FixtureId>| {
            section.fixture(named.id).is_some_and(|held| picked.setups.contains(&held.setup))
        };
        let clamps: Vec<_> =
            picked.fixtures.iter().filter(|named| !with_setup(named)).filter_map(|named| put_of(*named)).collect();
        if !clamps.is_empty() {
            asks.extend(removed(FixtureId::REMOVE, clamps));
        }
        let setups = picked.setups.iter().filter_map(|id| put_of(Named { id: *id, sort: SetupSort::Setup }));
        asks.extend(setups.filter_map(|put| removed(SetupId::REMOVE, vec![put])));
        let parts = picked.parts.iter().filter_map(|part| part_request(section, &self.bench, CamStep::Remove, *part));
        asks.extend(parts);
        asks
    }

    /// WHAT THE NAME `named` TYPED FOR A ROW ASKS: the setup or the operation named so, the words of a manual step
    /// said so; `None` for a part, whose name is the CAD's.
    pub(crate) fn renamed(&self, section: &CamSection, named: &LaidNamed) -> Option<BenchAsk> {
        let request = |step, put, field: &str| {
            let words = vec![WordsSet { field: FieldKey::new(field).ok()?, text: named.name.clone() }];
            Some(BenchAsk::Section(SectionRequest { words, ..request_on(&self.bench, step, vec![put])? }))
        };
        if let Some(setup) = record_of::<SetupId>(named.item) {
            return request(CamStep::Rename, put_of(setup)?, NAME);
        }
        let row = record_of::<OperationId>(named.item)?;
        match section.row(row.id)? {
            PlanRow::Operation(_) => request(CamStep::Rename, put_of(row)?, NAME),
            PlanRow::Manual(_) => request(CamStep::ChangeManual, put_of(row)?, crate::manuals::WORDS),
        }
    }
}

/// THE NAME THE ROW OF `item` SHOWS, to be typed over; `None` for a part, whose name is the CAD's, and for what is no
/// row of the plan.
pub(crate) fn name_shown(section: &CamSection, item: LaidRef) -> Option<Phrase> {
    if let Some(setup) = record_of::<SetupId>(item) {
        return name_of_setup(section, setup.id);
    }
    let row = record_of::<OperationId>(item)?;
    match section.row(row.id)? {
        PlanRow::Operation(_) => crate::named::name_of_operation(section, row.id),
        PlanRow::Manual(step) => {
            Some(Phrase::new(key!("cam-plan-manual-row")).with("words", Arg::Text(step.words.as_str().to_owned())))
        }
    }
}

/// How the entry that leaves rows out is said.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum SuppressWords {
    /// Of the rows selected.
    Rows,
    /// Of every row of a setup.
    Setup,
}

impl SuppressWords {
    /// The words of the entry that makes `step`.
    fn of(self, step: CamStep) -> Key {
        match (self, step == CamStep::Work) {
            (SuppressWords::Rows, false) => key!("act-suppress"),
            (SuppressWords::Rows, true) => key!("act-unsuppress"),
            (SuppressWords::Setup, false) => key!("cam-menu-suppress-all"),
            (SuppressWords::Setup, true) => key!("cam-menu-unsuppress-all"),
        }
    }
}

/// The id of the row `row` where it is cut: an operation and no manual step.
pub(crate) fn is_cut(row: Named<OperationId>) -> Option<OperationId> {
    (row.sort != RowSort::Manual).then_some(row.id)
}
