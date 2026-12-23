//! A record of the Machining's section - a setup, an operation, a tool of the table - named as an item: by a tag of its
//! own and its id. The one job owned here: name a record as an item, read it back from an item, a request, the tool
//! reopened on it or a row of a panel, the request a button of its row makes, and the row of the plan a setup and an
//! operation stand in, with the manual steps between them.

use std::collections::BTreeMap;

use qymcad_cam::{
    CamOperation, CamSection, CamToolId, FixtureId, OperationEntry, OperationId, OperationKind, PlanRow, ProgramId,
    RowEntry, RowPlace, RowUse, Setup, SetupId,
};
use qymcad_doc::{ItemRef, LaidKind, LaidRef, Name, Refusal, shown_name};
use qymcad_phrase::{Arg, Key, Phrase, Said, Tone, key};
use qymcad_select::Picked;
use qymcad_tool::kit::named_choice;
use qymcad_tool::{
    BenchAsk, Editing, IconId, IconRef, ItemDelete, ItemExtras, ItemLit, ListItem, ListPicked, OpCode, ReopenTarget,
    RowCode, SectionRequest, SlotKey, SlotPut, SlotValue, ToolRequest, WorkbenchId,
};

use crate::cam_step::CamStep;
use crate::section::told;
use crate::surface_sorts::SurfaceSort;

/// A record of the section named as an item.
pub(crate) trait SectionRecord: Copy + PartialEq {
    /// The sorts of the record: each named under a tag of its own, so each is reopened by its own tool.
    type Sort: Copy + PartialEq + 'static;
    /// Every sort of the record.
    const SORTS: &'static [Self::Sort];
    /// The slot a request names the record in.
    const SLOT: &'static str;
    /// The code of the list of its panel the records stand in.
    const ROWS: &'static str;
    /// The operation of the section that removes the record.
    const REMOVE: CamStep;
    /// The tag a record of `sort` is named under as an item: no copy of the section, so a tag of its own.
    fn tag(sort: Self::Sort) -> &'static str;
    /// The beginning of the code of the row of a record of `sort`: the number of its id follows.
    fn row(sort: Self::Sort) -> &'static str;
    /// Its id as a number.
    fn raw(self) -> u64;
    /// The record of the number `raw`.
    fn of_raw(raw: u64) -> Self;
    /// Why a request names none.
    fn unnamed() -> RecordSaid;
}

/// The code of the list of the plan: the parts, the setups and the rows of each stand in it as one tree.
pub(crate) const PLAN: &str = "plan";

/// A record of the section standing in the plan by its kind and its place: a setup, an operation.
pub(crate) trait PlanRecord: SectionRecord {
    /// The icon of the row of a record of `sort`.
    fn icon(sort: Self::Sort) -> IconId;
}

/// A record and its sort: what names it as an item and as a row.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Named<R: SectionRecord> {
    /// The record.
    pub(crate) id: R,
    /// Its sort.
    pub(crate) sort: R::Sort,
}

/// The sorts of a setup: one.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum SetupSort {
    /// A setup.
    Setup,
}

/// The sorts of a clamp: one.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum FixtureSort {
    /// A clamp.
    Fixture,
}

/// The sorts of a program: one.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum ProgramSort {
    /// A program.
    Program,
}

/// The sorts of a tool of the table: one.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum ToolSort {
    /// A tool of the table.
    Tool,
}

/// The sorts of an operation, one to a kind of [`OperationKind`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum OperationSort {
    /// A 2D contour.
    Contour,
    /// A 2D pocket.
    Pocket,
    /// The top of the stock taken off.
    Face,
    /// Flat areas.
    Flats,
    /// A slot along curves.
    Slot,
    /// A drilling of holes.
    Drill,
    /// An engraving along curves of a sketch.
    Engrave,
    /// A V-carving of the regions of a sketch.
    VCarve,
    /// A chamfer along the edges of a part.
    Chamfer,
    /// A boring of round holes down a helix.
    Bore,
    /// A thread milled in holes.
    Thread,
    /// A cut over the surface of parts, by its own sort.
    Surface(SurfaceSort),
}

