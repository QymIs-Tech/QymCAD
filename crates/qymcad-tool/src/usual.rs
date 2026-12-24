//! What most tools do, written once: the state of a fresh take from the selection, a pick put into the slot that
//! wants it, the last pick stepped back, the values of a reopened record read back (an axis held on a body among
//! them), the request of a node made or changed by one builder, and where a refusal of the operation lands in the
//! tool.
//!
//! A tool calls these from its hooks; the host calls none of them in a tool's place, so a tool whose behaviour is its
//! own (a drawing chain, a corner set) is not overruled.

use std::borrow::Cow;
use std::collections::BTreeMap;

use qymcad_doc::{
    AnyId, BasePlane, ComponentRec, DatumNumber, DatumValue, DocView, FeatureKind, Id, InputSlot, ItemRef, MoveFeature,
    Node, NodePlace, Refusal, RefusalPlace, SketchPointRec, SpecSource, TopoKind, Value, ValueInput, ValueKey,
    display_name, stored_value,
};
use qymcad_math::Point2;
use qymcad_ops::{
    ChangeFeature, FeatureOp, FieldTable, NewFeature, OpRequest, Specs, StepDoes, comp_pattern_spec, connector_spec,
    datum_label, datum_spec, dimension_spec, kind_field_spec, param_spec, placement_spec, sketch_item_spec,
    sketch_size_spec, value_key_of,
};
use qymcad_phrase::{Arg, Phrase, key};
use qymcad_pick::{AxisRef, EmptyPlace, Hit, PlaneRef, SketchHit, WantKind};
use qymcad_select::{Accepts, Picked, ToolStart as Handed};
use qymcad_value::{Ident, ValueSpec};

use crate::{
    Back, ChoiceKey, Draft, Editing, FieldDefault, FieldEntry, FieldInput, FieldKey, FieldOrigin, FieldSpec,
    FieldValue, HitAnswer, InputRef, Lit, ModeKey, NameEntry, OpField, Origin, PerItemField, Pick, PointerPlace,
    Product, Remember, Remembered, RowKind, SettingNumber, SheetPoint, SlotFill, SlotKey, SlotPut, SlotSpec, SlotValue,
    SpacePoint, SwitchKey, Takes, TakesBefore, ToolSpec, ToolStart, ToolState, Wanted, said,
};

mod axis;
mod inputs;
mod readout;
mod reference;
pub use axis::{
    AxisRead, PickedAxis, axis_hit, axis_start, axis_value_refused, axis_values, body_axis, line_value, picked_axis,
};
pub use inputs::{Inputs, inputs};
pub use readout::{SlotNaming, named_readout, slot_asks, slot_readout, slot_said, slot_words, value_words};
pub use reference::{Referable, lit_of, lock_switched, mode_of, stored_key, value_mode, when_existing};

/// THE REFUSAL OF A PICK NO SLOT OF THE TOOL TAKES, in the words the frame says it with: the one a tool's own hit says
/// where it refuses a pick itself.
#[must_use]
pub fn pick_not_taken() -> Refusal {
    said::refusal(&said::HostSaid::PickNotTaken)
}

/// THE ANSWER OF A TOOL THAT REOPENS NO RECORD (a drag, a measure, the tools that keep no record of their own): the
/// record asked of it is gone for it, said at the record.
///
/// # Errors
///
/// Always: [`qymcad_doc::StructureRefusal::Gone`] where [`crate::ReopenTarget::place`] says.
pub fn reopens_no_record(target: &crate::ReopenTarget) -> Result<ToolState, Refusal> {
    Err(target.gone())
}

/// The wish of every slot that takes what was selected before the tool: what [`qymcad_select::Selection::for_tool`]
/// splits the selection by when the tool is taken.
#[derive(Clone, Copy, Debug)]
pub struct SlotsAccept<'a> {
    spec: &'a ToolSpec,
}

/// The wish of the slots of `spec` that take the selection.
#[must_use]
pub fn slots_accept(spec: &ToolSpec) -> SlotsAccept<'_> {
    SlotsAccept { spec }
}

impl Accepts for SlotsAccept<'_> {
    fn accepts(&self, picked: &Picked) -> bool {
        self.spec.slots.iter().filter(|s| s.before == TakesBefore::FromSelection).any(|s| slot_accepts(s, picked))
    }
}

/// Whether a slot takes a selected thing: by the picker's wish, or as a tree row of a kind it takes.
fn slot_accepts(slot: &SlotSpec, picked: &Picked) -> bool {
    slot.wants.accepts(picked) || matches!(picked.item, ItemRef::Record(id) if slot.rows.contains(&RowKind::of(id)))
}

/// Whether a slot holding `held` values has room for one more: the rule the host fills a slot by, so a tool that
/// routes a click itself (a drawing tool putting it into the first point slot that waits) fills the same slot.
#[must_use]
pub fn has_room(slot: &SlotSpec, held: usize) -> bool {
    let room = |most: u32| held < usize::try_from(most).unwrap_or(usize::MAX);
    match slot.takes {
        Takes::One => held == 0,
        Takes::Many { max } => max.is_none_or(room),
        Takes::Exactly { count } => room(count),
    }
}

