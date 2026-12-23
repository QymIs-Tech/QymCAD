//! THE PANEL "WORK PLAN": one tree of the parts brought into the machining, each with its mark when its part changed in
//! the CAD or was deleted there, and of the setups over their operations and the manual steps between them, each with
//! its tool, its time and its state ([`crate::row_state`]). A row is selected by a click and opened by a double one;
//! what is done with it stands in the menu of its right button ([`crate::menu`]). The one job owned here: the rows of
//! the plan read off the Machining's section, and the requests on the section a part and the button of a setup make.

use std::collections::BTreeMap;

use qymcad_cam::{
    CamOperation, CamSection, CamTool, Drift, Fingerprint, FixtureId, FixtureShape, ImportedPart, OperationEntry,
    OperationId, PartCopyId, PartEntry, PlanRow, RowUse, Seen, SetupEntry, SetupId, ShapeSource, drift,
};
use qymcad_doc::{AnyId, SideFile, display_name, shown_name};
use qymcad_math::Bits128;
use qymcad_ops::SketchRead;
use qymcad_phrase::{Arg, DisplayName, Key, LengthArg, Notice, Phrase, Tone, UnitWritten, key};
use qymcad_pick::WantKind;
use qymcad_tool::{
    BenchAsk, BenchView, Fold, IconId, IconRef, ItemButton, ItemCell, ItemDelete, ItemExtras, ItemGlyph, ItemLit,
    ItemPlace, ItemState, ItemUnder, ListCarry, ListItem, ListPicked, ListRow, RowCode, SectionRequest, ShapeDoor,
    SlotKey, SlotPut, UiRow, Watched, WorkState, WorkbenchId,
};

use crate::cam_step::CamStep;
use crate::eyes::Hidden;
use crate::fixtures::FixtureKind;
use crate::import_rows::{source_put, sources_now};
use crate::kept::OwnSection;
use crate::kit::{KitAt, KitFrom, flying_of, machine_of};
use crate::laid::copy_item;
use crate::marks::offset_said;
use crate::named::{
    FixtureSort, Named, PLAN, RowNamed, RowSort, SetupSort, opened, record_picked, record_request, record_row,
    request_on, rows_named, setup_name,
};
use crate::row_state::{RowsOf, RowsRead, SeenNamed, SetupTime, time_of, worst_of};
use crate::section::shape_of;
use crate::simulate_tool::clock;
use crate::tools::tool_name;

/// The beginning of the code of the item of a part: the number of its id follows.
const PART_ITEM: &str = "part-";

/// The code of the row of the part `id`.
pub(crate) fn part_row(id: PartCopyId) -> Option<RowCode> {
    RowCode::numbered(PART_ITEM, id.raw())
}

/// THE PART THE ROW `picked` OF THE PLAN NAMES: the reverse of [`part_row`]; `None` for another row or list.
pub(crate) fn part_picked(picked: &ListPicked) -> Option<PartCopyId> {
    if picked.row.as_str() != PLAN {
        return None;
    }
    Some(PartCopyId::of_raw(picked.item.number(PART_ITEM)?))
}

/// The slot the part a row names is put in, in a request of a row.
const PART_SLOT: &str = "part";

/// WHAT STANDS OF THE PARTS after a rebuild: a part whose source changed in the CAD, or is gone from it, with the words
/// that say so. A recipe that moved is told a change only by the shape: the body is copied as the kernel saves it and
/// its digest compared with the copy kept, as the recipe moves with the quality of the meshes too.
pub(crate) fn watched(view: &BenchView<'_>, own: &OwnSection, shapes: &dyn ShapeDoor) -> Vec<Watched> {
    let Ok(section) = own.held_in(view.doc) else { return Vec::new() };
    let now = sources_now(view.doc, view.facts, &section);
    let part = |entry: PartEntry<'_>| watched_part(view, shapes, entry, now.get(&entry.id).copied());
    let mut watched: Vec<Watched> = section.parts().filter_map(part).collect();
    let held = crate::chain::SectionHeld { section: &section, own };
    watched.extend(crate::taken::watched(crate::chain::ChainRead::of_bench(view, held)));
    watched
}