impl OperationSort {
    /// The sort of an operation of `kind`.
    pub(crate) fn of(kind: &OperationKind) -> OperationSort {
        match kind {
            OperationKind::Contour(_) => OperationSort::Contour,
            OperationKind::Pocket(_) => OperationSort::Pocket,
            OperationKind::Flats(_) => OperationSort::Flats,
            OperationKind::Face(_) => OperationSort::Face,
            OperationKind::Slot(_) => OperationSort::Slot,
            OperationKind::Drill(_) => OperationSort::Drill,
            OperationKind::Engrave(_) => OperationSort::Engrave,
            OperationKind::VCarve(_) => OperationSort::VCarve,
            OperationKind::Chamfer(_) => OperationSort::Chamfer,
            OperationKind::Bore(_) => OperationSort::Bore,
            OperationKind::Thread(_) => OperationSort::Thread,
            OperationKind::Surface(record) => OperationSort::Surface(SurfaceSort::of(&record.way)),
        }
    }
}

/// The sorts of a row of the plan among the operations: one to a kind of operation, and a manual step.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum RowSort {
    /// An operation of a kind.
    Operation(OperationSort),
    /// A step done by hand.
    Manual,
}

impl RowSort {
    /// The sort of `row`.
    pub(crate) fn of(row: &PlanRow) -> RowSort {
        match row {
            PlanRow::Operation(op) => RowSort::Operation(OperationSort::of(&op.kind)),
            PlanRow::Manual(_) => RowSort::Manual,
        }
    }
}

impl SectionRecord for SetupId {
    type Sort = SetupSort;
    const SORTS: &'static [SetupSort] = &[SetupSort::Setup];
    const SLOT: &'static str = "setup";
    const ROWS: &'static str = PLAN;
    const REMOVE: CamStep = CamStep::RemoveSetup;
    fn tag(sort: SetupSort) -> &'static str {
        match sort {
            SetupSort::Setup => "machining-setup",
        }
    }
    fn row(sort: SetupSort) -> &'static str {
        match sort {
            SetupSort::Setup => "setup-",
        }
    }
    fn raw(self) -> u64 {
        SetupId::raw(self)
    }
    fn of_raw(raw: u64) -> Self {
        SetupId::of_raw(raw)
    }
    fn unnamed() -> RecordSaid {
        RecordSaid::Setup
    }
}

impl PlanRecord for SetupId {
    fn icon(sort: SetupSort) -> IconId {
        match sort {
            SetupSort::Setup => crate::setup_tool::HEAD.icon,
        }
    }
}

impl SectionRecord for OperationId {
    type Sort = RowSort;
    const SORTS: &'static [RowSort] = &[
        RowSort::Operation(OperationSort::Contour),
        RowSort::Operation(OperationSort::Pocket),
        RowSort::Operation(OperationSort::Flats),
        RowSort::Operation(OperationSort::Face),
        RowSort::Operation(OperationSort::Slot),
        RowSort::Operation(OperationSort::Drill),
        RowSort::Operation(OperationSort::Engrave),
        RowSort::Operation(OperationSort::VCarve),
        RowSort::Operation(OperationSort::Chamfer),
        RowSort::Operation(OperationSort::Bore),
        RowSort::Operation(OperationSort::Thread),
        RowSort::Operation(OperationSort::Surface(SurfaceSort::Rough)),
        RowSort::Operation(OperationSort::Surface(SurfaceSort::Waterline)),
        RowSort::Operation(OperationSort::Surface(SurfaceSort::Parallel)),
        RowSort::Operation(OperationSort::Surface(SurfaceSort::Project)),
        RowSort::Operation(OperationSort::Surface(SurfaceSort::Pencil)),
        RowSort::Manual,
    ];
    const SLOT: &'static str = "operation";
    const ROWS: &'static str = PLAN;
    const REMOVE: CamStep = CamStep::RemoveOperation;
    fn tag(sort: RowSort) -> &'static str {
        match sort {
            RowSort::Operation(OperationSort::Contour) => "machining-contour",
            RowSort::Operation(OperationSort::Pocket) => "machining-pocket",
            RowSort::Operation(OperationSort::Flats) => "machining-flats",
            RowSort::Operation(OperationSort::Face) => "machining-face",
            RowSort::Operation(OperationSort::Slot) => "machining-slot",
            RowSort::Operation(OperationSort::Drill) => "machining-drill",
            RowSort::Operation(OperationSort::Engrave) => "machining-engrave",
            RowSort::Operation(OperationSort::VCarve) => "machining-v-carve",
            RowSort::Operation(OperationSort::Chamfer) => "machining-chamfer",
            RowSort::Operation(OperationSort::Bore) => "machining-bore",
            RowSort::Operation(OperationSort::Thread) => "machining-thread",
            RowSort::Operation(OperationSort::Surface(sort)) => sort.words().tag,
            RowSort::Manual => "machining-manual",
        }
    }
    fn row(sort: RowSort) -> &'static str {
        match sort {
            RowSort::Operation(OperationSort::Contour) => "contour-",
            RowSort::Operation(OperationSort::Pocket) => "pocket-",
            RowSort::Operation(OperationSort::Flats) => "flats-",
            RowSort::Operation(OperationSort::Face) => "face-",
            RowSort::Operation(OperationSort::Slot) => "slot-",
            RowSort::Operation(OperationSort::Drill) => "drill-",
            RowSort::Operation(OperationSort::Engrave) => "engrave-",
            RowSort::Operation(OperationSort::VCarve) => "v-carve-",
            RowSort::Operation(OperationSort::Chamfer) => "chamfer-",
            RowSort::Operation(OperationSort::Bore) => "bore-",
            RowSort::Operation(OperationSort::Thread) => "thread-",
            RowSort::Operation(OperationSort::Surface(sort)) => sort.words().row,
            RowSort::Manual => "manual-",
        }
    }
    fn raw(self) -> u64 {
        OperationId::raw(self)
    }
    fn of_raw(raw: u64) -> Self {
        OperationId::of_raw(raw)
    }
    fn unnamed() -> RecordSaid {
        RecordSaid::Operation
    }
}

