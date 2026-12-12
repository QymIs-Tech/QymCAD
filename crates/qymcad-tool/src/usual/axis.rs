//! AN AXIS TAKEN OFF A BODY BY THE SLOT OF AN AXIS: an edge, a round face, or two vertices clicked one after the
//! other, read as the axis a record keeps ([`AxisOnBody`]), and given back to the slot when the record is reopened. The
//! one reading of every tool that turns about an axis picked on a body - a revolve, a circular pattern of bodies, a
//! circular pattern of components - so each takes the same picks the same way.

use qymcad_doc::{AxisOnBody, BodyAxis, BodyRef, ItemRef, NameId, RefusalPlace, TopoKind, TopoRef, VertexPair};
use qymcad_phrase::{Phrase, key};
use qymcad_pick::AxisRef;
use qymcad_select::{Picked, SubRef};

use crate::{HitAnswer, SlotFill, SlotKey, SlotValue, ToolRead, ToolState};

/// The values of an axis slot that give back an axis read off a body as a record holds it ([`AxisOnBody`]): an edge or
/// a round face as the axis it gives, two vertices in their order, each on the body the record names, so a reopened
/// pick comes back on that body with nothing built. A reference by description holds no picked name and gives nothing
/// to put back; the slot then waits for a new pick.
#[must_use]
pub fn axis_values(on: &AxisOnBody) -> Vec<SlotValue> {
    let body = on.body;
    let names = |reference: &TopoRef| -> Vec<NameId> { reference.query.picked().iter().map(|p| p.name).collect() };
    match &on.axis {
        BodyAxis::Edge(edge) => {
            names(edge).into_iter().map(|name| SlotValue::Axis(AxisRef::Edge(SubRef::edge(body, name)))).collect()
        }
        BodyAxis::Face(face) => {
            names(face).into_iter().map(|name| SlotValue::Axis(AxisRef::FaceAxis(SubRef::face(body, name)))).collect()
        }
        BodyAxis::Vertices(pair) => names(&pair.from)
            .into_iter()
            .chain(names(&pair.to))
            .map(|name| SlotValue::Item(Picked { item: ItemRef::Body(body), sub: Some(SubRef::vertex(body, name)) }))
            .collect(),
    }
}

/// What the picks of an axis slot read as an axis taken off a body: along an edge, along a round face, or through two
/// vertices from the first to the second; with one vertex held the axis waits for the second.
#[derive(Clone, Debug, PartialEq)]
pub enum AxisRead {
    /// An axis of a body, with the body it was picked on.
    Body(AxisOnBody),
    /// One vertex held: the second is wanted.
    Waits,
    /// The slot holds nothing of a body.
    Nothing,
}

/// WHAT THE SLOT OF AN AXIS HOLDS, read once for every tool that turns about an axis picked: a datum axis, a line of
/// a sketch, an axis off a body ([`body_axis`]), one vertex waiting for the second, or nothing picked.
#[derive(Clone, Debug, PartialEq)]
pub enum PickedAxis {
    /// A datum axis.
    Datum(qymcad_doc::Id<qymcad_doc::AxisRec>),
    /// A line of a sketch.
    Line(qymcad_doc::Id<qymcad_doc::EntityRec>),
    /// An axis of a body, with the body it was picked on.
    Body(AxisOnBody),
    /// One vertex held: the second is wanted.
    Waits,
    /// Nothing picked.
    Nothing,
}

/// What the values of the slot of an axis give ([`PickedAxis`]): a datum axis first, then a line of a sketch, then an
/// axis off a body.
#[must_use]
pub fn picked_axis(values: &[SlotValue], read: &ToolRead<'_>) -> PickedAxis {
    if let Some(axis) = values.iter().find_map(SlotValue::datum_axis) {
        return PickedAxis::Datum(axis);
    }
    if let Some(line) = values.iter().find_map(SlotValue::sketch_curve) {
        return PickedAxis::Line(line);
    }
    match body_axis(values, read) {
        AxisRead::Body(on) => PickedAxis::Body(on),
        AxisRead::Waits => PickedAxis::Waits,
        AxisRead::Nothing => PickedAxis::Nothing,
    }
}

/// The element of a body a slot value names: a face, an edge or a vertex picked, an edge or a round face picked as an
/// axis, a point of space that lay on one.
fn element_of(value: &SlotValue) -> Option<SubRef> {
    value.stands_on().and_then(|picked| picked.sub)
}

/// THE VALUES OF THE SLOT OF AN AXIS THAT GIVE BACK A LINE OF A SKETCH a record keeps, as a reopened tool holds it: the
/// line's record, picked whole, while its sketch still draws it as a line ([`qymcad_doc::SketchRec::line_axis`]);
/// none for a line deleted or drawn as another curve since, so the axis is picked again. Reported behaviour: a
/// feature whose sketch was drawn again kept the lost part taken.
#[must_use]
pub fn line_value(doc: qymcad_doc::DocView<'_>, line: qymcad_doc::Id<qymcad_doc::EntityRec>) -> Vec<SlotValue> {
    let id = qymcad_doc::AnyId::Entity(line);
    let drawn = doc
        .sketch_of(id)
        .and_then(|sketch| doc.sketch(sketch))
        .and_then(|sketch| sketch.line_axis(line, qymcad_math::Frame3::WORLD))
        .is_some();
    if drawn { vec![SlotValue::Item(Picked::whole(ItemRef::Record(id)))] } else { Vec::new() }
}

