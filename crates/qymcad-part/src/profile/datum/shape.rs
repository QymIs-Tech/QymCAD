//! What a datum tool's inputs make and what a datum reopened gives back: the shape of a plane, an axis or a point as
//! the one request of the operations makes and changes it ([`DatumShape`]), the judge of the geometry picked for it to
//! stand on, and the slots, modes and fields read back from its record. The one job owned here: a datum's shape and
//! its tool's state are each other's image, so Enter on a datum reopened unchanged applies what it holds.

use qymcad_doc::{
    AnyId, Axis3, AxisDef, BodyRef, ComponentKind, DatumBody, FeatureKind, ItemRef, NodePlace, OffsetBase, PlaneDef,
    PlaneOffset, PlaneShift, PlaneTilt, PointDef, Refusal, RefusalPlace, TopoKind, TopoRef, Value, XyzValues,
};
use qymcad_math::Point3;
use qymcad_ops::{
    ChangeDatum, DatumBase, DatumOn, DatumShape, FeatureOp, NewDatum, OpRequest, PlaneShape, datum_base_refusal,
};
use qymcad_phrase::{Phrase, key};
use qymcad_pick::{AxisRef, Hit, PlaneRef};
use qymcad_select::{Picked, SubRef};
use qymcad_tool::{
    Draft, DraftRefusal, Editing, FieldKey, HitAnswer, InputRef, Pick, Product, ReopenTarget, SlotFill, SlotKey,
    SlotValue, ToolRead, ToolSpec, ToolState, Wanted, usual,
};

use super::super::frame::refused;
use super::{Datum, Hooked, Keys, Xyz};
use crate::common::{Element, bare, element_of, part_of, part_worked, picked_names, seen_ref};

/// What the datum tool does with a pick: the usual rule, then the judge of what was picked. A datum axis is no edge or
/// face an axis is laid along; a datum point picked twice makes no axis (`msg-points-coincide`), and with two held a
/// third starts the pair again; an element of another
/// part than the one worked in is refused, as the datum is read on the body of its own part; a face that is not flat
/// for a plane, an edge that is not straight or a face with no axis for an axis is refused at the pick by the door the
/// check of the datum asks ([`datum_base_refusal`]).
pub(super) fn hit(tool: &Hooked, spec: &ToolSpec, state: &ToolState, pick: &Pick, read: &ToolRead<'_>) -> HitAnswer {
    let keys = &tool.keys;
    if let Hit::Axis { axis: AxisRef::Datum(_) } = pick.on {
        return HitAnswer::Refuse(usual::pick_not_taken());
    }
    for slot in [&keys.base, &keys.reference] {
        if let Some(off) = crate::common::again_lets_go(spec, state, pick, slot) {
            return off;
        }
    }
    let answer = usual::fill_by_wants(spec, state, pick);
    let (HitAnswer::Fill(put) | HitAnswer::Toggle(put)) = &answer else { return answer };
    // two points held, the next click starts a new pair with it as its first
    if put.slot == keys.points && state.values(&keys.points).len() >= 2 {
        let mut next = state.clone();
        next.slots.insert(keys.points.clone(), SlotFill::of(vec![put.value]));
        return HitAnswer::Replace(Box::new(next));
    }
    if put.slot == keys.points && state.values(&keys.points).contains(&put.value) {
        return HitAnswer::Refuse(refused(key!("msg-points-coincide"), RefusalPlace::Whole));
    }
    let Some(element) = element_of(&put.value) else { return answer };
    let body = element.body;
    if put.slot == keys.vertex_numbers {
        return numbers_of_vertex(keys, state, vertex_at(read, &element));
    }
    // in an assembly a face, an edge or a vertex of any part placed in it; in a part, one of its own body
    let worked = part_worked(read);
    let stands = part_of(read, body).is_some_and(|part| match worked_kind(read) {
        Some(ComponentKind::Assembly) => read.doc.components().within(qymcad_doc::Nest { inner: part, outer: worked }),
        Some(ComponentKind::Part) | None => part == worked,
    });
    if !stands {
        return HitAnswer::Refuse(refused(key!("part-element-other-part"), RefusalPlace::Whole));
    }
    let on = match element.sub.kind() {
        TopoKind::Face if put.slot == keys.base => Some(DatumOn::PlaneFace),
        TopoKind::Face if put.slot == keys.reference => Some(DatumOn::AxisFace),
        TopoKind::Edge if put.slot == keys.reference => Some(DatumOn::AxisEdge),
        TopoKind::Face | TopoKind::Edge | TopoKind::Vertex => None,
    };
    let geometry = bare(element.sub.name());
    let judged = on.and_then(|on| datum_base_refusal(read.facts, DatumBase { on, body, geometry: &geometry }));
    judged.map_or(answer, HitAnswer::Refuse)
}