impl PlanRecord for OperationId {
    fn icon(sort: RowSort) -> IconId {
        match sort {
            RowSort::Operation(OperationSort::Contour) => crate::cut_tool::CONTOUR_HEAD.icon,
            RowSort::Operation(OperationSort::Pocket) => crate::cut_tool::POCKET_HEAD.icon,
            RowSort::Operation(OperationSort::Flats) => crate::cut_tool::FLATS_HEAD.icon,
            RowSort::Operation(OperationSort::Face) => crate::cut_tool::FACE_HEAD.icon,
            RowSort::Operation(OperationSort::Slot) => crate::cut_tool::SLOT_HEAD.icon,
            RowSort::Operation(OperationSort::Drill) => crate::drill_tool::HEAD.icon,
            RowSort::Operation(OperationSort::Engrave) => crate::engrave_tool::HEAD.icon,
            RowSort::Operation(OperationSort::VCarve) => crate::engrave_tool::V_CARVE_HEAD.icon,
            RowSort::Operation(OperationSort::Chamfer) => crate::chamfer_tool::HEAD.icon,
            RowSort::Operation(OperationSort::Bore) => crate::helical_tool::BORE_HEAD.icon,
            RowSort::Operation(OperationSort::Thread) => crate::helical_tool::THREAD_HEAD.icon,
            RowSort::Operation(OperationSort::Surface(sort)) => sort.words().head.icon,
            RowSort::Manual => crate::manual_tool::HEAD.icon,
        }
    }
}

impl SectionRecord for CamToolId {
    type Sort = ToolSort;
    const SORTS: &'static [ToolSort] = &[ToolSort::Tool];
    const SLOT: &'static str = "table-tool";
    const ROWS: &'static str = "tools";
    const REMOVE: CamStep = CamStep::RemoveTool;
    fn tag(sort: ToolSort) -> &'static str {
        match sort {
            ToolSort::Tool => "machining-tool",
        }
    }
    fn row(sort: ToolSort) -> &'static str {
        match sort {
            ToolSort::Tool => "tool-",
        }
    }
    fn raw(self) -> u64 {
        CamToolId::raw(self)
    }
    fn of_raw(raw: u64) -> Self {
        CamToolId::of_raw(raw)
    }
    fn unnamed() -> RecordSaid {
        RecordSaid::Tool
    }
}

impl SectionRecord for FixtureId {
    type Sort = FixtureSort;
    const SORTS: &'static [FixtureSort] = &[FixtureSort::Fixture];
    const SLOT: &'static str = "fixture";
    const ROWS: &'static str = PLAN;
    const REMOVE: CamStep = CamStep::RemoveFixtures;
    fn tag(sort: FixtureSort) -> &'static str {
        match sort {
            FixtureSort::Fixture => "machining-fixture",
        }
    }
    fn row(sort: FixtureSort) -> &'static str {
        match sort {
            FixtureSort::Fixture => "fixture-",
        }
    }
    fn raw(self) -> u64 {
        FixtureId::raw(self)
    }
    fn of_raw(raw: u64) -> Self {
        FixtureId::of_raw(raw)
    }
    fn unnamed() -> RecordSaid {
        RecordSaid::Fixture
    }
}

