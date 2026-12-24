//! The requests that make and change the datums ([`NewDatum`], [`ChangeDatum`]): a plane offset from a base plane, a
//! face (flat or slanted) or another datum plane, tilted and turned, or given outright; an axis along an edge, along a
//! round face, through two datum points, or given by hand; a point at coordinates or at a vertex. The one job owned
//! here: THE check of a datum shape standing at a place, and the writes of its record and its node.
//!
//! A datum is a record and a node: the record holds how it is placed, the node its place in the order of building. A
//! create writes both in one step; a change replaces the record's shape and keeps the node, so what reads the datum
//! keeps reading it. Where a face, an edge or a vertex a datum stands on lies is the rebuild's to say: a datum whose
//! reference does not resolve stays with its definition and its node turns red with the cause, it is not refused here.
//! What the geometry is, where the derived data knows it, is judged before: a datum made at the rollback bar on a face
//! that is not flat (a plane) or on a curved edge or a face with no axis (an axis) is refused by the judge the datum
//! tool asks at the pick ([`crate::datum_base_refusal`]).

use std::collections::{BTreeMap, BTreeSet};

use qymcad_doc::{
    AnyId, Axis3, AxisDef, AxisRec, ComponentKind, ComponentRec, DatumBody, DatumNumber, DatumRec, DocView, Edit,
    FeatureKind, Id, NameKind, Node, NodePlace, NodeState, OffsetBase, PlaneDef, PlaneRec, PointDef, PointRec, Refusal,
    RefusalPlace, TopoRef, Value, ValueChange, ValueKey, XyzValues, check_values, stored_value,
};
use qymcad_math::{Vec3, tol};
use qymcad_phrase::{Phrase, key};
use qymcad_value::Ident;

use super::datum_base::{DatumBase, DatumOn, base_phrase};
use super::datum_reads::{PastReads, past_its_reads};
use super::table::{At, input_place, whole};
use super::values::{Numbers, OwnName, Typed, Work};
use crate::naming::auto_name;
use crate::operation::said;
use crate::{
    Applied, ChangeDatum, CheckCtx, DatumShape, DerivedFacts, NewDatum, PlaneShape, Specs, datum_label, datum_spec,
};

/// One typed number of a datum shape: which number and the value the shape holds there.
struct DatumNumberOf<'s> {
    field: DatumNumber,
    value: &'s Value,
}

/// Every typed number a datum shape holds, in the order of its fields: the shape's field table.
fn numbers(shape: &DatumShape) -> Vec<DatumNumberOf<'_>> {
    let mut out = Vec::new();
    match shape {
        DatumShape::Plane(PlaneShape { def, turn }) => {
            if let PlaneDef::Offset(offset) = def {
                out.push(DatumNumberOf { field: DatumNumber::Offset, value: &offset.offset });
                out.push(DatumNumberOf { field: DatumNumber::ShiftX, value: &offset.shift.x });
                out.push(DatumNumberOf { field: DatumNumber::ShiftY, value: &offset.shift.y });
                out.push(DatumNumberOf { field: DatumNumber::TiltX, value: &offset.tilt.about_x });
                out.push(DatumNumberOf { field: DatumNumber::TiltY, value: &offset.tilt.about_y });
            }
            out.push(DatumNumberOf { field: DatumNumber::Turn, value: turn });
        }
        DatumShape::Axis(AxisDef::Manual { origin, direction }) => {
            three(origin, DatumNumber::At, &mut out);
            three(direction, DatumNumber::Direction, &mut out);
        }
        DatumShape::Point(PointDef::Manual { at }) => three(at, DatumNumber::At, &mut out),
        DatumShape::Axis(
            AxisDef::TwoPoints { .. } | AxisDef::FromEdge { .. } | AxisDef::FromFace { .. } | AxisDef::GoneBody { .. },
        )
        | DatumShape::Point(PointDef::AtVertex { .. }) => {}
    }
    out
}

/// Three numbers along X, Y and Z under `field` of each axis.
fn three<'s>(values: &'s XyzValues, field: fn(Axis3) -> DatumNumber, out: &mut Vec<DatumNumberOf<'s>>) {
    out.push(DatumNumberOf { field: field(Axis3::X), value: &values.x });
    out.push(DatumNumberOf { field: field(Axis3::Y), value: &values.y });
    out.push(DatumNumberOf { field: field(Axis3::Z), value: &values.z });
}