/// A vertex clicked for a point at coordinates: its X, Y and Z typed into the fields once, written to three decimals as
/// the released snap wrote them (`datum_point_snap`), the slot left empty; a vertex not built is refused as a miss.
fn numbers_of_vertex(keys: &Keys, state: &ToolState, at: Option<Point3>) -> HitAnswer {
    let Some(at) = at else {
        return HitAnswer::Refuse(refused(key!("vp-miss-vertex-or-xyz"), RefusalPlace::Whole));
    };
    let mut next = state.clone();
    for axis in Axis3::ALL {
        let field = keys.at.of(axis);
        let number = axis.of(at.to_vec());
        let name = next.entry(field).map_or(qymcad_tool::NameEntry::None, |entry| entry.name.clone());
        let input = qymcad_doc::ValueInput::Literal(number);
        let typed = qymcad_tool::FieldEntry::of_input(&input, qymcad_tool::FieldOrigin::Typed);
        next.fields.insert(field.clone(), typed.named(name));
    }
    next.memo = qymcad_tool::Memo::of(vec![super::NUMBERS_OF_VERTEX]);
    HitAnswer::Replace(Box::new(next))
}

/// The request of the datum the inputs make: the datum made at the bar of the part worked in, or the datum reopened
/// given its new shape.
pub(super) fn request(tool: &Hooked, spec: &ToolSpec, state: &ToolState, read: &ToolRead<'_>) -> Draft {
    let inputs = match usual::inputs(spec, state) {
        Ok(inputs) => inputs,
        Err(wanted) => return Draft::Waiting(wanted),
    };
    if let Some(refused) = no_direction(tool, state, read) {
        return Draft::Refused(refused);
    }
    let shaped = match tool.datum {
        Datum::Plane => plane(&tool.keys, inputs, read),
        Datum::Axis => axis(&tool.keys, inputs, read),
        Datum::Point => point(&tool.keys, inputs, read),
    };
    let shape = match shaped {
        Ok(shape) => shape,
        Err(wanted) => return Draft::Waiting(wanted),
    };
    let op = match state.editing {
        Editing::Node(node) => FeatureOp::ChangeDatum(Box::new(ChangeDatum { node, shape })),
        Editing::New
        | Editing::Joint(_)
        | Editing::Relation(_)
        | Editing::SketchItem(_)
        | Editing::CompPattern(_)
        | Editing::Connector(_)
        | Editing::Param(_)
        | Editing::Mate(_)
        | Editing::AddOn(_) => {
            FeatureOp::NewDatum(Box::new(NewDatum { shape, part: part_worked(read), place: NodePlace::AtBar }))
        }
    };
    Draft::Ready(Product::Operation(Box::new(OpRequest::Feature(op))))
}

/// An axis by hand whose three numbers of direction read zero, refused in the released words "The axis direction is
/// not set" (`apply_datum_cmd`: `msg-axis-not-set`, the sum of the three under 1e-9), at the last of the three; the
/// operation's own check refuses it too, in its words.
fn no_direction(tool: &Hooked, state: &ToolState, read: &ToolRead<'_>) -> Option<DraftRefusal> {
    let keys = &tool.keys;
    if tool.datum != Datum::Axis || state.choice(&keys.by) != Some(&keys.manual) {
        return None;
    }
    let along = |axis| usual::field_number(state, keys.dir.of(axis), read).map_or(0.0, f64::abs);
    let length: f64 = Axis3::ALL.into_iter().map(along).sum();
    (length < qymcad_math::tol::VALUE).then(|| DraftRefusal {
        refusal: refused(key!("msg-axis-not-set"), RefusalPlace::Whole),
        at: InputRef::Field(keys.dir.of(Axis3::Z).clone()),
    })
}

/// The value of a field as the record stores it.
fn value(inputs: usual::Inputs<'_>, field: &FieldKey) -> Value {
    inputs.value(field).unwrap_or_else(|| Value::literal(0.0))
}