/// What stands of one part, whose source stands as `now` in the CAD: its words when its source changed in the CAD or is
/// gone, and the recipe it was compared at, kept to the next rebuild so a recipe that moved while the shape
/// stayed - the quality of the meshes changed - is compared once, not at every revision until the part is brought in
/// again.
fn watched_part(
    view: &BenchView<'_>,
    shapes: &dyn ShapeDoor,
    entry: PartEntry<'_>,
    now: Option<ShapeSource>,
) -> Option<Watched> {
    let part = entry.part;
    let about = part_row(entry.id)?;
    let before = view.standing.iter().map(|owned| &owned.item).find(|watched| watched.about == about);
    let source = view.doc.component(part.source.component).and(now);
    // a sketch the rebuild has not placed yet tells nothing of its sheet
    if let Some(ShapeSource::Sheet(sheet)) = source
        && view.facts.sketch_plane(sheet.sketch()).is_none()
    {
        return before.cloned();
    }
    let recipe = source.and_then(|source| Some(Recipe { source, key: recipe_of(view, source)? }));
    if let (Some(ShapeSource::Sheet(_)), None) = (source, &recipe) {
        return Some(said(view, part, about, key!("cam-sheet-open-notice"), None));
    }
    let Some(Recipe { source, key: recipe }) = recipe else {
        return Some(said(view, part, about, key!("cam-part-source-gone-notice"), None));
    };
    if turned_in_cad(view, part) {
        return Some(said(view, part, about, key!("cam-part-changed-notice"), Some(recipe)));
    }
    if recipe == part.print.recipe {
        return None;
    }
    // compared at this recipe already: what stood then stands
    if let Some(before) = before.filter(|before| before.kept == Some(recipe)) {
        return Some(before.clone());
    }
    // the kernel busy: what stood of the part stands on, rather than its mark going and its words said again later
    let Some(copy) = shapes.copy_shapes(&[shape_of(source)]).ok().and_then(|copies| copies.into_iter().next()) else {
        return before.cloned();
    };
    let shape = Bits128::of(SideFile::new(copy.bytes).digest());
    match drift(part.print, Seen::Shape(Fingerprint { recipe, shape })) {
        Drift::Changed => Some(said(view, part, about, key!("cam-part-changed-notice"), Some(recipe))),
        Drift::Same | Drift::Rebuilt | Drift::AskShape | Drift::SourceGone => {
            Some(Watched { about, notice: None, kept: Some(recipe) })
        }
    }
}

/// WHETHER THE COMPONENT `part` WAS COPIED FROM STANDS TURNED IN THE CAD since its copy was laid
/// ([`ImportedPart::turned_in_cad`]): it keeps its shape and its recipe, yet is brought in again to lie as it stands
/// now. A sheet stands where the component of its sketch does, as a body does: its print is told in the frame of the
/// component, so a component turned leaves it the same.
fn turned_in_cad(view: &BenchView<'_>, part: &ImportedPart) -> bool {
    qymcad_ops::seen_world(view.doc, view.facts, AnyId::Component(part.source.component))
        .is_ok_and(|placed| part.turned_in_cad(placed.rotation))
}

/// What stands for a part and the recipe that left it.
struct Recipe {
    source: ShapeSource,
    key: Bits128,
}

/// The recipe of `source` as the CAD stands: of a body the one that left it, of a sheet its print; `None` for a body
/// not built and a sketch that cuts no sheet any more.
fn recipe_of(view: &BenchView<'_>, source: ShapeSource) -> Option<Bits128> {
    match source {
        ShapeSource::Body(body) => view.facts.body_recipe(body),
        ShapeSource::Sheet(sheet) => {
            let read = SketchRead { doc: view.doc, facts: view.facts, evaluation: view.evaluation };
            crate::sheet::print_now(read, sheet).ok()
        }
    }
}