/// Where a datum shape is checked: a datum not made yet, or the datum record a node holds.
#[derive(Clone, Copy)]
enum DatumAt {
    /// A datum about to be made.
    New,
    /// The record of an existing datum, held by this node.
    Held {
        /// The node.
        node: Id<Node>,
        /// Its record.
        record: DatumRec,
    },
}

impl DatumAt {
    /// Where a refusal about `field` is placed: the stored value of an existing datum, or the field of the tool by its
    /// caption for a datum not made yet.
    fn place(self, field: DatumNumber) -> RefusalPlace {
        match self {
            DatumAt::Held { record, .. } => RefusalPlace::Value(record.key(field)),
            DatumAt::New => input_place(datum_label(field)),
        }
    }

    /// Where a refusal of the datum as a whole is placed: on its node, or on the tool for a datum not made yet, as
    /// for any node.
    fn whole(self) -> RefusalPlace {
        whole(match self {
            DatumAt::Held { node, .. } => At::Node(node),
            DatumAt::New => At::New,
        })
    }
}

/// The check of a datum made.
pub(super) fn new_refusal(ctx: &CheckCtx<'_>, new: &NewDatum) -> Option<Refusal> {
    let view = ctx.view;
    if let NodePlace::After(anchor) = new.place
        && view.node(anchor).is_none()
    {
        return Some(Refusal::gone(AnyId::Node(anchor)));
    }
    let stand = Standing { part: new.part, at: DatumAt::New };
    check_shape(ctx, &new.shape, stand).err().or_else(|| base_refusal(ctx, new))
}

/// The refusal of the body geometry a datum made at the rollback bar stands on, judged by [`base_phrase`] on the body
/// a node made there works on. A datum made anywhere else, and a datum changed, stand on a body the derived data
/// holds no facts of: the rebuild judges them.
fn base_refusal<'n>(ctx: &CheckCtx<'_>, new: &'n NewDatum) -> Option<Refusal> {
    if new.place != NodePlace::AtBar {
        return None;
    }
    let of = |body: DatumBody| match body {
        DatumBody::Of(body) => Some(body),
        DatumBody::OfPart => ctx.facts.part_body(new.part),
    };
    let on = |on: DatumOn, body: DatumBody, geometry: &'n TopoRef| Some(DatumBase { on, body: of(body)?, geometry });
    let base = match &new.shape {
        DatumShape::Plane(PlaneShape { def: PlaneDef::Offset(offset), .. }) => match &offset.from {
            OffsetBase::Face(face) => on(DatumOn::PlaneFace, offset.body, face),
            OffsetBase::World(_) | OffsetBase::Plane(_) | OffsetBase::GoneBody(_) => None,
        },
        DatumShape::Axis(AxisDef::FromEdge { edge, body }) => on(DatumOn::AxisEdge, *body, edge),
        DatumShape::Axis(AxisDef::FromFace { face, body }) => on(DatumOn::AxisFace, *body, face),
        DatumShape::Plane(PlaneShape { def: PlaneDef::Manual { .. }, .. })
        | DatumShape::Axis(AxisDef::Manual { .. } | AxisDef::TwoPoints { .. } | AxisDef::GoneBody { .. })
        | DatumShape::Point(_) => None,
    }?;
    base_phrase(ctx.facts, base).map(|phrase| said(phrase, DatumAt::New.whole()))
}

/// The check of a datum changed: the node is there and holds a datum of the shape's kind, then the shape standing
/// where the node stands.
pub(super) fn change_refusal(ctx: &CheckCtx<'_>, change: &ChangeDatum) -> Option<Refusal> {
    let view = ctx.view;
    let Some(node) = view.node(change.node) else {
        return Some(Refusal::gone(AnyId::Node(change.node)));
    };
    let Some(record) = DatumRec::held_by(&node.kind).filter(|_| node.kind.code() == change.shape.code()) else {
        return Some(said(Phrase::new(key!("feature-change-other-kind")), RefusalPlace::Record(AnyId::Node(node.id))));
    };
    if !view.holds(record.id()) {
        return Some(Refusal::gone(record.id()));
    }
    let stand = Standing { part: node.part, at: DatumAt::Held { node: node.id, record } };
    check_shape(ctx, &change.shape, stand).err()
}

/// Where a datum shape stands for its check.
#[derive(Clone, Copy)]
struct Standing {
    part: Id<ComponentRec>,
    at: DatumAt,
}