/// The selection sorted into the slots of a tool.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Sorted {
    /// What each slot takes, in the order selected.
    pub picks: BTreeMap<SlotKey, SlotFill>,
    /// What no slot takes.
    pub left: Vec<Picked>,
}

/// The selection split for a tool, sorted into its slots: each thing taken goes into the first slot, in the spec's
/// order, that takes it and has room; what finds no room is left, with what the tool did not take at all.
#[must_use]
pub fn sort_into_slots(spec: &ToolSpec, handed: &Handed) -> Sorted {
    let mut sorted = Sorted::default();
    for picked in &handed.taken {
        let slot = spec.slots.iter().filter(|s| s.before == TakesBefore::FromSelection).find(|s| {
            slot_accepts(s, picked) && has_room(s, sorted.picks.get(&s.key).map_or(0, |fill| fill.values().len()))
        });
        match slot {
            Some(slot) => sorted.picks.entry(slot.key.clone()).or_default().values_mut().push(SlotValue::Item(*picked)),
            None => sorted.left.push(*picked),
        }
    }
    sorted.left.extend(handed.left.iter().copied());
    sorted
}

impl ToolStart {
    /// A start with nothing: no selection, no preset, nothing kept, no settings, taken at `origin`.
    #[must_use]
    pub fn nothing(origin: Origin) -> ToolStart {
        ToolStart {
            picks: BTreeMap::new(),
            left: Vec::new(),
            places: Vec::new(),
            preset: None,
            kept: None,
            settings: Vec::new(),
            origin,
        }
    }
}

/// THE START OF A TOOL REOPENED ON A RECORD: nothing selected, taken by a double click, its modes at their defaults
/// (the record says the ones it holds), and the person's settings and the values the tool keeps standing for the
/// fields the record stores no number for (the length of an extrusion through all, to a face or to a plane) - a field
/// starts as a fresh take starts it, so a mode that needs no value is not asked for one. The one start every reopen
/// builds its state from. Reported behaviour: a cut through all reopened refused Enter for a value it has no use for.
#[must_use]
pub fn reopen_start(spec: &ToolSpec, settings: &crate::ToolSettings) -> ToolStart {
    let fields = kept_of(spec, settings).map(|kept| Remembered { modes: Vec::new(), switches: Vec::new(), ..kept });
    ToolStart { kept: fields, settings: settings_of(spec, settings), ..ToolStart::nothing(Origin::DoubleClick) }
}

/// THE STATE A REOPEN STARTS FROM: the fresh state of [`reopen_start`], before the record is read back into it.
#[must_use]
pub fn reopen_state(spec: &ToolSpec, settings: &crate::ToolSettings) -> ToolState {
    start_from_selection(spec, &reopen_start(spec, settings))
}

/// What the tool keeps of its last use, as the person's settings hold it: its modes and fields, or its modes alone for
/// a tool that remembers nothing else.
pub(crate) fn kept_of(spec: &ToolSpec, settings: &crate::ToolSettings) -> Option<Remembered> {
    let kept = settings.kept.get(&spec.id)?;
    match spec.remembers {
        Remember::ModesAndFields | Remember::AppliedModes => Some(kept.clone()),
        Remember::Nothing => {
            Some(Remembered { modes: kept.modes.clone(), switches: Vec::new(), fields: Vec::new(), ..kept.clone() })
        }
    }
}

/// The numbers of the settings the defaults of the tool's fields read.
pub(crate) fn settings_of(spec: &ToolSpec, settings: &crate::ToolSettings) -> Vec<SettingNumber> {
    spec.fields
        .iter()
        .filter_map(|field| match &field.default {
            FieldDefault::Setting(setting) => {
                settings.setting_number(setting).map(|number| SettingNumber { setting: setting.clone(), number })
            }
            FieldDefault::Number(_) | FieldDefault::Derived | FieldDefault::Kept { .. } => None,
        })
        .collect()
}

