//! A record of the Machining's section - a setup, an operation, a tool of the table - named as an item: by a tag of its
//! own and its id. The one job owned here: name a record as an item, read it back from an item, a request, the tool
//! reopened on it or a row of a panel, the request a button of its row makes, and the row of the plan a setup and an
//! operation stand in, with the manual steps between them.

use qymcad_cam::{CamSection, CamToolId, OperationEntry, OperationId, OperationKind, PlanRow, RowPlace, SetupId};
use qymcad_doc::{ItemRef, LaidKind, LaidRef, Refusal};
use qymcad_phrase::{Arg, Key, Phrase, Said, Tone, key};
use qymcad_select::Picked;
use qymcad_tool::{
    BenchAsk, Editing, IconId, IconRef, ItemButton, ItemDelete, ItemExtras, ItemGlyph, ItemLit, ListItem, ListPicked,
    OpCode, ReopenTarget, RowCode, SectionRequest, SlotKey, SlotPut, SlotValue, ToolRequest, WorkbenchId,
};

use crate::section::{CamStep, told};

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

/// A record of the section standing in the plan by its kind and its place: a setup, an operation.
pub(crate) trait PlanRecord: SectionRecord {
    /// The icon of the row of a record of `sort`.
    fn icon(sort: Self::Sort) -> IconId;
    /// The button the row of a record of `sort` bears beside its cross, if any.
    fn button(sort: Self::Sort) -> Option<ItemButton>;
    /// How the rows of the list are carried: the operations into a new order, the setups not.
    const CARRY: qymcad_tool::ListCarry;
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
    /// A drilling of holes.
    Drill,
    /// An engraving along curves of a sketch.
    Engrave,
}