impl SectionRecord for ProgramId {
    type Sort = ProgramSort;
    const SORTS: &'static [ProgramSort] = &[ProgramSort::Program];
    const SLOT: &'static str = "program";
    const ROWS: &'static str = crate::program_asks::TREE;
    const REMOVE: CamStep = CamStep::RemoveProgram;
    fn tag(sort: ProgramSort) -> &'static str {
        match sort {
            ProgramSort::Program => "machining-program",
        }
    }
    fn row(sort: ProgramSort) -> &'static str {
        match sort {
            ProgramSort::Program => "program-",
        }
    }
    fn raw(self) -> u64 {
        ProgramId::raw(self)
    }
    fn of_raw(raw: u64) -> Self {
        ProgramId::of_raw(raw)
    }
    fn unnamed() -> RecordSaid {
        RecordSaid::Program
    }
}

impl PlanRecord for FixtureId {
    fn icon(sort: FixtureSort) -> IconId {
        match sort {
            FixtureSort::Fixture => crate::fixture_tool::HEAD.icon,
        }
    }
}

/// Why a request names no record: the kind of the record it does not name.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum RecordSaid {
    /// No setup is named to change or remove.
    Setup,
    /// No row of the plan is named to change or remove.
    Operation,
    /// No tool of the table is named to update or remove.
    Tool,
    /// No clamp is named to change or remove.
    Fixture,
    /// No program is named to change or remove.
    Program,
    /// No place a carried row takes is chosen.
    Place,
}

impl Said for RecordSaid {
    fn phrase(&self) -> Phrase {
        match self {
            RecordSaid::Setup => Phrase::new(key!("cam-no-setup-picked")),
            RecordSaid::Operation => Phrase::new(key!("cam-no-operation-picked")),
            RecordSaid::Tool => Phrase::new(key!("cam-no-tool-picked")),
            RecordSaid::Fixture => Phrase::new(key!("cam-no-fixture-picked")),
            RecordSaid::Program => Phrase::new(key!("cam-no-program-picked")),
            RecordSaid::Place => Phrase::new(key!("cam-move-no-place")),
        }
    }

    fn tone(&self) -> Tone {
        match self {
            RecordSaid::Setup
            | RecordSaid::Operation
            | RecordSaid::Tool
            | RecordSaid::Fixture
            | RecordSaid::Program
            | RecordSaid::Place => Tone::Refusal,
        }
    }
}

/// THE ITEM THE RECORD `named` IS NAMED BY: what a row of the plan reopens and removes, and what the tool reopened on
/// it holds.
pub(crate) fn item_of<R: SectionRecord>(named: Named<R>) -> LaidRef {
    LaidRef::new(R::tag(named.sort), named.id.raw())
}

/// The kind of the items the records of `R` of `sort` are named by: what their tool reopens.
pub(crate) fn kind_of<R: SectionRecord>(sort: R::Sort) -> LaidKind {
    LaidKind::of(R::tag(sort))
}

/// The record `item` names and its sort, when it names one of `R` ([`item_of`]).
pub(crate) fn record_of<R: SectionRecord>(item: LaidRef) -> Option<Named<R>> {
    let id = R::of_raw(item.raw());
    R::SORTS.iter().map(|sort| Named { id, sort: *sort }).find(|named| item == item_of(*named))
}

/// The record a tool reopened holds, when it was reopened on one of `R`.
pub(crate) fn reopened<R: SectionRecord>(editing: Editing) -> Option<Named<R>> {
    match editing {
        Editing::AddOn(item) => record_of(item),
        Editing::New
        | Editing::Node(_)
        | Editing::Joint(_)
        | Editing::Relation(_)
        | Editing::SketchItem(_)
        | Editing::CompPattern(_)
        | Editing::Connector(_)
        | Editing::Param(_)
        | Editing::Mate(_) => None,
    }
}