/// The state of a fresh take: each mode at its default, then as kept, then as the command presets it; each switch the
/// same; the slots holding what the selection gave them; each field at its default (a number, a setting, what was
/// kept; a field of words empty, for the tool's start to fill); editing nothing; taken where the start says.
#[must_use]
pub fn start_from_selection(spec: &ToolSpec, start: &ToolStart) -> ToolState {
    let mut state = ToolState::taken_at(start.origin.clone());
    for mode in &spec.modes {
        state.modes.insert(mode.key.clone(), mode.default.clone());
    }
    for switch in &spec.switches {
        state.switches.insert(switch.key.clone(), switch.default);
    }
    let kept_modes = start.kept.iter().flat_map(|kept| kept.modes.iter());
    let preset_modes = start.preset.iter().flat_map(|preset| preset.modes.iter());
    // checked against the spec: a live choice is data of a take, chosen by the tool from its data at its start
    for set in kept_modes.chain(preset_modes) {
        if spec.mode(&set.group).is_some_and(|group| group.choices.iter().any(|c| c.key == set.choice)) {
            state.modes.insert(set.group.clone(), set.choice.clone());
        }
    }
    let kept_switches = start.kept.iter().flat_map(|kept| kept.switches.iter());
    let preset_switches = start.preset.iter().flat_map(|preset| preset.switches.iter());
    for set in kept_switches.chain(preset_switches) {
        if spec.switch(&set.key).is_some() {
            state.switches.insert(set.key.clone(), set.is);
        }
    }
    state.slots.clone_from(&start.picks);
    for field in &spec.fields {
        state.fields.insert(field.key.clone(), default_entry(field, start));
    }
    state
}

/// The entry a field starts with.
fn default_entry(field: &FieldSpec, start: &ToolStart) -> FieldEntry {
    let shown = declared_quantity(field);
    let literal = |number: f64, origin| FieldEntry::of_input_shown(&ValueInput::Literal(number), origin, shown);
    if field.value == FieldValue::Words {
        return FieldEntry::words("", FieldOrigin::Default);
    }
    match &field.default {
        FieldDefault::Number(number) => literal(*number, FieldOrigin::Default),
        FieldDefault::Setting(setting) => start.settings.iter().find(|s| s.setting == *setting).map_or_else(
            || FieldEntry::typed("", FieldOrigin::Default, None),
            |s| literal(s.number, FieldOrigin::Default),
        ),
        FieldDefault::Derived => FieldEntry::typed("", FieldOrigin::Default, None),
        FieldDefault::Kept { first } => {
            start.kept.iter().flat_map(|kept| kept.fields.iter()).find(|set| set.field == field.key).map_or_else(
                || literal(*first, FieldOrigin::Default),
                |set| FieldEntry::of_input_shown(&set.input, FieldOrigin::Kept, shown),
            )
        }
    }
}

/// A click on what the slot `slot` holds lets it go, as the released workbenches let go a pick a second click landed on
/// (a plane, a body, a face of a part); `None` when the click gives the slot something it does not hold, and the usual
/// rule places it. The slot's value of the click is read by the usual rule over that slot alone, so a click a slot
/// with room would take is not sent there first.
#[must_use]
pub fn let_go_again(spec: &ToolSpec, state: &ToolState, pick: &Pick, slot: &SlotKey) -> Option<HitAnswer> {
    if state.values(slot).is_empty() {
        return None;
    }
    match fill_slot(spec, state, pick, slot) {
        HitAnswer::Fill(put) | HitAnswer::Toggle(put) if state.values(slot).contains(&put.value) => {
            Some(HitAnswer::Toggle(put))
        }
        HitAnswer::Fill(_)
        | HitAnswer::Toggle(_)
        | HitAnswer::Replace(_)
        | HitAnswer::Finish(_)
        | HitAnswer::Refuse(_)
        | HitAnswer::HandOver(_)
        | HitAnswer::Pass => None,
    }
}

/// A pick put into the slot `slot` alone, by the usual rule over that slot ([`fill_by_wants`]): the one door a tool
/// sends a click past the slots before it by, when what the click is for is told by the tool's own state (the face an
/// extrusion reaches, once its profile is held).
#[must_use]
pub fn fill_slot(spec: &ToolSpec, state: &ToolState, pick: &Pick, slot: &SlotKey) -> HitAnswer {
    let alone =
        ToolSpec { slots: spec.slots.iter().filter(|spec| spec.key == *slot).cloned().collect(), ..spec.clone() };
    fill_by_wants(&alone, state, pick)
}

/// A pick put into the slot that wants it: the first shown slot, in the spec's order, that takes it and has room,
/// else the first shown slot that takes it. A face, an edge or a vertex picked for a slot that takes bodies is taken
/// as its body, here and nowhere else. A curve of a sketch is taken with the place on it the click stood at (where a
/// point lands on the curve, which piece of it a trim takes), as a point of the sheet on that curve; a slot that takes
/// many values takes the curve itself, so a second click on it takes it out. A slot that takes many values toggles
/// the value; one that takes one replaces it. A pick no slot takes is refused in words, never dropped.
#[must_use]
pub fn fill_by_wants(spec: &ToolSpec, state: &ToolState, pick: &Pick) -> HitAnswer {
    let shown: Vec<&SlotSpec> = spec.slots.iter().filter(|s| s.takes_clicks(state)).collect();
    let fits: Vec<SlotPut> = shown
        .iter()
        .filter_map(|slot| slot_value(slot, pick).map(|value| SlotPut { slot: slot.key.clone(), value }))
        .collect();
    let roomy = fits.iter().find(|put| {
        let held = state.values(&put.slot).len();
        spec.slot(&put.slot).is_some_and(|slot| has_room(slot, held))
    });
    let Some(put) = roomy.or_else(|| fits.first()) else {
        return HitAnswer::Refuse(said::refusal(&said::HostSaid::PickNotTaken));
    };
    match spec.slot(&put.slot).map(|slot| slot.takes) {
        Some(Takes::Many { .. }) => HitAnswer::Toggle(put.clone()),
        Some(Takes::One | Takes::Exactly { .. }) | None => HitAnswer::Fill(put.clone()),
    }
}

