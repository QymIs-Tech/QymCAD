//! The box of the sizes of a shape: the fields a drawing tool shows at a shape it has just laid or a shape reopened
//! by a double click, and the request that sets them. The one job owned here: the pieces of that box every drawing
//! tool shares - a size field, what the box leaves behind when the person goes on drawing, a pick taken into the
//! state as the host takes one, the dimension that holds the length of a line, and the steps of a change of sizes put
//! together as one request. The dimension that holds the size of a round curve is the workbench's
//! ([`crate::common::round_dimensions`]), since the radius tool reads it too.
//!
//! A size the person did not touch is not laid: a box closed untouched leaves the shape free, so a circle drawn does
//! not come with a diameter that over-defines the sketch the moment a tangent is laid on it. Reported behaviour: "a
//! double click, if the size was not changed, must not put a dimension line on the circle".

use qymcad_doc::{
    ConstraintKind, ConstraintRec, DimLabel, DimMode, DimensionValue, DistanceAxis, Id, InputSlot, LabelAlong,
    LabelStand, LinePoints, SketchPointRec, SketchRec, ValueInput, ValueKey,
};
use qymcad_ops::{
    AddDimension, BatchStep, GiveName, HeldSize, OpRequest, SetDimMode, SketchOp, SketchSize, StepDoes, ValueOp,
};
use qymcad_phrase::{Key, MessageKey};
use qymcad_tool::{
    Draft, Editing, FieldAnchor, FieldDefault, FieldEntry, FieldKey, FieldOrigin, FieldSpec, FieldValue, NameReach,
    Naming, OpField, SlotPut, SwitchKey, Takes, ToolRead, ToolSpec, ToolState, usual,
};

use super::frame::when_existing;
pub(super) use crate::common::steps_draft;
use crate::common::{Referable, item_of, lit_of, mode_of, set_stored};

/// A field of the box: shown while a shape laid or reopened is edited, its range the operation's own, a name may be
/// given with it.
pub(super) fn size_field(key: FieldKey, caption: Key, value: OpField) -> FieldSpec {
    FieldSpec {
        key,
        caption: MessageKey::Builtin(caption),
        value: FieldValue::Op(value),
        default: FieldDefault::Derived,
        anchor: FieldAnchor::InBox,
        naming: Naming::Nameable(NameReach::Number),
        shown: when_existing(),
    }
}

/// A field holding a size read off the geometry of a shape edited.
pub(super) fn reopened(number: f64) -> FieldEntry {
    FieldEntry::of_input(&ValueInput::Literal(number), FieldOrigin::Reopened)
}

/// What the tool holds once the person leaves the box to go on drawing: it makes something new again, its slots as
/// they stand (a chain of lines goes on from its end), each field whose default the tool derives waiting for the
/// clicks that give it, so a size read off the shape edited is not taken for the next one.
pub(super) fn left_box(spec: &ToolSpec, state: &ToolState) -> ToolState {
    let mut next = state.clone();
    next.editing = Editing::New;
    for field in spec.fields.iter().filter(|field| field.default == FieldDefault::Derived) {
        let entry = match field.value {
            FieldValue::Words => FieldEntry::words("", FieldOrigin::Default),
            FieldValue::Op(_) | FieldValue::Own(_) | FieldValue::PerItem(_) => {
                FieldEntry::typed("", FieldOrigin::Default, None)
            }
        };
        next.fields.insert(field.key.clone(), entry);
    }
    next
}

/// How a pick goes into a slot.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum PutHow {
    /// Into the slot.
    Fill,
    /// Out when held, in when not.
    Toggle,
}

/// The state with a pick taken as the host takes one: a slot of one value replaced, a slot of more added to, a value
/// held taken out by a toggle. What a click in the box answers, since the click leaves the box first and the host
/// puts a pick only into the state it holds.
pub(super) fn with_put(spec: &ToolSpec, mut state: ToolState, put: SlotPut, how: PutHow) -> ToolState {
    let takes = spec.slot(&put.slot).map(|slot| slot.takes);
    let values = state.slots.entry(put.slot).or_default().values_mut();
    if let Some(at) = values.iter().position(|value| *value == put.value) {
        if how == PutHow::Toggle {
            values.remove(at);
        }
        return state;
    }
    match takes {
        Some(Takes::One) | None => *values = vec![put.value],
        Some(Takes::Many { .. } | Takes::Exactly { .. }) => values.push(put.value),
    }
    state
}