/// The put that names `named` in its slot of a request.
pub(crate) fn put_of<R: SectionRecord>(named: Named<R>) -> Option<SlotPut> {
    let value = SlotValue::Item(Picked::whole(ItemRef::Laid(item_of(named))));
    Some(SlotPut { slot: SlotKey::new(R::SLOT).ok()?, value })
}

/// THE RECORD OF `R` `request` NAMES in its slot.
///
/// # Errors
///
/// None is named.
pub(crate) fn named<R: SectionRecord>(request: &SectionRequest) -> Result<R, Refusal> {
    named_in::<R>(request, R::SLOT)
}

/// What `request` picked in the slot `slot`.
pub(crate) fn picks_in(request: &SectionRequest, slot: &str) -> Vec<SlotValue> {
    request.picks.iter().filter(|put| put.slot.as_str() == slot).map(|put| put.value).collect()
}

/// The operation `request` names to change, as `held` holds it; none for a request that makes one.
pub(crate) fn operation_named<'s>(request: &SectionRequest, held: &'s CamSection) -> Option<&'s CamOperation> {
    held.operation(named::<OperationId>(request).ok()?)
}

/// THE RECORD OF `R` `request` NAMES in the slot `slot`: its own slot, or another a request names a second record in
/// (the operation another is carried onto).
///
/// # Errors
///
/// None is named.
pub(crate) fn named_in<R: SectionRecord>(request: &SectionRequest, slot: &str) -> Result<R, Refusal> {
    every_named_in(request, slot).into_iter().next().ok_or_else(|| told(&R::unnamed()))
}

/// EVERY RECORD OF `R` `request` NAMES in the slot of the record, in the order picked.
pub(crate) fn every_named<R: SectionRecord>(request: &SectionRequest) -> Vec<R> {
    every_named_in(request, R::SLOT)
}

/// Every record of `R` `request` names in the slot `slot`.
fn every_named_in<R: SectionRecord>(request: &SectionRequest, slot: &str) -> Vec<R> {
    picks_in(request, slot).iter().filter_map(record_in::<R>).map(|named| named.id).collect()
}

/// THE RECORD OF `R` A VALUE OF A SLOT NAMES: a pick of its row or of what the Machining lays of it; `None` for any
/// other value.
pub(crate) fn record_in<R: SectionRecord>(value: &SlotValue) -> Option<Named<R>> {
    let SlotValue::Item(Picked { item: ItemRef::Laid(laid), .. }) = value else { return None };
    record_of::<R>(*laid)
}

/// The row of the record `named` saying `text`, selected by a click and opened by a double one: what is done with it
/// stands in the menu of its right button ([`crate::menu`]).
pub(crate) fn record_row<R: PlanRecord>(named: Named<R>, text: Phrase) -> Option<ListItem> {
    Some(ListItem {
        id: RowCode::numbered(R::row(named.sort), named.id.raw())?,
        text,
        icon: Some(IconRef::Builtin(R::icon(named.sort))),
        about: None,
        delete: ItemDelete::Kept,
        lit: ItemLit::Plain,
        extras: ItemExtras { selects: Some(item_of(named)), ..ItemExtras::default() },
    })
}

/// The words of the name `name` a person gave.
pub(crate) fn given(name: &Name) -> Phrase {
    Phrase::new(key!("cam-plan-part-row")).with("name", Arg::from(shown_name(name)))
}

/// THE NAME OF THE SETUP `setup` standing `place`-th of the setups from 0: the one given, else "Setup 1" - what its row
/// shows and a list of setups offers.
pub(crate) fn setup_name(place: usize, setup: &Setup) -> Phrase {
    setup.name.as_ref().map_or_else(|| placed(key!("cam-plan-setup-row"), place), given)
}

/// The name of the setup `id` of `section`, as its row of the plan shows it ([`setup_name`]).
pub(crate) fn name_of_setup(section: &CamSection, id: SetupId) -> Option<Phrase> {
    let mut setups = section.setups().enumerate();
    setups.find(|(_, entry)| entry.id == id).map(|(place, entry)| setup_name(place, entry.setup))
}

/// THE NAME OF THE OPERATION `op` standing `place`-th of the operations of the plan from 0, the manual steps not
/// counted: the one given, else "Contour 1" - what its row shows and what a file of it is named by.
pub(crate) fn operation_name(place: usize, op: &CamOperation) -> Phrase {
    op.name.as_ref().map_or_else(|| placed(kind_word(&op.kind), place), given)
}