/// The value a pick gives a slot, or `None` when the slot does not take it.
fn slot_value(slot: &SlotSpec, pick: &Pick) -> Option<SlotValue> {
    hit_value(slot, &pick.on, pick.at)
}

/// The value a hit gives a slot: a thing of the view by the slot's wish, a row of the tree by the kinds of rows it
/// takes, an empty place by the kind of place it wishes for.
fn hit_value(slot: &SlotSpec, hit: &Hit, at: PointerPlace) -> Option<SlotValue> {
    let wants = &slot.wants;
    let element = |item: ItemRef, sub, kind: WantKind| {
        if wants.takes(kind) {
            Some(SlotValue::Item(Picked { item, sub: Some(sub) }))
        } else {
            wants.takes(WantKind::Body).then_some(SlotValue::Item(Picked::whole(item)))
        }
    };
    let record =
        |id: AnyId, kind: WantKind| wants.takes(kind).then_some(SlotValue::Item(Picked::whole(ItemRef::Record(id))));
    match *hit {
        Hit::Face { item, face, at: _ } => element(item, face, WantKind::Face),
        Hit::Edge { item, edge, at: _ } => element(item, edge, WantKind::Edge),
        Hit::Corner { item, vertex, at: _ } => element(item, vertex, WantKind::Corner),
        Hit::Body { item } => wants.takes(WantKind::Body).then_some(SlotValue::Item(Picked::whole(item))),
        Hit::Plane { plane, at: _ } => wants.takes(hit.kind()).then_some(SlotValue::Plane(plane)),
        Hit::Axis { axis } => wants.takes(WantKind::Axis).then_some(SlotValue::Axis(axis)),
        Hit::DatumPoint { point, at: _ } => record(AnyId::Point(point), WantKind::DatumPoint),
        Hit::Contour { sketch: _, contour } => record(AnyId::Contour(contour), WantKind::Contour),
        Hit::Sketch { sketch, hit } => {
            if !wants.takes_sketch(hit.kind()) {
                return None;
            }
            let many = matches!(slot.takes, Takes::Many { .. });
            match (hit, hit.record()) {
                (SketchHit::Curve { curve: _, at: on }, Some(_)) if !many => {
                    Some(SlotValue::Sheet(SheetPoint { sketch, at: on, on: Some(hit) }))
                }
                (_, Some(id)) => Some(SlotValue::Item(Picked::whole(ItemRef::Record(id)))),
                (_, None) => sheet_point_at(hit, at, |_| None)
                    .map(|point| SlotValue::Sheet(SheetPoint { sketch, at: point, on: Some(hit) })),
            }
        }
        Hit::Row { row } => {
            let picked = Picked::whole(ItemRef::Record(row));
            slot_accepts(slot, &picked).then_some(SlotValue::Item(picked))
        }
        Hit::Place { place } => wants.takes(WantKind::Place(place.kind())).then_some(match place {
            EmptyPlace::Space { at } => SlotValue::Space(SpacePoint { at, on: None, frame: None }),
            EmptyPlace::Sheet { sketch, at } => SlotValue::Sheet(SheetPoint { sketch, at, on: None }),
        }),
        Hit::Glyph { layout: _, element: _, record: _ } | Hit::Handle { layout: _, element: _ } => None,
    }
}

/// The pointer on the sheet, when it is over the sheet.
#[must_use]
pub fn pointer_on_sheet(at: PointerPlace) -> Option<Point2> {
    match at {
        PointerPlace::Sheet(place) => Some(place.at),
        PointerPlace::Space(_) | PointerPlace::Off => None,
    }
}

/// THE POINT OF THE SHEET A HIT OF A SKETCH STANDS AT, the pointer standing at `at`: a point of the sketch where
/// `point_at` says it stands; a place on a curve, the middle of a line, a quadrant, a crossing of two curves, a node of
/// the grid or a place on an edge of a reference body where the picker put it; the pointer itself over an axis or a
/// size caption. `None` for a text, a note, a dimension, a badge or a handle. The one reading of a sheet point, the
/// frame's and every tool's.
#[must_use]
pub fn sheet_point_at(
    hit: SketchHit,
    at: PointerPlace,
    point_at: impl FnOnce(Id<SketchPointRec>) -> Option<Point2>,
) -> Option<Point2> {
    match hit {
        SketchHit::Point(id) => point_at(id),
        SketchHit::Curve { curve: _, at }
        | SketchHit::Midpoint { line: _, at }
        | SketchHit::Quadrant { curve: _, side: _, at }
        | SketchHit::Crossing { curve: _, with: _, at }
        | SketchHit::GridNode { at } => Some(at),
        SketchHit::Axis(_) | SketchHit::SizeCaption(_) => pointer_on_sheet(at),
        SketchHit::Text(_)
        | SketchHit::Note(_)
        | SketchHit::Dimension(_)
        | SketchHit::Badge(_)
        | SketchHit::Handle { .. } => None,
    }
}