/// THE READ OF A DATUM OF AN ASSEMBLY: a face, an edge or a vertex it stands on lies on a body of a part placed in the
/// assembly ([`DatumBody::Of`]), never on the body of its own part, which an assembly has none of.
fn assembly_reads(view: DocView<'_>, shape: &DatumShape, stand: Standing) -> Result<(), Refusal> {
    let own = match shape {
        DatumShape::Plane(PlaneShape { def: PlaneDef::Offset(offset), .. }) => {
            matches!(offset.from, OffsetBase::Face(_)) && offset.body == DatumBody::OfPart
        }
        DatumShape::Axis(AxisDef::FromEdge { body, .. } | AxisDef::FromFace { body, .. })
        | DatumShape::Point(PointDef::AtVertex { body, .. }) => *body == DatumBody::OfPart,
        DatumShape::Plane(PlaneShape { def: PlaneDef::Manual { .. }, .. })
        | DatumShape::Axis(AxisDef::Manual { .. } | AxisDef::TwoPoints { .. } | AxisDef::GoneBody { .. })
        | DatumShape::Point(PointDef::Manual { .. }) => false,
    };
    if own {
        return Err(said(Phrase::new(key!("datum-assembly-on-body")), stand.at.whole()));
    }
    // a datum reads a face, an edge or a vertex, each on a body
    let Some(body) = shape.read_on().and_then(|source| source.body()) else { return Ok(()) };
    let maker = view.node(body.node).ok_or_else(|| Refusal::gone(AnyId::Node(body.node)))?;
    if !view.components().within(qymcad_doc::Nest { inner: maker.part, outer: stand.part }) {
        return Err(said(Phrase::new(key!("datum-assembly-part-elsewhere")), stand.at.whole()));
    }
    Ok(())
}

/// THE check of a datum shape standing at `stand`: it stands in a part or an assembly, an assembly's on no body; the
/// datums it is placed from are there and are not itself; every number evaluates within its spec; a
/// direction given by hand is not zero.
fn check_shape(ctx: &CheckCtx<'_>, shape: &DatumShape, stand: Standing) -> Result<(), Refusal> {
    let view = ctx.view;
    let Some(part) = view.component(stand.part) else {
        return Err(Refusal::gone(AnyId::Component(stand.part)));
    };
    if part.kind == ComponentKind::Assembly {
        assembly_reads(view, shape, stand)?;
    }
    check_bases(view, shape, stand)?;
    let worked = worked_out(ctx, shape, stand.at)?;
    if let DatumShape::Axis(AxisDef::Manual { .. }) = shape {
        let along = |axis| worked.iter().find(|n| n.field == DatumNumber::Direction(axis)).map_or(0.0, |n| n.number);
        let direction = Vec3 { x: along(Axis3::X), y: along(Axis3::Y), z: along(Axis3::Z) };
        if direction.length() <= tol::VALUE {
            return Err(said(
                Phrase::new(key!("datum-axis-direction-zero")),
                stand.at.place(DatumNumber::Direction(Axis3::Z)),
            ));
        }
    }
    Ok(())
}

/// The datums a shape is placed from: a plane offset from another datum plane, an axis through two datum points. Each
/// is there and is not the datum itself; where it stands in the order is no refusal, a datum being no step of the
/// history: the write moves the datum past what it reads ([`qymcad_doc::TimelineEdit::past_its_reads`]). A datum is
/// not made or changed onto a body that is gone: that form only holds what a file of the released program kept.
fn check_bases(view: DocView<'_>, shape: &DatumShape, stand: Standing) -> Result<(), Refusal> {
    let bases: Vec<AnyId> = match shape {
        DatumShape::Plane(PlaneShape { def: PlaneDef::Offset(offset), .. }) => match offset.from {
            OffsetBase::Plane(plane) => vec![AnyId::Plane(plane)],
            OffsetBase::GoneBody(body) => return Err(Refusal::gone(AnyId::Node(body.node))),
            OffsetBase::World(_) | OffsetBase::Face(_) => Vec::new(),
        },
        DatumShape::Axis(AxisDef::GoneBody { body }) => return Err(Refusal::gone(AnyId::Node(body.node))),
        DatumShape::Axis(AxisDef::TwoPoints { from, to }) => {
            if from == to {
                return Err(said(Phrase::new(key!("datum-axis-points-same")), stand.at.whole()));
            }
            vec![AnyId::Point(*from), AnyId::Point(*to)]
        }
        DatumShape::Plane(PlaneShape { def: PlaneDef::Manual { .. }, .. })
        | DatumShape::Axis(AxisDef::Manual { .. } | AxisDef::FromEdge { .. } | AxisDef::FromFace { .. })
        | DatumShape::Point(_) => Vec::new(),
    };
    for base in bases {
        if let DatumAt::Held { record, .. } = stand.at
            && record.id() == base
        {
            return Err(said(Phrase::new(key!("datum-placed-from-itself")), stand.at.whole()));
        }
        if !view.holds(base) {
            return Err(Refusal::gone(base));
        }
    }
    Ok(())
}

