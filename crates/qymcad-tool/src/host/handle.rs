//! A handle dragged: the fields it drives moved by the drag, by the law its spec names ([`crate::Drives`]). The one
//! job owned here: a drag of a handle is put into the fields here and nowhere else, so a tool never keeps a drag of its
//! own and a drag and a typed value meet in one field.
//!
//! A drag of one field counts from where the field stood when the handle was taken: the amount dragged so far is kept
//! unsnapped and, for a handle that snaps ([`crate::HandleSnap::Stepped`]), laid snapped to the steps of the grid or
//! of a turn while the snap of the tool's workbench is on ([`crate::ToolRead::drag_snap`],
//! [`qymcad_ops::DragSnap::amount`]), as the old gizmos snapped the accumulated drag; snapping each small move instead
//! would round every one of them away. A field changed otherwise while the handle is held (a number typed) starts the
//! drag again from what it holds.

use std::num::FpCategory;
use std::sync::Arc;

use qymcad_doc::{RelationMotion, ValueInput};
use qymcad_math::{Angle, Rotation3, Vec3, XyzTurns};
use qymcad_ops::DragSnap;

use super::step::unknown;
use super::{HandleMove, HeldTool, HostEffect, HostView, ToolHost, refresh};
use crate::{
    DirectionFields, Drives, FieldEntry, FieldInput, FieldKey, FieldOrigin, FieldValue, HandleItem, HandleKey,
    HandleKind, HandleSnap, ItemField, Lit, NameEntry, SidedField, SwitchKey, TurnFields,
};

/// A drag of a handle that drives one field, while the handle is held: where the field stood when it was taken, the
/// amount dragged since, unsnapped, and what the drag last laid in the field. Dropped when the handle is let go.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct HandleDrag {
    /// The handle.
    pub(super) handle: HandleKey,
    /// The value of its slot it stands for: arrows of one key laid at every value are dragged apart.
    item: HandleItem,
    /// What the field held when the handle was taken.
    start: FieldInput,
    /// The amount dragged since, mm or deg, as the pointer moved it; for a sided length counted along the side the
    /// switch stood at when the handle was taken.
    raw: f64,
    /// What the drag last laid in the field: a field holding anything else was changed otherwise, and the drag starts
    /// again from it.
    laid: FieldInput,
    /// Where the side switch of a sided length stood when the handle was taken ([`Drives::Sided`]); off for a field
    /// with no side.
    side: Lit,
    /// The rotation the three turns held when a ring of them was taken ([`Drives::Turn`]); none for any other drag.
    turn: Option<Rotation3>,
}

impl HandleDrag {
    /// The handle held and the value it stands for.
    pub(super) fn held(&self) -> super::DraggedHandle<'_> {
        super::DraggedHandle { handle: &self.handle, item: self.item }
    }

    /// Whether this drag is of the handle `moved` moves, at the same value, and the field still holds `laid`.
    fn goes_on(&self, moved: &HandleMove, laid: &FieldInput) -> bool {
        self.handle == moved.handle && self.item == moved.item && self.laid == *laid
    }
}

/// The least length a drag of a sided arrow lays: the old program's arrow of an extrusion held 0.1 mm at least
/// (`drag_cmd_arrow`), so a drag onto the base never lays a length of zero the extrusion refuses.
const LEAST_SIDED_LENGTH: f64 = 0.1;

/// How a field moves under a drag: the snap, whether the handle drags a length or an angle, and how the number written
/// is rounded.
#[derive(Clone, Copy)]
struct Law {
    snap: DragSnap,
    motion: RelationMotion,
    shown: Shown,
}

/// How a number dragged into a field is laid: rounded to the decimals the person reads its quantity with
/// ([`qymcad_value::shown_value`]), so the field reads the number it holds, and held within the field's range - a
/// share dragged past the start of its edge stops at 0; as it is for a field of no known value.
#[derive(Clone, Copy)]
struct Shown {
    numbers: qymcad_value::NumberStyle,
    spec: Option<qymcad_value::ValueSpec>,
}

impl Shown {
    /// `value` as the field shows it, within its range.
    fn of(self, value: f64) -> f64 {
        self.spec.map_or(value, |spec| spec.held(self.rounded(value)))
    }

    /// The quantity the field is shown in, which its text is written in.
    fn quantity(self) -> Option<qymcad_value::Quantity> {
        self.spec.map(|spec| spec.quantity)
    }

    /// `amount` rounded as the field shows a number, not held to its range: a term added to a formula.
    fn rounded(self, amount: f64) -> f64 {
        self.spec.map_or(amount, |spec| qymcad_value::shown_value(&self.numbers, spec.quantity, amount))
    }
}