/// THE STEP BACK OF A TOOL, in every workbench: every pick let go at once, the fields as typed, so the next Esc puts
/// the tool down; with nothing picked the tool goes at the first. The picks of a tool are one choice made before the
/// values (the contours and their sketch, the edges of a rounding, the curves of a mirror). Reported behaviour: a tool
/// with twenty picks took twenty-one presses of Esc, the picks let go one by one from the last.
#[must_use]
pub fn release_every_pick(spec: &ToolSpec, state: &ToolState) -> Back {
    let held = spec.slots.iter().any(|slot| slot.shown.holds(state) && !state.values(&slot.key).is_empty());
    if !held {
        return Back::Nothing;
    }
    let mut next = state.clone();
    next.slots.clear();
    // a value given to one pick goes with the pick, and the sets of the picks with them
    next.per_item.clear();
    next.sets.clear();
    Back::Replace(Box::new(next))
}

/// The state of a tool reopened on a record: a fresh state of [`reopen_start`], editing the record, every field the
/// operation stores read back from the record as it stands - its formula as typed, its number in canonical text, the
/// name it holds. The tool adds what only it knows how to read back (references into slots, choices into modes).
///
/// # Errors
///
/// [`qymcad_doc::StructureRefusal::Gone`] when the document does not hold the record.
pub fn reopen_from_values(
    spec: &ToolSpec,
    target: &crate::ReopenTarget,
    read: &crate::ToolRead<'_>,
) -> Result<ToolState, Refusal> {
    let doc = &read.doc;
    if !target.record().is_some_and(|record| doc.holds(record)) {
        return Err(target.gone());
    }
    let mut state = reopen_state(spec, read.settings);
    state.editing = target.editing();
    for field in &spec.fields {
        let Some(op) = field.value.op() else { continue };
        let Some(key) = value_key(op, &state.editing, doc) else { continue };
        let Some(entry) = reopened_field(doc, &key) else { continue };
        state.fields.insert(field.key.clone(), entry);
    }
    Ok(state)
}

/// A stored value as the field of a reopened tool holds it: its formula as typed, its number in canonical text in the
/// unit its spec shows it in (per cent for a share), the name it holds. What [`reopen_from_values`] reads every field
/// by, and what a tool reads a field by whose record the edited one only leads to (an end of a joint is a connector of
/// its own). `None` when nothing is stored under `key`.
#[must_use]
pub fn reopened_field(doc: &DocView<'_>, key: &ValueKey) -> Option<FieldEntry> {
    let input = stored(*doc, key)?;
    let name = doc.names().name_of(key).map_or(NameEntry::None, |name| NameEntry::Kept { name: name.clone() });
    let shown = Specs.spec(*doc, key).quantity;
    Some(FieldEntry::of_input_shown(&input, FieldOrigin::Reopened, Some(shown)).named(name))
}

/// What is stored under a key.
fn stored(doc: DocView<'_>, key: &ValueKey) -> Option<ValueInput> {
    stored_value(&doc, key).map(|value| value.input().clone())
}

/// The key of the stored value a field of a tool edits, when the tool edits a record that holds it: the one rule
/// of the operations ([`value_key_of`]) over the record edited.
#[must_use]
pub fn value_key(field: &OpField, editing: &Editing, doc: &DocView<'_>) -> Option<ValueKey> {
    value_key_of(field.value_field(), editing.record()?, doc)
}

/// The spec a field is judged by, from the one place it is declared: the stored value's spec for a record being
/// edited (routed by [`Specs`]), the kind's field table of the node the draft makes, the declaration of a kind
/// before its record exists, or the tool's own spec. `None` where the kind the person has not chosen yet decides the
/// spec (a joint slot, a relation ratio): the operation's check judges those on every keystroke.
#[must_use]
pub fn field_value_spec(
    field: &FieldSpec,
    draft: Option<&OpRequest>,
    editing: &Editing,
    doc: &DocView<'_>,
) -> Option<ValueSpec> {
    stored_field_spec(field, draft, editing, *doc).map(typed_count)
}