/// Whether the person changed a field of the box: typed it, dragged it, or named it - a name typed or taken away lays
/// the size as it stands with its name. Reported behaviour: a driver given in the box of a shape laid no dimension.
pub(super) fn touched(state: &ToolState, field: &FieldKey) -> bool {
    state.entry(field).is_some_and(|entry| {
        entry.origin.given_by_person()
            || matches!(entry.name, qymcad_tool::NameEntry::Typed { .. } | qymcad_tool::NameEntry::Cleared { .. })
    })
}

/// One step of a change of sizes, made for `field`: a refusal of it lights that field.
pub(super) fn step(field: &FieldKey, request: OpRequest) -> BatchStep {
    BatchStep { at: Some(InputSlot { code: field.code().clone() }), does: StepDoes::Request(request) }
}

/// The step that sets the value a field changed holds in the record edited, when the record keeps that value: the
/// one rule of the operations from a record and a field to the key of its value.
pub(super) fn set_step(spec: &ToolSpec, state: &ToolState, read: &ToolRead<'_>, field: &FieldKey) -> Option<BatchStep> {
    if !touched(state, field) {
        return None;
    }
    set_stored(spec, state, read, field).map(|request| step(field, request))
}

/// A new dimension of `kind` in `mode` in the sketch at the value typed, its label where the view puts it.
pub(super) fn new_dimension(
    sketch: Id<SketchRec>,
    kind: ConstraintKind,
    value: ValueInput,
    mode: DimMode,
) -> OpRequest {
    let label = DimLabel { stand: LabelStand::Default, along: LabelAlong::Default };
    OpRequest::Sketch(SketchOp::Dimension(AddDimension {
        sketch,
        kind,
        value,
        mode,
        label,
        name: None,
        if_held: HeldSize::Refused,
    }))
}

/// A size of a shape's box a dimension holds, asked for in the box: its field, the "ref." switch of its row when it has
/// one, and the dimension laid on a curve no dimension holds yet.
pub(super) struct SizeAsk<'a> {
    /// The field.
    pub(super) field: &'a FieldKey,
    /// The "ref." of its row.
    pub(super) reference: Option<&'a SwitchKey>,
    /// The dimension laid when none holds the size.
    pub(super) lays: Option<ConstraintKind>,
}

/// The request of a size a dimension keeps: the value of the dimension the box edits set and its "ref." switched, or,
/// on a curve no dimension holds yet, a new dimension of `lays` at the value typed - a reference when its "ref." is on,
/// laid at the value as it stands. Waits at the field while nothing of it is asked.
pub(super) fn dimension_size(spec: &ToolSpec, state: &ToolState, read: &ToolRead<'_>, ask: SizeAsk<'_>) -> Draft {
    let field = ask.field;
    steps_draft(size_steps(spec, state, read, ask), field)
}

/// The steps of a size a dimension keeps, as [`dimension_size`] lays them: none while nothing of it is asked.
pub(super) fn size_steps(spec: &ToolSpec, state: &ToolState, read: &ToolRead<'_>, ask: SizeAsk<'_>) -> Vec<BatchStep> {
    let field = ask.field;
    let mode = ask.reference.map_or(DimMode::Driving, |switch| mode_of(state, switch));
    let mut steps = Vec::new();
    if let Some(held) = held_dimension(spec, state, read, field) {
        if mode == DimMode::Driving
            && let Some(set) = set_step(spec, state, read, field)
        {
            steps.push(set);
        }
        if ask.reference.is_some() && held.mode != mode {
            let switched = SetDimMode { sketch: held.at.sketch, constraint: held.at.constraint, mode };
            steps.push(step(field, OpRequest::Sketch(SketchOp::SetDriven(switched))));
        }
    } else if (touched(state, field) || mode == DimMode::Driven)
        && let Some(input) = state.input(field)
        && let Some(kind) = ask.lays
        && let Some(sketch) = read.sketch
    {
        steps.push(step(field, new_dimension(sketch, kind, input.clone(), mode)));
    }
    steps
}

/// A dimension that keeps the value of a field of the record a box edits, and the mode it stands in.
pub(super) struct HeldDimension {
    /// The dimension.
    pub(super) at: DimensionValue,
    /// Driving, or a reference.
    pub(super) mode: DimMode,
}

/// The dimension that keeps the value of `field` of the record the box edits, when one does: the one rule of the
/// operations from a record and a field to the key of its value.
pub(super) fn held_dimension(
    spec: &ToolSpec,
    state: &ToolState,
    read: &ToolRead<'_>,
    field: &FieldKey,
) -> Option<HeldDimension> {
    let op = spec.field(field)?.value.op()?;
    let ValueKey::Dimension(at) = usual::value_key(op, &state.editing, &read.doc)? else { return None };
    let mode = read.doc.sketch(at.sketch)?.constraints.get(at.constraint)?.dimension.as_ref()?.mode;
    Some(HeldDimension { at, mode })
}