/// What a drag did to the fields.
enum Dragged {
    /// They moved.
    Moved,
    /// Nothing moved: a field that does not read, a handle not laid.
    Still,
    /// The spec names a field it does not declare.
    Unknown(FieldKey),
}

/// A handle dragged: the fields it drives moved, the stage worked out again.
pub(super) fn moved(host: &mut ToolHost, moved: &HandleMove, view: &HostView<'_>) -> Vec<HostEffect> {
    let Some(held) = host.held.as_mut() else {
        return Vec::new();
    };
    let tool = Arc::clone(&held.tool);
    let Some(handle) = tool.spec().handle(&moved.handle) else {
        return unknown(held, moved.handle.as_str());
    };
    let motion = match handle.kind {
        // a ball drags nothing: no move of it reaches here, and a travel holds nothing it could break
        HandleKind::Arrow | HandleKind::Dot => RelationMotion::Travel,
        HandleKind::Ring => RelationMotion::Turn,
    };
    let snap = match handle.snap {
        HandleSnap::Stepped => view.read().handle_snap(&tool.spec().id.bench, moved.held),
        HandleSnap::Free => DragSnap::Free,
    };
    let numbers = view.read().settings.numbers;
    let shown_as = |field: &FieldKey| Shown { numbers, spec: super::step::value_spec_of(held, field, view) };
    let dragged = match &handle.drives {
        Drives::Field(field) => {
            let law = Law { snap, motion, shown: shown_as(field) };
            by_amount(held, field, moved, law)
        }
        Drives::EachItem(field) => {
            let law = Law { snap, motion, shown: shown_as(field) };
            each_item(held, field, moved, law)
        }
        Drives::Direction(direction) => turned(held, moved, direction, view),
        Drives::Turn(turn) => {
            let law = Law { snap, motion, shown: shown_as(&turn.about_field()) };
            turned_about(held, TurnDrag { moved, turn, law }, view)
        }
        Drives::Sided(sided) => {
            let shown = shown_as(&sided.field);
            sided_by(held, sided, Sliding { moved, shown }, view)
        }
        // an arrow clicked to flip its edge: a drag moves nothing
        Drives::FlipsLeg | Drives::Clicked => Dragged::Still,
    };
    match dragged {
        Dragged::Moved => refresh::refresh(host, view),
        Dragged::Still => Vec::new(),
        Dragged::Unknown(field) => unknown(held, field.as_str()),
    }
}

/// One field moved by the amount dragged since the handle was taken, snapped by the law; a formula stays a formula.
fn by_amount(held: &mut HeldTool, field: &FieldKey, moved: &HandleMove, law: Law) -> Dragged {
    let Some(entry) = held.state.fields.get_mut(field) else {
        return Dragged::Unknown(field.clone());
    };
    entry_by_amount(&mut held.dragging, entry, moved, law)
}

/// The number of the value of a field given per item the handle stands for moved by the amount dragged: the item
/// opens at the number of the field where it holds none of its own; the first value, or a handle of no value, moves the
/// field itself.
fn each_item(held: &mut HeldTool, field: &FieldKey, moved: &HandleMove, law: Law) -> Dragged {
    let HandleItem::Item { at: value } = moved.item else {
        return by_amount(held, field, moved, law);
    };
    let Some(FieldValue::PerItem(per)) = held.tool.spec().field(field).map(|spec| spec.value.clone()) else {
        return Dragged::Unknown(field.clone());
    };
    // a field given per set: the arrow of a value moves the number of its set
    let at = held.state.item_number(&per.slot, per.grouping, value);
    if at == 0 {
        return by_amount(held, field, moved, law);
    }
    let Some(own) = held.state.fields.get(field).cloned() else {
        return Dragged::Unknown(field.clone());
    };
    // the item's own number opens at the field's, without the field's name: a name is the field's own
    let entry = held.state.per_item.entry(ItemField { field: field.clone(), item: at }).or_insert_with(|| {
        own.input.value().map_or_else(
            || own.clone(),
            |input| FieldEntry::of_input_shown(input, FieldOrigin::Dragged, law.shown.quantity()),
        )
    });
    entry_by_amount(&mut held.dragging, entry, moved, law)
}

