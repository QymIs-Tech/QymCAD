//! A record of the Machining's section - a setup, an operation - named as an item: by a tag of its own and its id. The
//! one job owned here: name a record as an item, read it back from an item, a request, the tool reopened on it or a row
//! of the plan, and the row of the plan it stands in - for setups and operations alike.

use qymcad_cam::{OperationId, SetupId};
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
    /// The tag the record is named under as an item: no copy of the section, so a tag of its own.
    const TAG: &'static str;
    /// The slot a request names the record in.
    const SLOT: &'static str;
    /// The code of the list of the plan the records stand in.
    const ROWS: &'static str;
    /// The beginning of the code of the row of a record: the number of its id follows.
    const ROW: &'static str;
    /// The operation of the section that removes the record.
    const REMOVE: CamStep;
    /// Its id as a number.
    fn raw(self) -> u64;
    /// The record of the number `raw`.
    fn of_raw(raw: u64) -> Self;
    /// The words of its row, with its place in the plan from 1 as `number`.
    fn row_word() -> Key;
    /// The icon of its row.
    fn icon() -> IconId;
    /// Why a request names none.
    fn unnamed() -> RecordSaid;
    /// The button its row bears beside its cross, if any.
    fn button() -> Option<ItemButton>;
}

impl SectionRecord for SetupId {
    const TAG: &'static str = "machining-setup";
    const SLOT: &'static str = "setup";
    const ROWS: &'static str = "setups";
    const ROW: &'static str = "setup-";
    const REMOVE: CamStep = CamStep::RemoveSetup;
    fn raw(self) -> u64 {
        SetupId::raw(self)
    }
    fn of_raw(raw: u64) -> Self {
        SetupId::of_raw(raw)
    }
    fn row_word() -> Key {
        key!("cam-plan-setup-row")
    }
    fn icon() -> IconId {
        IconId::MachiningSetup
    }
    fn unnamed() -> RecordSaid {
        RecordSaid::NoSetup
    }
    fn button() -> Option<ItemButton> {
        None
    }
}

impl SectionRecord for OperationId {
    const TAG: &'static str = "machining-operation";
    const SLOT: &'static str = "operation";
    const ROWS: &'static str = "operations";
    const ROW: &'static str = "operation-";
    const REMOVE: CamStep = CamStep::RemoveOperation;
    fn raw(self) -> u64 {
        OperationId::raw(self)
    }
    fn of_raw(raw: u64) -> Self {
        OperationId::of_raw(raw)
    }
    fn row_word() -> Key {
        key!("cam-plan-contour-row")
    }
    fn icon() -> IconId {
        IconId::MachiningContour
    }
    fn unnamed() -> RecordSaid {
        RecordSaid::NoOperation
    }
    /// The program of the operation written into a file.
    fn button() -> Option<ItemButton> {
        Some(ItemButton { glyph: ItemGlyph::Write, hint: Phrase::new(key!("cam-write-gcode-hint")), menu: Vec::new() })
    }
}

/// Why a request names no record.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum RecordSaid {
    /// No setup is named to change or remove.
    NoSetup,
    /// No operation is named to change or remove.
    NoOperation,
}

impl Said for RecordSaid {
    fn phrase(&self) -> Phrase {
        match self {
            RecordSaid::NoSetup => Phrase::new(key!("cam-no-setup-picked")),
            RecordSaid::NoOperation => Phrase::new(key!("cam-no-operation-picked")),
        }
    }

    fn tone(&self) -> Tone {
        match self {
            RecordSaid::NoSetup | RecordSaid::NoOperation => Tone::Refusal,
        }
    }
}

/// THE ITEM THE RECORD `id` IS NAMED BY: what a row of the plan reopens and removes, and what the tool reopened on it
/// holds.
pub(crate) fn item_of<R: SectionRecord>(id: R) -> LaidRef {
    LaidRef::new(R::TAG, id.raw())
}