/// The words `key` of `part` standing, with the recipe it was compared at.
fn said(view: &BenchView<'_>, part: &ImportedPart, about: RowCode, key: Key, kept: Option<Bits128>) -> Watched {
    let phrase = Phrase::new(key).with("name", name_of(view, part));
    Watched { about, notice: Some(Notice { tone: Tone::Warning, phrase }), kept }
}

/// The record of the CAD a part is named after: its component, or the sketch that cuts its sheet.
fn named_after(part: &ImportedPart) -> AnyId {
    part.source.shape.sheet().map_or(AnyId::Component(part.source.component), |sheet| AnyId::Sketch(sheet.sketch()))
}

/// The name a row of a part shows: the one of its part or its sketch as the CAD names it now, the name kept when it
/// came in once that is gone.
fn name_of(view: &BenchView<'_>, part: &ImportedPart) -> Arg {
    let record = named_after(part);
    let held = match part.source.shape {
        ShapeSource::Body(_) => view.doc.component(part.source.component).is_some(),
        ShapeSource::Sheet(sheet) => view.doc.sketch(sheet.sketch()).is_some(),
    };
    let name: DisplayName = if held { display_name(&view.doc, record) } else { shown_name(&part.name) };
    Arg::from(name)
}

/// The words of the row of a part: its name, and of a sheet how thick it is.
fn row_words(view: &BenchView<'_>, part: &ImportedPart) -> Phrase {
    match part.source.shape {
        ShapeSource::Body(_) => Phrase::new(key!("cam-plan-part-row")).with("name", name_of(view, part)),
        ShapeSource::Sheet(sheet) => Phrase::new(key!("cam-plan-sheet-row"))
            .with("name", name_of(view, part))
            .with("thickness", Arg::length(sheet.thickness().mm)),
    }
}

/// The row of one part: its tick, its mark and the copy a click selects.
fn row_of(view: &BenchView<'_>, rows: &PlanRows<'_>, entry: PartEntry<'_>) -> Option<ListItem> {
    let id = part_row(entry.id)?;
    Some(ListItem {
        id: id.clone(),
        text: row_words(view, entry.part),
        icon: None,
        about: Some(named_after(entry.part)),
        delete: ItemDelete::Kept,
        lit: ItemLit::Plain,
        extras: ItemExtras {
            mark: rows.read.standing(&id),
            selects: Some(copy_item(rows.own, entry.id)),
            tick: rows.hidden.part_tick(entry.id),
            ..ItemExtras::default()
        },
    })
}

/// What the rows of the setups and of their operations are read off.
struct PlanRows<'a> {
    own: &'a OwnSection,
    section: &'a CamSection,
    /// The rows of the plan by their setup, each operation with its name.
    rows: BTreeMap<SetupId, Vec<RowNamed<'a>>>,
    read: RowsRead<'a>,
    /// The parts, setups and operations the view leaves out: their rows unticked.
    hidden: Hidden<'a>,
}

/// A folder of the plan, as the tree of the CAD gathers its bodies and its sketches under one heading each.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum PlanFolder {
    /// The parts brought in.
    Parts,
    /// The setups.
    Setups,
}

impl PlanFolder {
    /// The code of its row.
    fn code(self) -> &'static str {
        match self {
            PlanFolder::Parts => "parts",
            PlanFolder::Setups => "setups",
        }
    }

    /// THE FOLDER THE ROW `picked` OF THE PLAN IS; `None` for another row or list.
    pub(crate) fn picked(picked: &ListPicked) -> Option<PlanFolder> {
        if picked.row.as_str() != PLAN {
            return None;
        }
        [PlanFolder::Parts, PlanFolder::Setups].into_iter().find(|folder| picked.item.as_str() == folder.code())
    }

    /// The row of the folder, open, with the count of what it holds and its tick over theirs, and the rows under it;
    /// nothing for a folder with nothing in it.
    fn rows_under(self, hidden: Hidden<'_>, rows: Vec<ListItem>) -> Vec<ListItem> {
        if rows.is_empty() {
            return Vec::new();
        }
        let Ok(id) = RowCode::new(self.code()) else { return rows };
        let words = match self {
            PlanFolder::Parts => key!("cam-plan-parts-folder"),
            PlanFolder::Setups => key!("cam-plan-setups-folder"),
        };
        let icon = match self {
            PlanFolder::Parts => IconId::MachiningBringIn,
            PlanFolder::Setups => IconId::MachiningSetup,
        };
        let count = hidden.folder_count(self);
        let head = ListItem {
            id,
            text: Phrase::new(words).with("n", Arg::count(count.of)),
            icon: Some(IconRef::Builtin(icon)),
            about: None,
            delete: ItemDelete::Kept,
            lit: ItemLit::Plain,
            extras: ItemExtras { place: ItemPlace::over(0), tick: count.tick(), ..ItemExtras::default() },
        };
        std::iter::once(head).chain(rows).collect()
    }
}