/// A number of a datum shape worked out.
struct Worked {
    field: DatumNumber,
    number: f64,
}

/// Every number of `shape` worked out and judged by its spec ([`datum_spec`]) by the one working out of a record's
/// numbers ([`Work`]). The numbers an existing datum holds under the same field are judged together by the document's
/// door for several inputs, so a formula reading the datum's own named numbers reads their new values; a number the
/// datum does not hold yet (an offset of a plane given outright until now) is worked out against the names of the
/// document as the last revision evaluated them, the names of the datum's own numbers reading their new values.
///
/// # Errors
///
/// The first number that does not evaluate or falls outside its spec, placed at its field.
fn worked_out(ctx: &CheckCtx<'_>, shape: &DatumShape, at: DatumAt) -> Result<Vec<Worked>, Refusal> {
    let view = ctx.view;
    let numbers = numbers(shape);
    let held = |field: DatumNumber| match at {
        DatumAt::Held { record, .. } => Some(record.key(field)).filter(|key| holds_key(view, key)),
        DatumAt::New => None,
    };
    let changes: Vec<ValueChange> = numbers
        .iter()
        .filter_map(|n| held(n.field).map(|key| ValueChange { key, input: n.value.input().clone() }))
        .collect();
    let together = if changes.is_empty() { Vec::new() } else { check_values(&view, &changes, &Specs)? };
    let mut done = BTreeMap::new();
    for n in &numbers {
        if let Some(key) = held(n.field)
            && let Some(set) = together.iter().find(|set| set.key == key)
        {
            done.insert(n.field, set.number);
        }
    }
    let names = match at {
        DatumAt::Held { record, .. } => view
            .names()
            .all()
            .filter_map(|given| record.field_of(given.key).map(|field| OwnName { name: given.name.clone(), field }))
            .collect(),
        DatumAt::New => Vec::new(),
    };
    let typed = numbers
        .iter()
        .map(|n| Typed { field: n.field, value: n.value, spec: datum_spec(n.field), at: at.place(n.field) })
        .collect();
    let evaluation = ctx.revision().map(|state| state.evaluation.as_ref());
    let mut work = Work::new(view, Numbers { whole: at.whole(), typed, done, names }).over(evaluation);
    numbers
        .iter()
        .map(|n| work.number(n.field, &mut Vec::new()).map(|number| Worked { field: n.field, number }))
        .collect()
}

/// Whether the document stores a value under `key`: a number an existing datum holds under the same field.
fn holds_key(view: DocView<'_>, key: &ValueKey) -> bool {
    stored_value(&view, key).is_some()
}

/// A datum laid ([`lay`]): its record and its node.
pub(crate) struct Laid {
    /// The record.
    pub(crate) record: DatumRec,
    /// The node holding its place.
    pub(crate) node: Id<Node>,
}

/// LAYS A DATUM: its record under an automatic name of its kind, and its node at its place, named alike. THE one writer
/// of the record and the node of a new datum - a datum asked by the person ([`make`]), the plane a sketch is fixed on
/// where it stands, the plane and the axis a reference of an assembly is frozen to.
///
/// # Errors
///
/// The refusal of a write: an id taken, the node's place gone.
pub(crate) fn lay(edit: &mut Edit<'_>, new: &NewDatum) -> Result<Laid, Refusal> {
    let kind_name = match &new.shape {
        DatumShape::Plane(_) => NameKind::Plane,
        DatumShape::Axis(_) => NameKind::Axis,
        DatumShape::Point(_) => NameKind::Point,
    };
    let name = auto_name(edit.view().as_view(), kind_name);
    let record = match &new.shape {
        DatumShape::Plane(shape) => {
            let id = edit.new_id();
            edit.planes().insert(PlaneRec {
                id,
                name: name.clone(),
                def: shape.def.clone(),
                turn: shape.turn.clone(),
            })?;
            DatumRec::Plane(id)
        }
        DatumShape::Axis(def) => {
            let id = edit.new_id();
            edit.axes().insert(AxisRec { id, name: name.clone(), def: def.clone() })?;
            DatumRec::Axis(id)
        }
        DatumShape::Point(def) => {
            let id = edit.new_id();
            edit.points().insert(PointRec { id, name: name.clone(), def: def.clone() })?;
            DatumRec::Point(id)
        }
    };
    let kind = match record {
        DatumRec::Plane(id) => FeatureKind::Plane(id),
        DatumRec::Axis(id) => FeatureKind::Axis(id),
        DatumRec::Point(id) => FeatureKind::Point(id),
    };
    let node = Node { id: edit.new_id(), name, kind, part: new.part, state: NodeState::Active, dropped: Vec::new() };
    let node = edit.timeline().insert(node, new.place)?;
    Ok(Laid { record, node })
}