/// The spec a field's value is stored by, from the one place it is declared ([`field_value_spec`] less the bound of
/// typing).
fn stored_field_spec(
    field: &FieldSpec,
    draft: Option<&OpRequest>,
    editing: &Editing,
    doc: DocView<'_>,
) -> Option<ValueSpec> {
    let op = match &field.value {
        FieldValue::Own(spec) => return Some(*spec),
        FieldValue::Words => return None,
        FieldValue::Op(op) | FieldValue::PerItem(PerItemField { slot: _, value: op, grouping: _ }) => op,
    };
    if let Some(key) = value_key(op, editing, &doc) {
        return Some(Specs.spec(doc, &key));
    }
    match *op {
        OpField::Feature { kind, field } => drafted_kind(draft)
            .filter(|drafted| drafted.code() == kind)
            .and_then(|drafted| drafted.decl(field))
            .map(|decl| decl.spec)
            .or_else(|| kind_field_spec(kind, field)),
        OpField::Dimension(_)
        | OpField::SketchItem(_)
        | OpField::SketchSize(_)
        | OpField::Datum(_)
        | OpField::Connector(_)
        | OpField::CompPattern(_)
        | OpField::Placement(_)
        | OpField::Param
        | OpField::Joint { slot: _, role: _ }
        | OpField::Relation => declared_op_spec(*op),
    }
}

/// THE BOUND OF A COUNT TYPED: a count field of a tool takes at most [`qymcad_value::Limits::MAX_PATTERN_ALONG`]
/// copies, whatever more a document holds and opens with (a file of the released program, a pattern made before).
/// Reported behaviour: no pattern had a most count of elements; it should be 100 or 150.
fn typed_count(spec: ValueSpec) -> ValueSpec {
    let most = f64::from(qymcad_value::Limits::MAX_PATTERN_ALONG);
    let capped = (spec.quantity == qymcad_value::Quantity::Count && spec.range.max() > most)
        .then(|| qymcad_value::Range::new(spec.range.min()..=most))
        .flatten();
    capped.map_or(spec, |range| ValueSpec { range, ..spec })
}

/// The quantity a field is shown in by its declaration alone, with no document and no draft: the tool's own spec,
/// or the spec its operation field declares for every record. What a field's number is written in when the tool puts
/// it there (a default, a kept or reopened value, a dragged one), so the share 0.5 reads `50`; `None` for words and
/// for a field whose kind decides its spec (a joint slot), whose number is written as it is stored.
#[must_use]
pub fn declared_quantity(field: &FieldSpec) -> Option<qymcad_value::Quantity> {
    let spec = match &field.value {
        FieldValue::Own(spec) => Some(*spec),
        FieldValue::Words => None,
        FieldValue::Op(op) | FieldValue::PerItem(PerItemField { slot: _, value: op, grouping: _ }) => {
            declared_op_spec(*op)
        }
    };
    spec.map(|spec| spec.quantity)
}

/// The spec an operation field declares for every record of it, read from its table alone.
fn declared_op_spec(op: OpField) -> Option<ValueSpec> {
    match op {
        OpField::Feature { kind, field } => kind_field_spec(kind, field),
        OpField::Dimension(kind) => Some(dimension_spec(kind)),
        OpField::SketchItem(kind) => Some(sketch_item_spec(kind)),
        OpField::SketchSize(size) => Some(sketch_size_spec(size)),
        OpField::Datum(number) => Some(datum_spec(number)),
        OpField::Connector(connector) => Some(connector_spec(connector)),
        OpField::CompPattern(pattern) => Some(comp_pattern_spec(pattern)),
        OpField::Placement(field) => Some(placement_spec(field)),
        OpField::Param => Some(param_spec()),
        OpField::Joint { slot: _, role: _ } | OpField::Relation => None,
    }
}

/// The change a draft asks at heart: the draft without the names given with it, and of a batch its first step, the
/// steps after it being what that change takes along (as [`crate::OpKind::of`] reads a batch).
fn heart(draft: &OpRequest) -> &OpRequest {
    let unnamed = draft.unnamed();
    match unnamed {
        OpRequest::Batch(batch) => match batch.steps.first().map(|step| &step.does) {
            Some(StepDoes::Request(first)) => heart(first),
            Some(StepDoes::MadeValue(_) | StepDoes::OnMade(_) | StepDoes::OnMadeBody(_)) | None => unnamed,
        },
        OpRequest::Doc(_)
        | OpRequest::Value(_)
        | OpRequest::Sketch(_)
        | OpRequest::Feature(_)
        | OpRequest::Timeline(_)
        | OpRequest::Assembly(_)
        | OpRequest::Land(_)
        | OpRequest::Paste(_)
        | OpRequest::Named(_) => unnamed,
    }
}