/// An item of the tree moved to the depth `depth`, none under it.
fn at_depth(mut row: ListItem, depth: u8) -> ListItem {
    row.extras.place = ItemPlace::at(depth);
    row
}

/// THE ROWS OF THE PLAN, as the tree of the CAD stands: the machine worked with at its head, then the folder of the
/// parts brought in, each over its sketches, then the folder of the setups, each over its clamps, operations and manual
/// steps; every part, setup and operation with its tick ([`Hidden`]); or a word of what to do while there is no part.
pub(crate) fn rows(view: &BenchView<'_>, bench: &WorkbenchId, own: &OwnSection) -> Vec<UiRow> {
    let section = match own.held_in(view.doc) {
        Ok(section) => section,
        Err(refusal) => return vec![UiRow::Note(Notice::of(&refusal).phrase)],
    };
    let read = RowsRead::of(view, &RowsOf { bench, own }, &section);
    let hidden = Hidden::of(view.eyes, own, &section);
    let plan = PlanRows { own, section: &section, rows: rows_named(&section), read, hidden };
    let mut drawn_on: BTreeMap<PartCopyId, Vec<ListItem>> = BTreeMap::new();
    for drawn in crate::sketch_rows::sketches(view, &section) {
        if let Some(part) = crate::sketch_rows::stands_on(&section, drawn) {
            drawn_on.entry(part).or_default().extend(crate::sketch_rows::row(view, drawn));
        }
    }
    let mut items: Vec<ListItem> = crate::machine_tool::row(view, &section, own).into_iter().collect();
    // with no machine ever chosen, the machine is the first step, whatever stands in the plan
    let machine = if items.is_empty() { crate::lead::machine() } else { Vec::new() };
    let mut parts: Vec<ListItem> = Vec::new();
    for entry in section.parts() {
        let under = drawn_on.remove(&entry.id).unwrap_or_default();
        let mut row = row_of(view, &plan, entry);
        if let Some(row) = row.as_mut() {
            row.extras.place = if under.is_empty() {
                ItemPlace::at(1)
            } else {
                ItemPlace { depth: 1, under: ItemUnder::Items(Fold::Folded) }
            };
        }
        parts.extend(row.into_iter().chain(under));
    }
    let lead: Vec<UiRow> = machine.into_iter().chain(crate::lead::rows(&section)).collect();
    if parts.is_empty() && items.is_empty() {
        return lead;
    }
    let mut setups: Vec<ListItem> = Vec::new();
    for (place, entry) in section.setups().enumerate() {
        setups.extend(plan.setup(view, place, entry));
    }
    items.extend(PlanFolder::Parts.rows_under(plan.hidden, parts));
    items.extend(PlanFolder::Setups.rows_under(plan.hidden, setups));
    let Ok(id) = RowCode::new(PLAN) else { return Vec::new() };
    let list = UiRow::List(ListRow {
        id,
        items,
        picks: vec![WantKind::Body],
        carry: ListCarry::BetweenAndInto,
        search: None,
        heads: None,
    });
    let mut rows = vec![list];
    rows.extend(lead);
    rows
}