/// Makes a datum asked for: laid ([`lay`]), then moved, with what is built on it, past what it reads; a datum of an
/// assembly on an element of a part placed in it reads that part through a reference of the assembly. A request of
/// the Part, and the axis a mirror of a sub-assembly lays on the image of a part.
pub(crate) fn make(edit: &mut Edit<'_>, new: &NewDatum, facts: &dyn DerivedFacts) -> Result<Applied, Refusal> {
    let Laid { record, node } = lay(edit, new)?;
    past_its_reads(edit, PastReads { held: record.id(), facts, cycle: base_built_on_it(record) })?;
    let mut made = vec![record.id(), AnyId::Node(node)];
    // a datum of an assembly on a face, an edge or a vertex of a part placed in it reads it through a reference of the
    // assembly, as a sketch on a face of another part does
    if let Some(source) = new.shape.read_on() {
        made.push(crate::assembly::held_ref(edit, new.part, source)?);
    }
    Ok(Applied { made, removed: Vec::new() })
}

/// Replaces how a datum is placed. A name given to a number the new shape no longer holds (the offset of a plane now
/// given outright) is taken off, so no name is left naming a value that is gone.
pub(super) fn change(edit: &mut Edit<'_>, change: &ChangeDatum, facts: &dyn DerivedFacts) -> Result<Applied, Refusal> {
    let view = edit.view().as_view();
    let Some(record) = view.node(change.node).and_then(|node| DatumRec::held_by(&node.kind)) else {
        return Err(Refusal::gone(AnyId::Node(change.node)));
    };
    let part = view.node(change.node).map(|node| node.part);
    let was_read: Vec<qymcad_doc::ExternalSource> =
        record.read_on(view).into_iter().filter(|read| Some(read) != change.shape.read_on().as_ref()).collect();
    let kept: BTreeSet<DatumNumber> = numbers(&change.shape).into_iter().map(|n| n.field).collect();
    let dropped: Vec<Ident> = view
        .names()
        .all()
        .filter(|named| record.field_of(named.key).is_some_and(|field| !kept.contains(&field)))
        .map(|named| named.name.clone())
        .collect();
    let written = match (&change.shape, record) {
        (DatumShape::Plane(shape), DatumRec::Plane(id)) => edit.planes().get_mut(id).map(|plane| {
            plane.def = shape.def.clone();
            plane.turn = shape.turn.clone();
        }),
        (DatumShape::Axis(def), DatumRec::Axis(id)) => edit.axes().get_mut(id).map(|axis| axis.def = def.clone()),
        (DatumShape::Point(def), DatumRec::Point(id)) => edit.points().get_mut(id).map(|point| point.def = def.clone()),
        (DatumShape::Plane(_) | DatumShape::Axis(_) | DatumShape::Point(_), _) => None,
    };
    if written.is_none() {
        return Err(Refusal::gone(record.id()));
    }
    let names = edit.names();
    for name in &dropped {
        names.take(name);
    }
    past_its_reads(edit, PastReads { held: record.id(), facts, cycle: base_built_on_it(record) })?;
    // the reference to what the datum now reads made, the one to what it read before gone unless something reads it
    let mut applied = Applied::in_place();
    if let Some(part) = part {
        let after = crate::assembly::HoldAfter { part, written: Some(change.node), dropped: was_read };
        applied.made.extend(crate::assembly::hold_edge_refs(edit, &after)?);
    }
    Ok(applied)
}

/// The refusal of a datum placed on what is built from it: no order holds.
fn base_built_on_it(record: DatumRec) -> Refusal {
    said(Phrase::new(key!("datum-base-built-on-it")), RefusalPlace::Record(record.id()))
}