/// The node kind a draft makes or changes to; for a body moved, the move its numbers are judged as, so the fields of a
/// Body-kind tool that moves a body read the move's field table.
fn drafted_kind(draft: Option<&OpRequest>) -> Option<Cow<'_, FeatureKind>> {
    let OpRequest::Feature(op) = heart(draft?) else { return None };
    match op {
        FeatureOp::Create(new) => Some(Cow::Borrowed(&new.spec)),
        FeatureOp::Change(change) => Some(Cow::Borrowed(&change.spec)),
        FeatureOp::MoveBody(moved) => Some(Cow::Owned(FeatureKind::Move(MoveFeature {
            source: moved.body,
            by: moved.step.clone(),
            keeps: qymcad_doc::MoveKeeps::Moved,
        }))),
        FeatureOp::NewDatum(_)
        | FeatureOp::ChangeDatum(_)
        | FeatureOp::DatumWhereItStands(_)
        | FeatureOp::PieceToPart(_)
        | FeatureOp::DeleteBody(_)
        | FeatureOp::AcceptFoundByPlace(_)
        | FeatureOp::SetBodyLook(_) => None,
    }
}

/// Whether a draft makes or changes a datum: a refusal of one of its numbers not made yet names the field by its
/// caption ([`datum_label`]).
fn drafts_datum(draft: Option<&OpRequest>) -> Drafted {
    match draft.map(heart) {
        Some(OpRequest::Feature(FeatureOp::NewDatum(_) | FeatureOp::ChangeDatum(_))) => Drafted::Datum,
        Some(_) | None => Drafted::Other,
    }
}

/// The node a draft changes the datum of.
fn changes_datum(draft: Option<&OpRequest>) -> Option<Id<Node>> {
    match draft.map(heart) {
        Some(OpRequest::Feature(FeatureOp::ChangeDatum(change))) => Some(change.node),
        Some(_) | None => None,
    }
}

/// Which number of its datum a datum value is.
fn datum_number(value: DatumValue) -> DatumNumber {
    match value {
        DatumValue::Plane { field, .. } | DatumValue::Axis { field, .. } | DatumValue::Point { field, .. } => field,
    }
}

/// What a draft makes, as far as the caption of a refused number goes.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Drafted {
    /// A datum made or changed.
    Datum,
    /// Anything else.
    Other,
}

/// Where a refusal of the operation lands in the tool: the field or slot or mode group whose code the refused input
/// names (for a node or a body move not made yet, a field is also named by its caption in the kind's field table, for
/// a datum not made yet by [`datum_label`]), the field whose stored value the refusal names, else the tool as a whole.
#[must_use]
pub fn refusal_place(spec: &ToolSpec, state: &ToolState, draft: Option<&OpRequest>, refusal: &Refusal) -> InputRef {
    match &refusal.at {
        RefusalPlace::Input(input) => input_place(spec, state, draft, input),
        RefusalPlace::Value(key) => {
            let Editing::Node(node) = state.editing else { return InputRef::Whole };
            let answers = |f: &&FieldSpec| match key {
                ValueKey::Feature(value) => {
                    value.node == node
                        && matches!(f.value.op(), Some(OpField::Feature { kind: _, field }) if *field == value.field)
                }
                ValueKey::Datum(value) => {
                    changes_datum(draft) == Some(node)
                        && matches!(f.value.op(), Some(OpField::Datum(number)) if *number == datum_number(*value))
                }
                ValueKey::Param(_)
                | ValueKey::Dimension(_)
                | ValueKey::Joint(_)
                | ValueKey::Connector(_)
                | ValueKey::Relation(_)
                | ValueKey::SketchItem(_)
                | ValueKey::CompPattern(_) => false,
            };
            shown_first(spec, state, |f| answers(&f)).map_or(InputRef::Whole, |f| InputRef::Field(f.key.clone()))
        }
        RefusalPlace::Record(_) | RefusalPlace::Whole => InputRef::Whole,
    }
}

/// The place of a refusal of an input the refusal names by its code: the field, then the slot, then the mode group
/// whose code it is (for a node or a body move not made yet, a field is also named by its caption in the kind's field
/// table, for a datum not made yet by [`datum_label`]), else the tool as a whole.
fn input_place(spec: &ToolSpec, state: &ToolState, draft: Option<&OpRequest>, input: &InputSlot) -> InputRef {
    let labelled = |field: &FieldSpec| match field.value.op() {
        Some(OpField::Feature { kind: _, field }) => drafted_kind(draft)
            .and_then(|kind| kind.decl(*field))
            .is_some_and(|decl| decl.label.as_str() == input.code.as_str()),
        Some(OpField::Datum(number)) => {
            drafts_datum(draft) == Drafted::Datum && datum_label(*number).as_str() == input.code.as_str()
        }
        Some(_) | None => false,
    };
    if let Some(field) = shown_first(spec, state, |f| f.key.answers(input) || labelled(f)) {
        return InputRef::Field(field.key.clone());
    }
    if let Some(slot) = spec.slots.iter().find(|s| s.key.answers(input)) {
        return InputRef::Slot(slot.key.clone());
    }
    spec.modes.iter().find(|m| m.key.answers(input)).map_or(InputRef::Whole, |m| InputRef::Mode(m.key.clone()))
}