impl OperationSort {
    /// The sort of an operation of `kind`.
    pub(crate) fn of(kind: &OperationKind) -> OperationSort {
        match kind {
            OperationKind::Contour(_) => OperationSort::Contour,
            OperationKind::Pocket(_) => OperationSort::Pocket,
            OperationKind::Drill(_) => OperationSort::Drill,
            OperationKind::Engrave(_) => OperationSort::Engrave,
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
    const ROWS: &'static str = "setups";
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
    const CARRY: qymcad_tool::ListCarry = qymcad_tool::ListCarry::Fixed;
    fn icon(sort: SetupSort) -> IconId {
        match sort {
            SetupSort::Setup => crate::setup_tool::HEAD.icon,
        }
    }
    /// The programs of every operation of the setup written into a folder.
    fn button(_sort: SetupSort) -> Option<ItemButton> {
        Some(ItemButton { glyph: ItemGlyph::Write, hint: Phrase::new(key!("cam-write-setup-hint")), menu: Vec::new() })
    }
}

impl SectionRecord for OperationId {
    type Sort = RowSort;
    const SORTS: &'static [RowSort] = &[
        RowSort::Operation(OperationSort::Contour),
        RowSort::Operation(OperationSort::Pocket),
        RowSort::Operation(OperationSort::Drill),
        RowSort::Operation(OperationSort::Engrave),
        RowSort::Manual,
    ];
    const SLOT: &'static str = "operation";
    const ROWS: &'static str = "operations";
    const REMOVE: CamStep = CamStep::RemoveOperation;
    fn tag(sort: RowSort) -> &'static str {
        match sort {
            RowSort::Operation(OperationSort::Contour) => "machining-contour",
            RowSort::Operation(OperationSort::Pocket) => "machining-pocket",
            RowSort::Operation(OperationSort::Drill) => "machining-drill",
            RowSort::Operation(OperationSort::Engrave) => "machining-engrave",
            RowSort::Manual => "machining-manual",
        }
    }
    fn row(sort: RowSort) -> &'static str {
        match sort {
            RowSort::Operation(OperationSort::Contour) => "contour-",
            RowSort::Operation(OperationSort::Pocket) => "pocket-",
            RowSort::Operation(OperationSort::Drill) => "drill-",
            RowSort::Operation(OperationSort::Engrave) => "engrave-",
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
    const CARRY: qymcad_tool::ListCarry = qymcad_tool::ListCarry::Between;
    fn icon(sort: RowSort) -> IconId {
        match sort {
            RowSort::Operation(OperationSort::Contour) => crate::cut_tool::CONTOUR_HEAD.icon,
            RowSort::Operation(OperationSort::Pocket) => crate::cut_tool::POCKET_HEAD.icon,
            RowSort::Operation(OperationSort::Drill) => crate::drill_tool::HEAD.icon,
            RowSort::Operation(OperationSort::Engrave) => crate::engrave_tool::HEAD.icon,
            RowSort::Manual => crate::manual_tool::HEAD.icon,
        }
    }
    /// The program of an operation written into a file; a manual step has none of its own.
    fn button(sort: RowSort) -> Option<ItemButton> {
        match sort {
            RowSort::Operation(_) => Some(ItemButton {
                glyph: ItemGlyph::Write,
                hint: Phrase::new(key!("cam-write-gcode-hint")),
                menu: Vec::new(),
            }),
            RowSort::Manual => None,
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

/// Why a request names no record: the kind of the record it does not name.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum RecordSaid {
    /// No setup is named to change or remove.
    Setup,
    /// No row of the plan is named to change or remove.
    Operation,
    /// No tool of the table is named to update or remove.
    Tool,
    /// No place a carried row takes is chosen.
    Place,
}

impl Said for RecordSaid {
    fn phrase(&self) -> Phrase {
        match self {
            RecordSaid::Setup => Phrase::new(key!("cam-no-setup-picked")),
            RecordSaid::Operation => Phrase::new(key!("cam-no-operation-picked")),
            RecordSaid::Tool => Phrase::new(key!("cam-no-tool-picked")),
            RecordSaid::Place => Phrase::new(key!("cam-move-no-place")),
        }
    }

    fn tone(&self) -> Tone {
        match self {
            RecordSaid::Setup | RecordSaid::Operation | RecordSaid::Tool | RecordSaid::Place => Tone::Refusal,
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
pub(crate) fn operation_named<'s>(
    request: &SectionRequest,
    held: &'s CamSection,
) -> Option<&'s qymcad_cam::CamOperation> {
    held.operation(named::<OperationId>(request).ok()?)
}

/// THE RECORD OF `R` `request` NAMES in the slot `slot`: its own slot, or another a request names a second record in
/// (the operation another is carried onto).
///
/// # Errors
///
/// None is named.
pub(crate) fn named_in<R: SectionRecord>(request: &SectionRequest, slot: &str) -> Result<R, Refusal> {
    let named = |value: &SlotValue| {
        let SlotValue::Item(Picked { item: ItemRef::Laid(laid), .. }) = value else { return None };
        record_of::<R>(*laid).map(|named| named.id)
    };
    picks_in(request, slot).iter().find_map(named).ok_or_else(|| told(&R::unnamed()))
}

/// The row of the record `named` saying `text`: opened by a double click, taken out by its cross.
pub(crate) fn record_row<R: PlanRecord>(named: Named<R>, text: Phrase) -> Option<ListItem> {
    Some(ListItem {
        id: RowCode::numbered(R::row(named.sort), named.id.raw())?,
        text,
        icon: Some(IconRef::Builtin(R::icon(named.sort))),
        about: None,
        delete: ItemDelete::Offered,
        lit: ItemLit::Plain,
        extras: ItemExtras { button: R::button(named.sort), ..ItemExtras::default() },
    })
}

/// THE NAME OF THE SETUP standing `place`-th of the setups from 0 ("Setup 1"): what its row shows and a list of setups
/// offers.
pub(crate) fn setup_name(place: usize) -> Phrase {
    placed(key!("cam-plan-setup-row"), place)
}

/// The name of the setup `id` of `section`, as its row of the plan shows it ([`setup_name`]).
pub(crate) fn name_of_setup(section: &CamSection, id: SetupId) -> Option<Phrase> {
    section.setups().position(|entry| entry.id == id).map(setup_name)
}

/// THE NAME OF AN OPERATION of `sort` standing `place`-th of the operations of the plan from 0, the manual steps not
/// counted ("Contour 1"): what its row shows and what a file of it is named by.
pub(crate) fn operation_name(place: usize, sort: OperationSort) -> Phrase {
    let word = match sort {
        OperationSort::Contour => key!("cam-plan-contour-row"),
        OperationSort::Pocket => key!("cam-plan-pocket-row"),
        OperationSort::Drill => key!("cam-plan-drill-row"),
        OperationSort::Engrave => key!("cam-plan-engrave-row"),
    };
    placed(word, place)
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
        .map(|(place, entry)| OperationNamed { entry, name: operation_name(place, OperationSort::of(&entry.op.kind)) })
}

/// The words `word` with the place `place` from 0 as their number from 1.
fn placed(word: Key, place: usize) -> Phrase {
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

/// THE PLACE `request` CARRIES AN OPERATION TO: the choice of its group, read back by its code.
///
/// # Errors
///
/// No place chosen, or one of no code.
pub(crate) fn place_asked(request: &SectionRequest) -> Result<RowPlace, Refusal> {
    let chosen = request.choices.iter().find(|chosen| chosen.group.as_str() == PLACE);
    let place = chosen.and_then(|chosen| {
        [RowPlace::Before, RowPlace::After].into_iter().find(|place| place_code(*place) == chosen.choice.as_str())
    });
    place.ok_or_else(|| told(&RecordSaid::Place))
}

/// WHAT A CARRY IN THE LIST OF THE OPERATIONS ASKS: the operation carried put before or after the one it is let go on,
/// as one step; `None` for a carry of another list, or into a row.
pub(crate) fn carried(bench: &WorkbenchId, carry: &qymcad_tool::ListCarried) -> Option<BenchAsk> {
    let picked = |item: &RowCode| ListPicked { row: carry.row.clone(), item: item.clone() };
    let moved = record_picked::<OperationId>(&picked(&carry.item))?;
    let onto = record_picked::<OperationId>(&picked(&carry.onto))?;
    // a list of operations is carried between its rows (`ListCarry::Between`): its carries are before or after a row,
    // never into one
    let place = match carry.zone {
        qymcad_ops::DropZone::Before => place_code(RowPlace::Before),
        qymcad_ops::DropZone::After => place_code(RowPlace::After),
        qymcad_ops::DropZone::Onto => return None,
    };
    let onto_put = SlotPut { slot: SlotKey::new(ONTO).ok()?, ..put_of(onto)? };
    let choice = qymcad_tool::ModeIs {
        group: qymcad_tool::ModeKey::new(PLACE).ok()?,
        choice: qymcad_tool::ChoiceKey::new(place).ok()?,
    };
    Some(BenchAsk::Section(SectionRequest {
        choices: vec![choice],
        picks: vec![put_of(moved)?, onto_put],
        ..SectionRequest::of(bench, &OpCode::new(CamStep::MoveOperation.code()).ok()?)
    }))
}

/// What the cross of the row of a record asks: the record removed, as one step.
pub(crate) fn removed<R: SectionRecord>(bench: &WorkbenchId, picked: &ListPicked) -> Option<BenchAsk> {
    record_request::<R>(bench, picked, R::REMOVE)
}

/// THE REQUEST A BUTTON OF THE ROW OF A RECORD MAKES: the operation `step` of the section on the record the row names,
/// as one step; `None` for a row of none.
pub(crate) fn record_request<R: SectionRecord>(
    bench: &WorkbenchId,
    picked: &ListPicked,
    step: CamStep,
) -> Option<BenchAsk> {
    let named = record_picked::<R>(picked)?;
    Some(BenchAsk::Section(SectionRequest {
        picks: vec![put_of(named)?],
        ..SectionRequest::of(bench, &OpCode::new(step.code()).ok()?)
    }))
}