/// The kind of the items the records of `R` are named by: what their tool reopens.
pub(crate) fn kind_of<R: SectionRecord>() -> LaidKind {
    LaidKind::of(R::TAG)
}

/// The record `item` names, when it names one of `R` ([`item_of`]).
pub(crate) fn record_of<R: SectionRecord>(item: LaidRef) -> Option<R> {
    let id = R::of_raw(item.raw());
    (item == item_of(id)).then_some(id)
}

/// The value that names `id` in a request.
pub(crate) fn value_of<R: SectionRecord>(id: R) -> SlotValue {
    SlotValue::Item(Picked::whole(ItemRef::Laid(item_of(id))))
}

/// The record a tool reopened holds, when it was reopened on one of `R`.
pub(crate) fn reopened<R: SectionRecord>(editing: Editing) -> Option<R> {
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

/// The put that names `id` in its slot of a request.
pub(crate) fn put_of<R: SectionRecord>(id: R) -> Option<SlotPut> {
    Some(SlotPut { slot: SlotKey::new(R::SLOT).ok()?, value: value_of(id) })
}

/// THE RECORD OF `R` `request` NAMES in its slot.
///
/// # Errors
///
/// None is named.
pub(crate) fn named<R: SectionRecord>(request: &SectionRequest) -> Result<R, Refusal> {
    let named = |value: &SlotValue| {
        let SlotValue::Item(Picked { item: ItemRef::Laid(laid), .. }) = value else { return None };
        record_of(*laid)
    };
    let mut puts = request.picks.iter().filter(|put| put.slot.as_str() == R::SLOT);
    puts.find_map(|put| named(&put.value)).ok_or_else(|| told(&R::unnamed()))
}

/// The row of the record `id`, the `place`-th of its list from 0: named by its place, opened by a double click, taken
/// out by its cross.
pub(crate) fn record_row<R: SectionRecord>(place: usize, id: R) -> Option<ListItem> {
    Some(ListItem {
        id: RowCode::numbered(R::ROW, id.raw())?,
        text: record_name::<R>(place),
        icon: Some(IconRef::Builtin(R::icon())),
        about: None,
        delete: ItemDelete::Offered,
        lit: ItemLit::Plain,
        extras: ItemExtras { button: R::button(), ..ItemExtras::default() },
    })
}

/// THE NAME OF THE RECORD of `R` standing `place`-th in its list from 0: its kind and its place from 1 ("Contour 1") -
/// what its row shows and what a file of it is named by.
pub(crate) fn record_name<R: SectionRecord>(place: usize) -> Phrase {
    Phrase::new(R::row_word()).with("number", Arg::count(qymcad_value::count32(place + 1)))
}

/// The record of `R` a row of the plan names; `None` for a row of none.
pub(crate) fn record_picked<R: SectionRecord>(picked: &ListPicked) -> Option<R> {
    (picked.row.as_str() == R::ROWS).then(|| picked.item.number(R::ROW)).flatten().map(R::of_raw)
}

/// What a double click on the row of a record asks: its tool reopened on it.
pub(crate) fn opened<R: SectionRecord>(picked: &ListPicked) -> Option<BenchAsk> {
    let id = record_picked::<R>(picked)?;
    Some(BenchAsk::Tool(ToolRequest::Reopen(ReopenTarget::AddOn(item_of(id)))))
}

/// What the cross of the row of a record asks: the record removed, as one step.
pub(crate) fn removed<R: SectionRecord>(bench: &WorkbenchId, picked: &ListPicked) -> Option<BenchAsk> {
    let id = record_picked::<R>(picked)?;
    Some(BenchAsk::Section(SectionRequest {
        bench: bench.clone(),
        op: OpCode::new(R::REMOVE.code()).ok()?,
        choices: Vec::new(),
        switches: Vec::new(),
        values: Vec::new(),
        picks: vec![put_of(id)?],
    }))
}