/// THE FIELD A REFUSAL LANDS AT, A SHOWN ONE FIRST: two fields of one tool may store one value of the record, one shown
/// in each mode (the second leg of a chamfer and its angle), and a refusal of the value lands at the field the person
/// typed it into, the one shown. A field no shown one answers for is found among the hidden.
fn shown_first<'a>(spec: &'a ToolSpec, state: &ToolState, fits: impl Fn(&FieldSpec) -> bool) -> Option<&'a FieldSpec> {
    let shown = spec.fields.iter().filter(|f| f.shown.holds(state)).find(|f| fits(f));
    shown.or_else(|| spec.fields.iter().find(|f| fits(f)))
}

/// THE REQUEST OF A TOOL THAT MAKES NOTHING (a measure): ready with nothing to write once every input it waits for is
/// in, else waiting for the first one missing ([`inputs`]).
#[must_use]
pub fn makes_nothing(spec: &ToolSpec, state: &ToolState) -> Draft {
    match inputs(spec, state) {
        Ok(_) => Draft::Ready(Product::Nothing),
        Err(wanted) => Draft::Waiting(wanted),
    }
}

/// Where a node made by a tool goes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct NewAt {
    /// The part it belongs to.
    pub part: Id<ComponentRec>,
    /// Its place in the timeline.
    pub place: NodePlace,
}

/// The one request builder of a node: a node made when the tool edits nothing, the same spec put into the node when
/// it edits one. Create and edit cannot drift apart: both carry the spec the tool built.
#[must_use]
pub fn feature_request(editing: &Editing, at: &NewAt, spec: FeatureKind) -> OpRequest {
    match *editing {
        Editing::Node(node) => OpRequest::Feature(FeatureOp::Change(Box::new(ChangeFeature { node, spec }))),
        Editing::New
        | Editing::Joint(_)
        | Editing::Relation(_)
        | Editing::SketchItem(_)
        | Editing::CompPattern(_)
        | Editing::Connector(_)
        | Editing::Param(_)
        | Editing::Mate(_)
        | Editing::AddOn(_) => {
            OpRequest::Feature(FeatureOp::Create(Box::new(NewFeature { spec, part: at.part, place: at.place })))
        }
    }
}

/// The number a field holds now, a formula worked out over the document's names: where a handle of the field stands,
/// where a section is cut. `None` while the field waits, does not read, or reads a name that has no number.
#[must_use]
pub fn field_number(state: &ToolState, field: &FieldKey, read: &crate::ToolRead<'_>) -> Option<f64> {
    read.number(state.input(field)?).ok()
}

/// Whether the field's text is empty: a field that waits.
#[must_use]
pub fn is_waiting(entry: &FieldEntry) -> bool {
    matches!(entry.input, FieldInput::Empty)
}

/// The defaults a tool derives (`derived.defaults`) put into the fields of `state` whose default the tool derives, or
/// reads from a setting and works out further (the length of an extrusion, signed by the side its operation takes),
/// and that nobody typed or dragged, each keeping the name it was given: what the host does every time it works the
/// stage out, and what a tool does to the state a click would make before it draws what that click would lay.
pub fn put_derived_defaults(spec: &ToolSpec, state: &mut ToolState, derived: &crate::Derived) {
    for set in &derived.defaults {
        let by_tool = spec
            .field(&set.field)
            .is_some_and(|f| matches!(f.default, FieldDefault::Derived | FieldDefault::Setting(_)));
        if by_tool && state.untouched(&set.field) {
            let name = state.entry(&set.field).map_or(NameEntry::None, |e| e.name.clone());
            let shown = spec.field(&set.field).and_then(declared_quantity);
            let entry = FieldEntry::of_input_shown(&set.input, FieldOrigin::Default, shown).named(name);
            state.fields.insert(set.field.clone(), entry);
        }
    }
}

/// The words `name`, told apart from the names the components of the document are shown by: as they are when no
/// component other than a repeat ([`qymcad_doc::apart::component_repeats`]: a part holding an instance node, which
/// keeps the name of what it repeats) is shown so, else numbered from 2
/// by the catalogue's `name-numbered` ("Block piece (2)"), the first number no component is shown by. Each name is
/// read as the person reads it ([`crate::ToolRead::words`]), so a name the program made and one the person typed
/// that read alike are one name. What a name offered for a part made from a piece stands as.
#[must_use]
pub fn name_apart(read: &crate::ToolRead<'_>, name: &str) -> String {
    let repeats = qymcad_doc::apart::component_repeats(read.doc);
    let shown: Vec<String> = read
        .doc
        .components()
        .store()
        .ids()
        .filter(|component| !repeats.contains(component))
        .map(|component| read.words.name(&display_name(&read.doc, AnyId::Component(component))))
        .collect();
    let numbered = |n: u32| {
        let phrase = Phrase::new(key!("name-numbered"))
            .with("name", Arg::Text(name.to_owned()))
            .with("n", Arg::Count(i64::from(n)));
        read.words.say(&phrase)
    };
    qymcad_doc::apart::apart_by(name, &|words| shown.iter().any(|one| one == words), &numbered)
}