/// The three values of fields along X, Y and Z.
fn values(inputs: usual::Inputs<'_>, numbers: &Xyz) -> XyzValues {
    XyzValues {
        x: value(inputs, &numbers.fields.x),
        y: value(inputs, &numbers.fields.y),
        z: value(inputs, &numbers.fields.z),
    }
}

/// The plane: offset from what the base slot holds, shifted along its axes, tilted and turned.
fn plane(keys: &Keys, inputs: usual::Inputs<'_>, read: &ToolRead<'_>) -> Result<DatumShape, Wanted> {
    let held = inputs.items(&keys.base).first().ok_or_else(|| Wanted::Slot(keys.base.clone()))?;
    let from = match held {
        SlotValue::Plane(PlaneRef::Base(base)) => OffsetBase::World(*base),
        SlotValue::Plane(PlaneRef::Datum(plane))
        | SlotValue::Item(Picked { item: ItemRef::Record(AnyId::Plane(plane)), sub: _ }) => OffsetBase::Plane(*plane),
        SlotValue::Item(_) | SlotValue::Axis(_) | SlotValue::Space(_) | SlotValue::Sheet(_) => {
            let face = element_of(held).filter(|e| e.sub.kind() == TopoKind::Face);
            OffsetBase::Face(seen_ref(read, face.ok_or_else(|| Wanted::Slot(keys.base.clone()))?))
        }
    };
    let face = element_of(held).filter(|e| e.sub.kind() == TopoKind::Face && matches!(from, OffsetBase::Face(_)));
    let offset = PlaneOffset {
        from,
        offset: value(inputs, &keys.offset),
        shift: PlaneShift { x: value(inputs, &keys.shift_x), y: value(inputs, &keys.shift_y) },
        tilt: PlaneTilt { about_x: value(inputs, &keys.tilt_x), about_y: value(inputs, &keys.tilt_y) },
        body: face.map_or(DatumBody::OfPart, |face| body_of(read, &face)),
    };
    Ok(DatumShape::Plane(PlaneShape { def: PlaneDef::Offset(Box::new(offset)), turn: value(inputs, &keys.turn) }))
}

/// The axis: along the edge or the round face picked, through the two datum points, or by hand.
fn axis(keys: &Keys, inputs: usual::Inputs<'_>, read: &ToolRead<'_>) -> Result<DatumShape, Wanted> {
    let chosen = inputs.choice(&keys.by);
    if chosen == Some(&keys.manual) {
        return Ok(DatumShape::Axis(AxisDef::Manual {
            origin: Box::new(values(inputs, &keys.at)),
            direction: Box::new(values(inputs, &keys.dir)),
        }));
    }
    if chosen == Some(&keys.two_points) {
        let [from, to] = inputs.items(&keys.points) else { return Err(Wanted::Slot(keys.points.clone())) };
        return two_points(Through { from, to }, read).ok_or_else(|| Wanted::Slot(keys.points.clone()));
    }
    let element = inputs
        .items(&keys.reference)
        .iter()
        .find_map(element_of)
        .ok_or_else(|| Wanted::Slot(keys.reference.clone()))?;
    let along = seen_ref(read, element);
    Ok(DatumShape::Axis(match element.sub.kind() {
        TopoKind::Face => AxisDef::FromFace { face: along, body: body_of(read, &element) },
        TopoKind::Edge | TopoKind::Vertex => AxisDef::FromEdge { edge: along, body: body_of(read, &element) },
    }))
}

/// The two points an axis runs through, as they are held.
#[derive(Clone, Copy)]
struct Through<'a> {
    from: &'a SlotValue,
    to: &'a SlotValue,
}