/// The reference of one element of `body` picked, with where it stood ([`qymcad_ops::seen_face`]).
fn seen(read: &ToolRead<'_>, body: BodyRef, sub: SubRef) -> TopoRef {
    qymcad_ops::seen_face(read.doc, read.facts, body, sub.name())
}

/// The axis the values of an axis slot give off a body ([`AxisRead`]).
#[must_use]
pub fn body_axis(values: &[SlotValue], read: &ToolRead<'_>) -> AxisRead {
    let elements: Vec<SubRef> = values.iter().filter_map(element_of).collect();
    // an axis is taken off a body of the CAD: an element of what a workbench lays gives none
    let Some(first) = elements.first().copied() else { return AxisRead::Nothing };
    let Some(body) = first.body() else { return AxisRead::Nothing };
    let axis = match first.kind() {
        TopoKind::Edge => BodyAxis::Edge(seen(read, body, first)),
        TopoKind::Face => BodyAxis::Face(seen(read, body, first)),
        TopoKind::Vertex => match elements.get(1) {
            Some(second) => {
                BodyAxis::Vertices(VertexPair { from: seen(read, body, first), to: seen(read, body, *second) })
            }
            None => return AxisRead::Waits,
        },
    };
    AxisRead::Body(AxisOnBody { body, axis })
}

/// THE REFUSAL OF A VALUE FOR THE SLOT OF AN AXIS: a curve of a sketch that stands as no line
/// ([`qymcad_ops::seen_line`]) - an arc or a circle - is no axis (`axis-not-a-line`). The one rule of the click
/// ([`axis_hit`]) and of what was selected before the tool ([`axis_start`]); `None` for a value it takes.
#[must_use]
pub fn axis_value_refused(value: &SlotValue, read: &ToolRead<'_>) -> Option<qymcad_doc::Refusal> {
    let line = value.sketch_curve()?;
    qymcad_ops::seen_line(read.doc, read.facts, line)
        .is_none()
        .then(|| qymcad_doc::Refusal::said(Phrase::new(key!("axis-not-a-line")), RefusalPlace::Whole))
}

/// THE SLOT OF AN AXIS OF A FRESH TAKE with what was selected before the tool let go where a click on it would be
/// refused - as an axis ([`axis_value_refused`]) or by `also`, the tool's own rule (an element of another part) - so a
/// selection never takes in what a click refuses. Reported behaviour: an arc selected before the revolution stood as
/// its axis, past the refusal of the click.
#[must_use]
pub fn axis_start(
    mut state: ToolState,
    slot: &SlotKey,
    read: &ToolRead<'_>,
    also: &dyn Fn(&SlotValue) -> Option<qymcad_doc::Refusal>,
) -> ToolState {
    let kept: Vec<SlotValue> = state
        .values(slot)
        .iter()
        .copied()
        .filter(|value| axis_value_refused(value, read).is_none() && also(value).is_none())
        .collect();
    state.slots.insert(slot.clone(), SlotFill::of(kept));
    state
}

/// A pick put into an axis slot that takes an axis off a body: a curve of a sketch is an axis only where it is a line
/// standing somewhere ([`qymcad_ops::seen_line`]) - an arc or a circle is refused at the click (`axis-not-a-line`), for
/// every tool with an axis; a second vertex picked after one joins it, so two vertices make the axis through them, and
/// the same vertex twice is refused (`msg-points-coincide`); any other pick stands alone in the slot. `answer` is the
/// usual answer to the pick ([`crate::usual::fill_by_wants`]); an answer into another slot is given back as it is.
#[must_use]
pub fn axis_hit(state: &ToolState, slot: &SlotKey, answer: HitAnswer, read: &ToolRead<'_>) -> HitAnswer {
    let (HitAnswer::Fill(put) | HitAnswer::Toggle(put)) = &answer else { return answer };
    if put.slot != *slot {
        return answer;
    }
    if let Some(refusal) = axis_value_refused(&put.value, read) {
        return HitAnswer::Refuse(refusal);
    }
    let vertex = |value: &SlotValue| element_of(value).filter(|sub| sub.kind() == TopoKind::Vertex);
    let values = match state.values(slot) {
        [one] if vertex(one).is_some() && vertex(&put.value).is_some() => {
            if vertex(one) == vertex(&put.value) {
                let refusal = qymcad_doc::Refusal::said(Phrase::new(key!("msg-points-coincide")), RefusalPlace::Whole);
                return HitAnswer::Refuse(refusal);
            }
            vec![*one, put.value]
        }
        _ => vec![put.value],
    };
    let mut next = state.clone();
    next.slots.insert(slot.clone(), SlotFill::of(values));
    HitAnswer::Replace(Box::new(next))
}