impl PlanRows<'_> {
    /// The row of the setup `entry`, the `place`-th from 0, and those under it: its operations and manual steps in the
    /// order of the plan.
    fn setup(&self, view: &BenchView<'_>, place: usize, entry: SetupEntry<'_>) -> Vec<ListItem> {
        let at = KitAt { setup: entry.id, from: KitFrom::of_view(view, self.own) };
        // told once for the setup, for every row of it
        let machine = flying_of(machine_of(self.section, at).as_deref()).ok();
        let mut under: Vec<ListItem> = self
            .section
            .fixtures_of(entry.id)
            .enumerate()
            .filter_map(|(number, fixture)| fixture_row(fixture.id, fixture.fixture.shape, number + 1))
            .collect();
        let mut seen: Vec<SeenNamed> = Vec::new();
        for RowNamed { row, name } in self.rows.get(&entry.id).into_iter().flatten() {
            let named = Named { id: row.id, sort: RowSort::of(row.row) };
            match row.row {
                PlanRow::Operation(op) => {
                    let Some(name) = name.clone() else { continue };
                    let says = self.read.operation(OperationEntry { id: row.id, op }, row.used, machine.as_ref());
                    let says = SeenNamed { name, seen: says };
                    under.extend(self.operation(named, op, &says));
                    seen.push(says);
                }
                PlanRow::Manual(step) => under.extend(manual_row(named, step.words.as_str(), row.used)),
            }
        }
        let stands = if under.is_empty() { ItemPlace::at(1) } else { ItemPlace::over(1) };
        let mut row = record_row(Named { id: entry.id, sort: SetupSort::Setup }, setup_name(place, entry.setup));
        if let Some(row) = &mut row {
            row.extras.place = stands;
            row.extras.tick = self.hidden.setup_tick(entry.id);
            row.extras.state = worst_of(&seen);
            row.extras.button = Some(self.active_button(entry.id));
            row.extras.cells = vec![
                ItemCell {
                    words: offset_said(self.section, at),
                    hint: Some(Phrase::new(key!("cam-cell-offset-hint"))),
                    order: None,
                },
                time_cell(time_of(&seen)),
            ];
        }
        row.into_iter().chain(under).collect()
    }

    /// The row of the operation `op`, saying `says`: its name, with the count of its copies where it is cut at more
    /// than one, the number and the diameter of its tool, its time, its state.
    fn operation(&self, named: Named<OperationId>, op: &CamOperation, says: &SeenNamed) -> Option<ListItem> {
        let words = match op.copies.count() {
            0 | 1 => says.name.clone(),
            count => Phrase::new(key!("cam-plan-row-copies"))
                .with("name", Arg::Phrase(Box::new(says.name.clone())))
                .with("count", Arg::count(count)),
        };
        let mut row = record_row(named, words)?;
        row.extras.place = ItemPlace::at(2);
        row.extras.tick = self.hidden.operation_tick(named, op.setup);
        row.extras.state = Some(says.seen.state.clone());
        let tool = self.section.tool(op.tool).map_or_else(no_cell, tool_cell);
        row.extras.cells = vec![tool, time_cell(says.seen.seconds.map(SetupTime::Whole))];
        Some(row)
    }

    /// The button of the row of the setup `id`: lit for the one new operations go into, another made so by a press.
    fn active_button(&self, id: SetupId) -> ItemButton {
        if self.section.active_setup().is_some_and(|entry| entry.id == id) {
            let hint = Phrase::new(key!("cam-setup-is-active-hint"));
            return ItemButton { glyph: ItemGlyph::Chosen, hint, menu: Vec::new() };
        }
        ItemButton { glyph: ItemGlyph::Unchosen, hint: Phrase::new(key!("cam-setup-activate-hint")), menu: Vec::new() }
    }
}

/// The row of a manual step of the words `words`: nothing of it is computed, so it has a state only left out.
fn manual_row(named: Named<OperationId>, words: &str, used: RowUse) -> Option<ListItem> {
    let words = Phrase::new(key!("cam-plan-manual-row")).with("words", Arg::Text(words.to_owned()));
    let mut row = record_row(named, words)?;
    row.extras.place = ItemPlace::at(2);
    row.extras.state = (used == RowUse::Suppressed)
        .then(|| ItemState { state: WorkState::Suppressed, said: Phrase::new(key!("cam-state-suppressed")) });
    Some(row)
}