/// The words an operation of `kind` with no name of its own is named by, with a place for its number ([`placed`]).
pub(crate) fn kind_word(kind: &OperationKind) -> Key {
    match kind {
        OperationKind::Contour(_) => key!("cam-plan-contour-row"),
        OperationKind::Pocket(_) => key!("cam-plan-pocket-row"),
        OperationKind::Flats(_) => key!("cam-plan-flats-row"),
        OperationKind::Face(_) => key!("cam-plan-face-row"),
        OperationKind::Slot(_) => key!("cam-plan-slot-row"),
        OperationKind::Drill(_) => key!("cam-plan-drill-row"),
        OperationKind::Engrave(_) => key!("cam-plan-engrave-row"),
        OperationKind::VCarve(_) => key!("cam-plan-v-carve-row"),
        OperationKind::Chamfer(_) => key!("cam-plan-chamfer-row"),
        OperationKind::Bore(_) => key!("cam-plan-bore-row"),
        OperationKind::Thread(_) => key!("cam-plan-thread-row"),
        OperationKind::Surface(record) => SurfaceSort::of(&record.way).words().plan,
    }
}

/// An operation of the plan with the name it goes by there.
pub(crate) struct OperationNamed<'a> {
    /// The operation.
    pub(crate) entry: OperationEntry<'a>,
    /// Its name.
    pub(crate) name: Phrase,
}

/// The operations of the setup `setup` in the order they are cut, each by the name of its row ([`operation_name`]).
pub(crate) fn operations_named(section: &CamSection, setup: SetupId) -> impl Iterator<Item = OperationNamed<'_>> {
    section
        .operations()
        .enumerate()
        .filter(move |(_, entry)| entry.op.setup == setup)
        .map(|(place, entry)| OperationNamed { entry, name: operation_name(place, entry.op) })
}

/// A row of the plan with the name it goes by there.
pub(crate) struct RowNamed<'a> {
    /// The row.
    pub(crate) row: RowEntry<'a>,
    /// The name of an operation; `None` for a manual step, which says its own words.
    pub(crate) name: Option<Phrase>,
}

/// THE ROWS OF EVERY SETUP in the order they are cut, each operation by the name of its row ([`operation_name`]), in
/// one walk of the plan: for whoever lays every setup at once.
pub(crate) fn rows_named(section: &CamSection) -> BTreeMap<SetupId, Vec<RowNamed<'_>>> {
    let mut setups: BTreeMap<SetupId, Vec<RowNamed<'_>>> = BTreeMap::new();
    let mut place = 0;
    for row in section.rows() {
        let name = row.row.operation().map(|op| operation_name(place, op));
        place += usize::from(name.is_some());
        setups.entry(row.row.setup()).or_default().push(RowNamed { row, name });
    }
    setups
}

/// The name of every operation as its row of the plan shows it, in one walk of the plan.
pub(crate) fn operation_names(section: &CamSection) -> BTreeMap<OperationId, Phrase> {
    let mut names = BTreeMap::new();
    for (place, entry) in section.operations().enumerate() {
        names.insert(entry.id, operation_name(place, entry.op));
    }
    names
}

/// The name the operation `operation` goes by in the plan.
pub(crate) fn name_of_operation(section: &CamSection, operation: OperationId) -> Option<Phrase> {
    let setup = section.operation(operation)?.setup;
    operations_named(section, setup).find(|named| named.entry.id == operation).map(|named| named.name)
}

/// THE OPERATIONS THAT CUT WITH THE TOOL `tool`, each by the name of its row, setup by setup.
pub(crate) fn used_by(section: &CamSection, tool: CamToolId) -> Vec<Arg> {
    let each = section.setups().flat_map(|setup| operations_named(section, setup.id));
    each.filter(|named| named.entry.op.tool == tool).map(|named| Arg::Phrase(Box::new(named.name))).collect()
}

/// Those of [`operations_named`] that are worked.
pub(crate) fn worked_named(section: &CamSection, setup: SetupId) -> impl Iterator<Item = OperationNamed<'_>> {
    let operations = section.rows().filter(|row| row.row.operation().is_some()).enumerate();
    let worked = operations.filter(move |(_, row)| row.used == RowUse::Worked && row.row.setup() == setup);
    worked.filter_map(|(place, row)| {
        let entry = row.operation()?;
        Some(OperationNamed { entry, name: operation_name(place, entry.op) })
    })
}