/// `entry` moved by the amount dragged since the handle was taken, snapped by the law; a formula stays a formula.
fn entry_by_amount(dragging: &mut Option<HandleDrag>, entry: &mut FieldEntry, moved: &HandleMove, law: Law) -> Dragged {
    let mut drag = dragging.take().filter(|drag| drag.goes_on(moved, &entry.input)).unwrap_or_else(|| HandleDrag {
        handle: moved.handle.clone(),
        item: moved.item,
        start: entry.input.clone(),
        raw: 0.0,
        laid: entry.input.clone(),
        side: Lit::Off,
        turn: None,
    });
    drag.raw += moved.by;
    let by = law.snap.amount(drag.raw, law.motion);
    let moved_input = match &drag.start {
        FieldInput::Parsed(input) if by.classify() == FpCategory::Zero => Some(input.clone()),
        FieldInput::Parsed(input) => plus(input, by, law.shown),
        FieldInput::Empty => Some(ValueInput::Literal(law.shown.of(by))),
        FieldInput::Unreadable(_) | FieldInput::Words => None,
    };
    let Some(input) = moved_input else {
        *dragging = Some(drag);
        return Dragged::Still;
    };
    let name = entry.name.clone();
    *entry = FieldEntry::of_input_shown(&input, FieldOrigin::Dragged, law.shown.quantity()).named(name);
    drag.laid = entry.input.clone();
    *dragging = Some(drag);
    Dragged::Moved
}

/// A sided length moved by the amount dragged: counted from the base along the side the switch stood at when the arrow
/// was taken, the switch turned while the count stands behind the base and the field holding its distance from the
/// base, as the old program's arrow of an extrusion did (`drag_cmd_arrow`: `set_flip(t < 0)`, the length `|t|`). The
/// arrow points to the side in force, so a move of it after the turn counts the other way.
fn sided_by(held: &mut HeldTool, sided: &SidedField, sliding: Sliding<'_>, view: &HostView<'_>) -> Dragged {
    let Sliding { moved, shown } = sliding;
    let Some(entry) = held.state.entry(&sided.field) else {
        return Dragged::Unknown(sided.field.clone());
    };
    let input = entry.input.clone();
    let name = entry.name.clone();
    let now = side_of(held, &sided.side);
    let mut drag = match held.dragging.take().filter(|drag| drag.goes_on(moved, &input)) {
        Some(drag) => drag,
        None => HandleDrag {
            handle: moved.handle.clone(),
            item: moved.item,
            start: input,
            raw: 0.0,
            laid: FieldInput::Empty,
            side: now,
            turn: None,
        },
    };
    let read = view.read();
    let Some(Ok(from)) = drag.start.value().map(|start| read.number(start)) else {
        held.dragging = Some(drag);
        return Dragged::Still;
    };
    drag.raw += if now == drag.side { moved.by } else { -moved.by };
    let along = from + drag.raw;
    let side = if along < 0.0 { other(drag.side) } else { drag.side };
    let length = shown.of(along.abs()).max(LEAST_SIDED_LENGTH);
    let entry = FieldEntry::of_input(&ValueInput::Literal(length), FieldOrigin::Dragged).named(name);
    drag.laid = entry.input.clone();
    held.state.fields.insert(sided.field.clone(), entry);
    if side != now {
        held.state.switches.insert(sided.side.clone(), side);
    }
    held.dragging = Some(drag);
    Dragged::Moved
}

/// A move of a sided arrow and how the length it writes is rounded.
#[derive(Clone, Copy)]
struct Sliding<'a> {
    moved: &'a HandleMove,
    shown: Shown,
}

/// Where a switch of the tool in hand stands as the bar shows it: as the person set it, else as the tool worked it
/// out, else its spec's default ([`super::ToolView::lit`]).
pub(super) fn side_of(held: &HeldTool, switch: &SwitchKey) -> Lit {
    let standing = crate::Standing { spec: held.tool.spec(), state: &held.state, derived: &held.derived };
    crate::switch_lit(standing, switch)
}

/// The other side.
fn other(side: Lit) -> Lit {
    match side {
        Lit::On => Lit::Off,
        Lit::Off => Lit::On,
    }
}

/// An input moved by `by`, rounded as the field shows it: a number by addition, a formula by a term added to it
/// ([`qymcad_value::Formula::plus_literal`]), so the names it reads stay.
fn plus(input: &ValueInput, by: f64, shown: Shown) -> Option<ValueInput> {
    match input {
        ValueInput::Literal(number) => Some(ValueInput::Literal(shown.of(number + by))),
        ValueInput::Formula(_) => match input.plus(shown.rounded(by))? {
            // a formula that folds into a number is that number, rounded as the field shows it
            ValueInput::Formula(moved) => Some(
                moved.as_literal().map_or(ValueInput::Formula(moved), |number| ValueInput::Literal(shown.of(number))),
            ),
            literal @ ValueInput::Literal(_) => Some(literal),
        },
    }
}