/// The row of the clamp `id` of the shape `shape`, the `number`-th of its setup from 1: its kind and its number.
fn fixture_row(id: FixtureId, shape: FixtureShape, number: usize) -> Option<ListItem> {
    let kind = Phrase::new(FixtureKind::of(shape).word());
    let words = Phrase::new(key!("cam-plan-fixture-row"))
        .with("kind", Arg::Phrase(Box::new(kind)))
        .with("number", Arg::count(number));
    Some(at_depth(record_row(Named { id, sort: FixtureSort::Fixture }, words)?, 2))
}

/// A cell that says nothing, holding its column.
fn no_cell() -> ItemCell {
    ItemCell { words: Phrase::new(key!("cam-cell-none")), hint: None, order: None }
}

/// The cell of the tool `tool`: its number and its diameter, its name under the pointer.
fn tool_cell(tool: &CamTool) -> ItemCell {
    ItemCell { words: tool_words(tool.number, tool.diameter()), hint: Some(tool_name(tool)), order: None }
}

/// THE WORDS OF A TOOL IN A CELL: its number and its diameter ("T1 6 mm across"), in the plan and on a setup sheet.
pub(crate) fn tool_words(number: u32, diameter: qymcad_math::Length) -> Phrase {
    let width = Arg::Length(LengthArg { mm: diameter.mm, unit: UnitWritten::Left });
    Phrase::new(key!("cam-cell-tool")).with("number", Arg::count(number)).with("width", width)
}

/// The cell of the time `time`.
fn time_cell(time: Option<SetupTime>) -> ItemCell {
    let words = match time {
        None => return no_cell(),
        Some(SetupTime::Whole(seconds)) => Phrase::new(key!("cam-cell-time")).with("time", clock(seconds)),
        Some(SetupTime::From(seconds)) => Phrase::new(key!("cam-cell-time-from")).with("time", clock(seconds)),
    };
    ItemCell { words, hint: Some(Phrase::new(key!("cam-cell-time-hint"))), order: None }
}

/// What a double click on a row asks: of a setup, of an operation, of a clamp or of the machine its tool; of a part
/// "Lay part", which takes the copy the first of the two clicks selected and shows in its fields where it stands.
pub(crate) fn record_opened(picked: &ListPicked) -> Option<BenchAsk> {
    let record =
        opened::<SetupId>(picked).or_else(|| opened::<OperationId>(picked)).or_else(|| opened::<FixtureId>(picked));
    let part = || part_picked(picked).and_then(|_part| crate::command::taken(crate::lay_tool::TOOL));
    record.or_else(|| crate::machine_tool::row_opened(picked)).or_else(part)
}

/// WHAT THE BUTTON OF THE ROW OF A SETUP ASKS: it made the active one, as one step; `None` for the active one and for
/// any other row.
pub(crate) fn setup_activated(section: &CamSection, bench: &WorkbenchId, picked: &ListPicked) -> Option<BenchAsk> {
    let setup = record_picked::<SetupId>(picked)?.id;
    let active = section.active_setup()?.id;
    if active == setup { None } else { record_request::<SetupId>(bench, picked, CamStep::ActivateSetup) }
}

/// THE REQUEST ON A PART the operation `step` of the section makes: it brought in again or taken out, named by the
/// source it was copied from - one part to each; `None` for a part the section does not hold.
pub(crate) fn part_request(
    section: &CamSection,
    bench: &WorkbenchId,
    step: CamStep,
    part: PartCopyId,
) -> Option<BenchAsk> {
    part_asked(section, bench, step, part).map(BenchAsk::Section)
}

/// The request [`part_request`] makes, as a tool sends it on Enter.
pub(crate) fn part_asked(
    section: &CamSection,
    bench: &WorkbenchId,
    step: CamStep,
    part: PartCopyId,
) -> Option<SectionRequest> {
    let value = source_put(section.part(part)?.source.shape.of());
    let put = SlotPut { slot: SlotKey::new(PART_SLOT).ok()?, value };
    request_on(bench, step, vec![put])
}