/// The words `word` with the place `place` from 0 as their number from 1.
pub(crate) fn placed(word: Key, place: usize) -> Phrase {
    Phrase::new(word).with("number", Arg::count(qymcad_value::count32(place + 1)))
}

/// The record of `R` a row of a list of a panel names, and its sort; `None` for a row of none.
pub(crate) fn record_picked<R: SectionRecord>(picked: &ListPicked) -> Option<Named<R>> {
    if picked.row.as_str() != R::ROWS {
        return None;
    }
    R::SORTS.iter().find_map(|sort| Some(Named { id: R::of_raw(picked.item.number(R::row(*sort))?), sort: *sort }))
}

/// What a double click on the row of a record asks: its tool reopened on it.
pub(crate) fn opened<R: SectionRecord>(picked: &ListPicked) -> Option<BenchAsk> {
    let named = record_picked::<R>(picked)?;
    Some(BenchAsk::Tool(ToolRequest::Reopen(ReopenTarget::AddOn(item_of(named)))))
}

/// The slot of the operation another is carried onto, in the request of a carry.
pub(crate) const ONTO: &str = "onto";
/// The mode group of the place a carried operation takes: before or after the one it is let go on.
pub(crate) const PLACE: &str = "place";

/// The code of the choice of the place `place`.
pub(crate) fn place_code(place: RowPlace) -> &'static str {
    match place {
        RowPlace::Before => "before",
        RowPlace::After => "after",
    }
}

/// WHAT IS CHOSEN IN THE GROUP `group` among `choices`, those of a request or of what a tool remembers; `None` where
/// they say nothing of it.
pub(crate) fn chosen_in<'a>(choices: &'a [qymcad_tool::ModeIs], group: &str) -> Option<&'a qymcad_tool::ModeIs> {
    choices.iter().find(|chosen| chosen.group.as_str() == group)
}

/// THE PLACE `request` CARRIES AN OPERATION TO: the choice of its group, read back by its code.
///
/// # Errors
///
/// No place chosen, or one of no code.
pub(crate) fn place_asked(request: &SectionRequest) -> Result<RowPlace, Refusal> {
    let chosen = chosen_in(&request.choices, PLACE);
    let chosen = chosen.map(|chosen| chosen.choice.as_str());
    let place = named_choice([RowPlace::Before, RowPlace::After], place_code, chosen);
    place.ok_or_else(|| told(&RecordSaid::Place))
}

/// WHAT A CARRY IN THE PLAN ASKS, as one step: a row let go on another is put before or after it, into its setup too;
/// one let go on a setup goes into it after its last row, let go under it before its first, let go over it after the
/// last row of the setup above. A setup let go on another is put before or after it ([`setup_carried`]). `None` for
/// what is no row of the plan, and for a part carried.
pub(crate) fn carried(bench: &WorkbenchId, section: &CamSection, carry: &qymcad_tool::ListCarried) -> Option<BenchAsk> {
    let picked = |item: &RowCode| ListPicked { row: carry.row.clone(), item: item.clone() };
    let dragged = picked(&carry.item);
    if let Some(setup) = record_picked::<SetupId>(&dragged) {
        return setup_carried(
            bench,
            section,
            SetupCarried { moved: setup, onto: &picked(&carry.onto), zone: carry.zone },
        );
    }
    let moved = record_picked::<OperationId>(&dragged)?;
    if let Some(onto) = record_picked::<OperationId>(&picked(&carry.onto)) {
        return carried_onto(bench, moved, Onto { row: onto, place: beside(carry.zone) });
    }
    let setup = record_picked::<SetupId>(&picked(&carry.onto))?.id;
    let rows = |of: SetupId| section.rows().filter(move |entry| entry.row.setup() == of && entry.id != moved.id);
    let row = |entry: RowEntry<'_>| Named { id: entry.id, sort: RowSort::of(entry.row) };
    let last_of = |of: SetupId| match rows(of).last() {
        Some(last) => carried_onto(bench, moved, Onto { row: row(last), place: RowPlace::After }),
        None => carried_into(bench, &[moved], of),
    };
    match carry.zone {
        qymcad_ops::DropZone::Onto => last_of(setup),
        qymcad_ops::DropZone::After => match rows(setup).next() {
            Some(first) => carried_onto(bench, moved, Onto { row: row(first), place: RowPlace::Before }),
            None => carried_into(bench, &[moved], setup),
        },
        qymcad_ops::DropZone::Before => {
            let above = section.setups().take_while(|entry| entry.id != setup).last();
            last_of(above.map_or(setup, |entry| entry.id))
        }
    }
}