/// The direction three fields hold turned about the ring's axis, where the tool laid the ring, by the angle dragged
/// (deg); the turned numbers written back, the names kept. Nothing moves while a field does not read as a number or
/// the ring is not laid. The components of a direction are written as turned, not rounded: each turn starts from the
/// numbers written, and a vector rounded every frame would drift off its length.
fn turned(held: &mut HeldTool, moved: &HandleMove, direction: &DirectionFields, view: &HostView<'_>) -> Dragged {
    let Some(axis) = held.derived.handles.iter().find(|place| place.handle == moved.handle).map(|place| place.dir)
    else {
        return Dragged::Still;
    };
    let numbers = match three_numbers(held, [&direction.x, &direction.y, &direction.z], view) {
        Ok(numbers) => numbers,
        Err(not) => return not,
    };
    let turn = Rotation3::about(axis, Angle::degrees(moved.by)).apply(numbers);
    let mut write = |field: &FieldKey, number: f64| {
        let name = held.state.entry(field).map_or(NameEntry::None, |e| e.name.clone());
        let entry = FieldEntry::of_input(&ValueInput::Literal(number), FieldOrigin::Dragged).named(name);
        held.state.fields.insert(field.clone(), entry);
    };
    write(&direction.x, turn.x);
    write(&direction.y, turn.y);
    write(&direction.z, turn.z);
    // the ring is held until it is let go: the drag keeps no amount, the numbers it laid are the next start
    held.dragging = Some(HandleDrag {
        handle: moved.handle.clone(),
        item: moved.item,
        start: FieldInput::Empty,
        raw: 0.0,
        laid: FieldInput::Empty,
        side: Lit::Off,
        turn: None,
    });
    Dragged::Moved
}

/// A ring of the three turns of a placement dragged: the move, the fields and the law of the angle.
#[derive(Clone, Copy)]
struct TurnDrag<'a> {
    moved: &'a HandleMove,
    turn: &'a TurnFields,
    law: Law,
}

/// THE THREE TURNS OF A PLACEMENT TURNED ABOUT THE RING'S AXIS: the rotation they held when the ring was taken, turned
/// about that axis of the frame the rings stand in by the angle dragged since, snapped by the law; its three turns
/// written back rounded as the fields show them, the names kept. Each frame starts from the rotation of the take, so
/// rounding never drifts. Nothing moves while a field does not read as a number.
fn turned_about(held: &mut HeldTool, drag: TurnDrag<'_>, view: &HostView<'_>) -> Dragged {
    let TurnDrag { moved, turn, law } = drag;
    let degrees = match three_numbers(held, [&turn.x, &turn.y, &turn.z], view) {
        Ok(degrees) => degrees,
        Err(not) => return not,
    };
    let about = turn.about_field();
    let laid = held.state.entry(&about).map_or(FieldInput::Empty, |entry| entry.input.clone());
    let mut taken = held.dragging.take().filter(|taken| taken.goes_on(moved, &laid)).unwrap_or_else(|| HandleDrag {
        handle: moved.handle.clone(),
        item: moved.item,
        start: laid.clone(),
        raw: 0.0,
        laid: laid.clone(),
        side: Lit::Off,
        turn: None,
    });
    let start = *taken.turn.get_or_insert_with(|| {
        let at = |deg: f64| Angle::degrees(deg);
        Rotation3::from_turns(XyzTurns { x: at(degrees.x), y: at(degrees.y), z: at(degrees.z) })
    });
    taken.raw += moved.by;
    let angle = law.snap.amount(taken.raw, law.motion);
    let now = Rotation3::about(turn.about.unit(), Angle::degrees(angle)).after(start).turns();
    let mut write = |field: &FieldKey, number: Angle| {
        let name = held.state.entry(field).map_or(NameEntry::None, |e| e.name.clone());
        let input = ValueInput::Literal(law.shown.of(number.to_degrees()));
        let entry = FieldEntry::of_input_shown(&input, FieldOrigin::Dragged, law.shown.quantity()).named(name);
        held.state.fields.insert(field.clone(), entry);
    };
    write(&turn.x, now.x);
    write(&turn.y, now.y);
    write(&turn.z, now.z);
    taken.laid = held.state.entry(&about).map_or(FieldInput::Empty, |entry| entry.input.clone());
    held.dragging = Some(taken);
    Dragged::Moved
}

/// THE THREE NUMBERS THREE FIELDS HOLD, read as numbers (a formula evaluated over the document's names), as a vector:
/// the numbers of a direction, the turns of a placement. `Err` with what the drag then did: a field the spec does not
/// declare, or nothing moved while a field does not read as a number.
fn three_numbers(held: &HeldTool, fields: [&FieldKey; 3], view: &HostView<'_>) -> Result<Vec3, Dragged> {
    let read = view.read();
    let mut numbers = Vec::new();
    for field in fields {
        let Some(entry) = held.state.entry(field) else {
            return Err(Dragged::Unknown(field.clone()));
        };
        match entry.input.value().map(|input| read.number(input)) {
            Some(Ok(number)) => numbers.push(number),
            Some(Err(_)) | None => return Err(Dragged::Still),
        }
    }
    let [x, y, z] = numbers[..] else {
        return Err(Dragged::Still);
    };
    Ok(Vec3 { x, y, z })
}