/// The axis through two points: two datum points make an axis that follows both; a vertex among them makes an axis by
/// hand from where the two stand now, from the first towards the second, as the released axis through two points
/// was laid (`apply_datum_cmd`: `add_axis_two_points` for two datum points, else `add_axis_manual`). `None` while
/// either point stands nowhere the window knows.
fn two_points(through: Through<'_>, read: &ToolRead<'_>) -> Option<DatumShape> {
    let datum = |value: &SlotValue| match value {
        SlotValue::Item(Picked { item: ItemRef::Record(AnyId::Point(point)), sub: _ }) => Some(*point),
        SlotValue::Item(_) | SlotValue::Plane(_) | SlotValue::Axis(_) | SlotValue::Space(_) | SlotValue::Sheet(_) => {
            None
        }
    };
    if let (Some(from), Some(to)) = (datum(through.from), datum(through.to)) {
        return Some(DatumShape::Axis(AxisDef::TwoPoints { from, to }));
    }
    // the axis is kept in numbers of the component worked in: a datum point is seen in the world and is brought back
    // into it, a vertex is read by `vertex_at`
    let back = read.worked_world().inverse();
    let at = |value: &SlotValue| {
        if let Some(point) = datum(value) {
            return match read.facts.datum_at(AnyId::Point(point))? {
                qymcad_ops::DatumAt::Point(at) => Some(back.point(at)),
                qymcad_ops::DatumAt::Plane(_) | qymcad_ops::DatumAt::Axis(_) => None,
            };
        }
        let element = element_of(value).filter(|e| e.sub.kind() == TopoKind::Vertex)?;
        vertex_at(read, &element)
    };
    let from = at(through.from)?;
    let to = at(through.to)?;
    let origin = XyzValues { x: Value::literal(from.x), y: Value::literal(from.y), z: Value::literal(from.z) };
    let direction = XyzValues {
        x: Value::literal(to.x - from.x),
        y: Value::literal(to.y - from.y),
        z: Value::literal(to.z - from.z),
    };
    Some(DatumShape::Axis(AxisDef::Manual { origin: Box::new(origin), direction: Box::new(direction) }))
}

/// The point: at the vertex picked, or at its coordinates.
fn point(keys: &Keys, inputs: usual::Inputs<'_>, read: &ToolRead<'_>) -> Result<DatumShape, Wanted> {
    if inputs.choice(&keys.by) == Some(&keys.at_vertex) {
        let vertex = inputs
            .items(&keys.vertex)
            .iter()
            .find_map(element_of)
            .filter(|e| e.sub.kind() == TopoKind::Vertex)
            .ok_or_else(|| Wanted::Slot(keys.vertex.clone()))?;
        return Ok(DatumShape::Point(PointDef::AtVertex {
            vertex: seen_ref(read, vertex),
            body: body_of(read, &vertex),
        }));
    }
    Ok(DatumShape::Point(PointDef::Manual { at: values(inputs, &keys.at) }))
}

/// The state of a datum tool reopened on a datum it made: its numbers read back, then what its record is placed
/// from - the base of a plane, the reference, the points or the numbers of an axis, the vertex or the numbers of a
/// point - into its slots and modes. A face, an edge or a vertex is given back as one of the body of the datum's part,
/// the body found by the document alone when nothing is built ([`qymcad_ops::DerivedFacts::part_body`]), so a datum
/// reopened on a document not built yet comes back with its base, its reference or its vertex held.
///
/// # Errors
///
/// The record is gone, or the plane is given outright (`msg-plane-manual`): it has no base to be offset from, and its
/// place is edited in its card.
pub(super) fn reopen(
    tool: &Hooked,
    spec: &ToolSpec,
    target: &ReopenTarget,
    read: &ToolRead<'_>,
) -> Result<ToolState, Refusal> {
    let mut state = usual::reopen_from_values(spec, target, read)?;
    let ReopenTarget::Node(node) = target else { return Ok(state) };
    let Some(record) = read.doc.node(*node) else { return Ok(state) };
    let own = read.facts.part_body(record.part);
    let body = |on: DatumBody| match on {
        DatumBody::OfPart => own,
        DatumBody::Of(body) => Some(body),
    };
    let keys = &tool.keys;
    if let (FeatureKind::Plane(id), Datum::Plane) = (&record.kind, tool.datum)
        && let Some(plane) = read.doc.plane(*id)
    {
        // the released reopen told where such a plane is edited as information, not as a refusal
        let PlaneDef::Offset(offset) = &plane.def else {
            let told = Phrase::new(key!("msg-plane-manual"));
            return Err(Refusal::informed(told, target.place()));
        };
        let base = match &offset.from {
            OffsetBase::World(base) => vec![SlotValue::Plane(PlaneRef::Base(*base))],
            OffsetBase::Plane(other) => vec![SlotValue::Plane(PlaneRef::Datum(*other))],
            OffsetBase::Face(face) => elements(face, body(offset.body), SubRef::face),
            // the body the face stood on is deleted: the base waits for another face to be picked
            OffsetBase::GoneBody(_) => Vec::new(),
        };
        put(&mut state, &keys.base, base);
    }
    if let (FeatureKind::Axis(id), Datum::Axis) = (&record.kind, tool.datum)
        && let Some(axis) = read.doc.axis(*id)
    {
        let by = match &axis.def {
            AxisDef::Manual { .. } => &keys.manual,
            AxisDef::TwoPoints { from, to } => {
                let point = |id| SlotValue::Item(Picked::whole(ItemRef::Record(AnyId::Point(id))));
                put(&mut state, &keys.points, vec![point(*from), point(*to)]);
                &keys.two_points
            }
            AxisDef::FromEdge { edge, body: on } => {
                put(&mut state, &keys.reference, as_axes(elements(edge, body(*on), SubRef::edge)));
                &keys.edge_face
            }
            AxisDef::FromFace { face, body: on } => {
                put(&mut state, &keys.reference, as_axes(elements(face, body(*on), SubRef::face)));
                &keys.edge_face
            }
            // the body the edge or face stood on is deleted: the reference waits for another to be picked
            AxisDef::GoneBody { .. } => &keys.edge_face,
        };
        state.modes.insert(keys.by.clone(), by.clone());
    }
    if let (FeatureKind::Point(id), Datum::Point) = (&record.kind, tool.datum)
        && let Some(point) = read.doc.point(*id)
    {
        let by = match &point.def {
            PointDef::Manual { .. } => &keys.coordinates,
            PointDef::AtVertex { vertex, body: on } => {
                put(&mut state, &keys.vertex, elements(vertex, body(*on), SubRef::vertex));
                &keys.at_vertex
            }
        };
        state.modes.insert(keys.by.clone(), by.clone());
    }
    Ok(state)
}