/// Whether the size is asked for: typed, switched to a reference, or switched back from the reference it is held
/// by - what makes Enter lay it.
pub(super) fn asked(size: &Referable, spec: &ToolSpec, state: &ToolState, read: &ToolRead<'_>) -> bool {
    let mode = size.mode(state);
    touched(state, &size.field)
        || mode == DimMode::Driven
        || held_dimension(spec, state, read, &size.field).is_some_and(|held| held.mode != mode)
}

/// A size of a figure and the row that asks for it.
pub(super) struct SizeOf<'a> {
    /// Which size of the figure.
    pub(super) size: SketchSize,
    /// Its row.
    pub(super) referable: &'a Referable,
}

/// The sizes of `sizes` whose "ref." is on: laid as references.
pub(super) fn references_of(state: &ToolState, sizes: &[SizeOf<'_>]) -> Vec<SketchSize> {
    sizes.iter().filter(|of| of.referable.mode(state) == DimMode::Driven).map(|of| of.size).collect()
}

/// The "ref." switch of each size `sizes` set as it stands, on a box opened: on for a reference - a dimension that
/// holds it as one, or a value its item keeps standing as one ([`usual::value_mode`], [`qymcad_doc::reads_geometry`]) -
/// off otherwise.
pub(super) fn read_references(spec: &ToolSpec, read: &ToolRead<'_>, state: &mut ToolState, sizes: &[&Referable]) {
    for size in sizes {
        if size.read_item(spec, read, state).is_some() {
            continue;
        }
        let mode = held_dimension(spec, state, read, &size.field).map_or(DimMode::Driving, |held| held.mode);
        state.switches.insert(size.switch.clone(), lit_of(mode));
    }
}

/// THE STEPS OF A VALUE ITS ITEM KEEPS, with its "ref.": the value set as typed while it drives; made a reference,
/// a place the geometry measures emptied (the name kept), so it reads what the points measure, and a number no
/// point measures held at the number it stands at; made driving again, the number the box shows written; nothing
/// while it stays a reference, its field locked. Nothing for a field of no item value.
pub(super) fn item_steps(size: &Referable, spec: &ToolSpec, state: &ToolState, read: &ToolRead<'_>) -> Vec<BatchStep> {
    let Some(at) = item_of(spec, state, read, &size.field) else { return Vec::new() };
    let mode = size.mode(state);
    let changed = mode != usual::value_mode(read, &ValueKey::SketchItem(at));
    let mut steps = Vec::new();
    match mode {
        DimMode::Driving if changed => {
            steps.extend(set_stored(spec, state, read, &size.field).map(|request| step(&size.field, request)));
        }
        DimMode::Driving => steps.extend(set_step(spec, state, read, &size.field)),
        // a number no point measures, its field locked at the number it stands at when "ref." was switched on
        // ([`Referable::lock`]), is written as that number, its formula let go
        DimMode::Driven if changed && !qymcad_doc::reads_geometry(&ValueKey::SketchItem(at)) => {
            steps.extend(set_stored(spec, state, read, &size.field).map(|request| step(&size.field, request)));
        }
        // emptied, the name kept; a place already empty is made a reference by the name typed for it alone
        DimMode::Driven if changed => {
            let key = ValueKey::SketchItem(at);
            if qymcad_doc::stored_value(&read.doc, &key).is_some() {
                steps.push(step(&size.field, OpRequest::Value(ValueOp::ClearValue(key))));
            } else if let Some(name) = usual::inputs(spec, state).ok().and_then(|inputs| inputs.name(&size.field)) {
                steps.push(step(&size.field, OpRequest::Value(ValueOp::NameValue(GiveName { key, name }))));
            }
        }
        DimMode::Driven => {}
    }
    steps
}

/// The dimension of the sketch that holds the length of a line: a distance between its two ends, either way round,
/// measured along it.
pub(super) fn length_dimension(sketch: &SketchRec, line: LinePoints) -> Option<Id<ConstraintRec>> {
    let ends = |first: Id<SketchPointRec>, second: Id<SketchPointRec>| {
        (first == line.start && second == line.end) || (first == line.end && second == line.start)
    };
    sketch
        .constraints
        .iter()
        .filter(|c| c.dimension.is_some())
        .find(|c| {
            matches!(c.kind, ConstraintKind::Distance { first, second, axis: DistanceAxis::Aligned } if ends(first, second))
        })
        .map(|c| c.id)
}