/// A setup carried in the plan and where it is let go.
#[derive(Clone, Copy)]
struct SetupCarried<'a> {
    moved: Named<SetupId>,
    onto: &'a ListPicked,
    zone: qymcad_ops::DropZone,
}

/// WHAT A SETUP CARRIED ASKS: put before the setup it is let go on, or after it - let go on a row of a setup counts as
/// let go on that setup, its rows going with it.
fn setup_carried(bench: &WorkbenchId, section: &CamSection, carried: SetupCarried<'_>) -> Option<BenchAsk> {
    let SetupCarried { moved, onto, zone } = carried;
    let onto = match record_picked::<SetupId>(onto) {
        Some(setup) => setup.id,
        None => section.row(record_picked::<OperationId>(onto)?.id)?.setup(),
    };
    let onto = put_of(Named { id: onto, sort: SetupSort::Setup })?;
    placed_by(bench, CamStep::MoveSetup, Placed { moved: put_of(moved)?, onto, place: beside(zone) })
}

/// The side of a record of its own kind another is let go on: nothing stands under it, so let go on it is let go after
/// it.
fn beside(zone: qymcad_ops::DropZone) -> RowPlace {
    match zone {
        qymcad_ops::DropZone::Before => RowPlace::Before,
        qymcad_ops::DropZone::After | qymcad_ops::DropZone::Onto => RowPlace::After,
    }
}

/// A record carried to a place beside another of its kind.
struct Placed {
    moved: SlotPut,
    onto: SlotPut,
    place: RowPlace,
}

/// The request of the step `step` that puts a record beside another.
fn placed_by(bench: &WorkbenchId, step: CamStep, placed: Placed) -> Option<BenchAsk> {
    let Placed { moved, onto, place } = placed;
    let onto = SlotPut { slot: SlotKey::new(ONTO).ok()?, ..onto };
    let choice = crate::tool_parts::ChoiceOf::of(PLACE, place_code(place)).mode().ok()?;
    let request = request_on(bench, step, vec![moved, onto])?;
    Some(BenchAsk::Section(SectionRequest { choices: vec![choice], ..request }))
}

/// The row another is let go on, and the side of it.
#[derive(Clone, Copy)]
struct Onto {
    row: Named<OperationId>,
    place: RowPlace,
}

/// The row `moved` put beside another.
fn carried_onto(bench: &WorkbenchId, moved: Named<OperationId>, onto: Onto) -> Option<BenchAsk> {
    let placed = Placed { moved: put_of(moved)?, onto: put_of(onto.row)?, place: onto.place };
    placed_by(bench, CamStep::MoveOperation, placed)
}

/// WHAT PUTS THE ROWS `rows` INTO THE SETUP `setup`, after its last, asks, as one step.
pub(crate) fn carried_into(bench: &WorkbenchId, rows: &[Named<OperationId>], setup: SetupId) -> Option<BenchAsk> {
    let mut picks: Vec<SlotPut> = rows.iter().filter_map(|row| put_of(*row)).collect();
    picks.push(put_of(Named { id: setup, sort: SetupSort::Setup })?);
    request_on(bench, CamStep::CarryRows, picks).map(BenchAsk::Section)
}

/// The request of the operation `step` of the section on `picks`.
pub(crate) fn request_on(bench: &WorkbenchId, step: CamStep, picks: Vec<SlotPut>) -> Option<SectionRequest> {
    Some(SectionRequest { picks, ..SectionRequest::of(bench, &OpCode::new(step.code()).ok()?) })
}

/// THE REQUEST A BUTTON OF THE ROW OF A RECORD MAKES: the operation `step` of the section on the record the row names,
/// as one step; `None` for a row of none.
pub(crate) fn record_request<R: SectionRecord>(
    bench: &WorkbenchId,
    picked: &ListPicked,
    step: CamStep,
) -> Option<BenchAsk> {
    let named = record_picked::<R>(picked)?;
    request_on(bench, step, vec![put_of(named)?]).map(BenchAsk::Section)
}