/// The kind of the component a datum tool works in: a part, or an assembly it takes faces, edges and vertices of its
/// parts in.
fn worked_kind(read: &ToolRead<'_>) -> Option<ComponentKind> {
    read.doc.component(part_worked(read)).map(|component| component.kind)
}

/// THE BODY A DATUM RECORDS ITS FACE, EDGE OR VERTEX ON: in an assembly, the body of the part picked, read through a
/// reference of the assembly; in a part, its own body at the datum's place.
fn body_of(read: &ToolRead<'_>, element: &Element) -> DatumBody {
    match worked_kind(read) {
        Some(ComponentKind::Assembly) => DatumBody::Of(element.body),
        Some(ComponentKind::Part) | None => DatumBody::OfPart,
    }
}

/// WHERE A VERTEX PICKED STANDS in the frame of the component worked in: seen in the world
/// ([`qymcad_ops::DerivedFacts::vertex_at`]), brought back into the component - the part's own frame in a part, the
/// assembly's in one.
pub(super) fn vertex_at(read: &ToolRead<'_>, element: &Element) -> Option<Point3> {
    let vertex = TopoRef::one(qymcad_doc::Picked { name: element.sub.name(), seen: None });
    let world = read.facts.vertex_at(element.body, &vertex)?;
    Some(read.worked_world().inverse().point(world))
}

/// A slot of the state given these values.
fn put(state: &mut ToolState, slot: &SlotKey, values: Vec<SlotValue>) {
    state.slots.insert(slot.clone(), SlotFill::of(values));
}

/// The elements a reference names, as elements of `body`; none for a part whose nodes make no body.
fn elements(
    reference: &TopoRef,
    body: Option<BodyRef>,
    of: fn(BodyRef, qymcad_doc::NameId) -> SubRef,
) -> Vec<SlotValue> {
    let Some(body) = body else { return Vec::new() };
    picked_names(reference)
        .into_iter()
        .map(|name| SlotValue::Item(Picked { item: ItemRef::Body(body), sub: Some(of(body, name)) }))
        .collect()
}

/// Edges and faces given back as the axes they give, as the picker hands them over.
fn as_axes(values: Vec<SlotValue>) -> Vec<SlotValue> {
    values
        .into_iter()
        .map(|value| match value {
            SlotValue::Item(Picked { item: _, sub: Some(sub) }) if sub.kind() == TopoKind::Edge => {
                SlotValue::Axis(AxisRef::Edge(sub))
            }
            SlotValue::Item(Picked { item: _, sub: Some(sub) }) if sub.kind() == TopoKind::Face => {
                SlotValue::Axis(AxisRef::FaceAxis(sub))
            }
            SlotValue::Item(_)
            | SlotValue::Plane(_)
            | SlotValue::Axis(_)
            | SlotValue::Space(_)
            | SlotValue::Sheet(_) => value,
        })
        .collect()
}
